#!/usr/bin/env python3
"""Verify the complete, aligned release matrix and UOS/Debian ABI contracts before publication."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import plistlib
import re
import stat
import struct
import subprocess
import unicodedata
import sys
import tarfile
import zipfile

if str(Path(__file__).resolve().parent) not in sys.path:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
from package_installers import DEB_ARCH, ELF_MACHINE, GLIBC_MINOR


TARGETS = {('linux', 'x86_64'): 'x86_64-unknown-linux-gnu',
           ('linux', 'aarch64'): 'aarch64-unknown-linux-gnu',
           ('macos', 'aarch64'): 'aarch64-apple-darwin',
           ('macos', 'x86_64'): 'x86_64-apple-darwin',
           ('windows', 'x86_64'): 'x86_64-pc-windows-msvc',
           ('windows', 'aarch64'): 'aarch64-pc-windows-msvc'}
MATRIX = tuple(TARGETS)
EXTRA_LINUX = ('loongarch64', 'riscv64gc', 'powerpc64le')
TARGETS.update({('linux', arch): f'{arch}-unknown-linux-gnu' for arch in EXTRA_LINUX})
BRAND = Path(__file__).resolve().parents[1] / 'assets/brand'
MAC_APPS = {'joyword': 'JoyWord', 'joydeck': 'JoyDeck', 'joysheet': 'Joysheet'}
MAX_LINUX_GLIBC = (2, 28, 0)
# Keep every published upgrade within joyoffice-update's download and ZIP budgets.
MAX_UPDATE_BYTES = 512 * 1024 * 1024
MAX_UPDATE_ENTRIES = 32768
MAX_UNPACKED_BYTES = 2 * 1024 * 1024 * 1024
GLIBC_VERSION_RE = re.compile(r'^GLIBC_(\d+)\.(\d+)(?:\.(\d+))?$')


def archive_stem(product, version, platform, arch):
    release = '' if product == 'joyword' else '-release'
    return f'{product}-{version}-{platform}-{arch}{release}'


def filename(product, version, platform, arch):
    stem = archive_stem(product, version, platform, arch)
    suffix = '.tar.gz' if product == 'joyword' and platform == 'linux' else '.zip'
    return f'{stem}{suffix}'


def portable_filenames(product, version, platform, arch):
    stem = archive_stem(product, version, platform, arch)
    if platform == 'linux':
        primary = f'{stem}.tar.gz' if product == 'joyword' else f'{stem}.zip'
        secondary = f'{stem}.zip' if product == 'joyword' else f'{stem}.tar.gz'
        return (primary, secondary)
    return (f'{stem}.zip',)


def installer_filename(product, version, platform, arch):
    stem = archive_stem(product, version, platform, arch)
    suffix = {'windows': '-setup.exe', 'macos': '.dmg', 'linux': '.deb'}[platform]
    return f'{stem}{suffix}'


def platform_files(product, version, platform, arch):
    assets = [*portable_filenames(product, version, platform, arch),
              installer_filename(product, version, platform, arch)]
    if platform == 'linux':
        assets.append(archive_stem(product, version, platform, arch) + '.rpm')
    return assets


def release_matrix(extra_linux):
    if extra_linux == 'none':
        return MATRIX
    if extra_linux == 'all':
        return MATRIX + tuple(('linux', arch) for arch in EXTRA_LINUX)
    if extra_linux not in EXTRA_LINUX:
        raise ValueError('Unknown additional Linux architecture')
    return MATRIX + (('linux', extra_linux),)


def expected_files(product, version, matrix=MATRIX):
    assets = []
    for pair in matrix:
        assets.extend(platform_files(product, version, *pair))
    return set(assets + [name + '.sha256' for name in assets])


def executable_header(stream, platform, arch):
    header = stream.read(64)
    if platform == 'linux':
        machine = ELF_MACHINE[arch]
        valid = (len(header) >= 20 and header[:6] == b'\x7fELF\x02\x01'
                 and struct.unpack_from('<H', header, 18)[0] == machine)
    elif platform == 'macos':
        cpu_type = {'x86_64': 0x01000007, 'aarch64': 0x0100000c}[arch]
        valid = (len(header) >= 8 and header[:4] == b'\xcf\xfa\xed\xfe'
                 and struct.unpack_from('<I', header, 4)[0] == cpu_type)
    else:
        machine = {'x86': 0x014c, 'x86_64': 0x8664, 'aarch64': 0xaa64}[arch]
        valid = False
        if len(header) >= 64 and header[:2] == b'MZ':
            offset = struct.unpack_from('<I', header, 60)[0]
            if offset <= 1024 * 1024:
                stream.seek(offset)
                pe = stream.read(6)
                valid = pe == b'PE\0\0' + struct.pack('<H', machine)
    if not valid:
        raise ValueError(f'invalid {platform} {arch} executable header')


def elf_glibc_versions(data):
    """Return all GLIBC_* symbol version requirements recorded in a 64-bit little-endian ELF."""
    if len(data) < 64 or data[:6] != b'\x7fELF\x02\x01':
        return []
    e_shoff = struct.unpack_from('<Q', data, 40)[0]
    e_shentsize, e_shnum = struct.unpack_from('<HH', data, 58)
    if e_shoff == 0 or e_shnum == 0 or e_shentsize < 64:
        return []
    if e_shoff + e_shentsize * e_shnum > len(data):
        return []
    sections = []
    for index in range(e_shnum):
        offset = e_shoff + index * e_shentsize
        sh_type = struct.unpack_from('<I', data, offset + 4)[0]
        sh_offset, sh_size = struct.unpack_from('<QQ', data, offset + 24)
        sh_link = struct.unpack_from('<I', data, offset + 40)[0]
        sections.append((sh_type, sh_offset, sh_size, sh_link))
    versions = set()
    for sh_type, sh_offset, sh_size, sh_link in sections:
        if sh_type != 0x6ffffffe or sh_link >= len(sections):  # SHT_GNU_verneed
            continue
        _, str_offset, str_size, _ = sections[sh_link]
        if sh_offset + sh_size > len(data) or str_offset + str_size > len(data):
            continue
        strtab = data[str_offset:str_offset + str_size]
        pos = sh_offset
        end = sh_offset + sh_size
        while pos + 16 <= end:
            vn_cnt, _vn_file, vn_aux, vn_next = struct.unpack_from('<HIII', data, pos + 2)
            aux_pos = pos + vn_aux
            for _ in range(vn_cnt):
                if aux_pos + 16 > end:
                    break
                vna_name, vna_next = struct.unpack_from('<II', data, aux_pos + 8)
                if vna_name < len(strtab):
                    nul = strtab.find(b'\0', vna_name)
                    name = strtab[vna_name:nul if nul != -1 else len(strtab)].decode('ascii', errors='ignore')
                    if GLIBC_VERSION_RE.match(name):
                        versions.add(name)
                if vna_next == 0:
                    break
                aux_pos += vna_next
            if vn_next == 0:
                break
            pos += vn_next
    return sorted(versions)


def check_linux_glibc_versions(data, label, max_version=MAX_LINUX_GLIBC):
    for name in elf_glibc_versions(data):
        match = GLIBC_VERSION_RE.match(name)
        if not match:
            continue
        parsed = (int(match[1]), int(match[2]), int(match[3] or 0))
        if parsed > max_version:
            limit = f'GLIBC_{max_version[0]}.{max_version[1]}'
            baseline = 'UOS' if max_version == MAX_LINUX_GLIBC else 'native Linux'
            raise ValueError(f'{label}: requires {name}, exceeding {baseline} baseline {limit}')


def validate_members(members, is_zip, root, platform):
    """Validate names/types before opening any member; never extract to disk."""
    paths = {}
    for item in members:
        name = item.filename if is_zip else item.name
        if is_zip:
            kind = stat.S_IFMT(item.external_attr >> 16)
            directory = item.is_dir()
            if (item.orig_filename != name or kind not in (0, stat.S_IFREG, stat.S_IFDIR)
                    or (kind == stat.S_IFDIR and not directory)
                    or (kind == stat.S_IFREG and directory)):
                raise ValueError('Unsafe ZIP member type or name: ' + repr(name))
        else:
            directory = item.isdir()
            if item.type not in (tarfile.REGTYPE, tarfile.AREGTYPE, tarfile.DIRTYPE) or item.sparse is not None:
                raise ValueError('Unsafe TAR member type: ' + repr(name))
        # Strip only the one optional directory terminator, not repeated slashes.
        normalized = name[:-1] if directory and name.endswith('/') else name
        parts = normalized.split('/')
        if (not normalized or any(c in name for c in '\\:')
                or any(ord(c) < 32 or ord(c) == 127 for c in name)
                or any(p in ('', '.', '..') for p in parts)):
            raise ValueError('Unsafe archive path: ' + repr(name))
        if root and normalized != root.rstrip('/') and not normalized.startswith(root):
            raise ValueError('Archive member outside package root: ' + repr(name))
        if root and normalized == root.rstrip('/') and not directory:
            raise ValueError('Package root must be a directory')
        if platform == 'windows':
            devices = {'CON', 'PRN', 'AUX', 'NUL', 'CONIN$', 'CONOUT$'}
            devices.update(prefix + suffix for prefix in ('COM', 'LPT') for suffix in '123456789¹²³')
            if any(p.endswith(('.', ' ')) or any(c in p for c in '<>"|?*')
                   or p.split('.')[0].upper() in devices for p in parts):
                raise ValueError('Unsafe Windows archive path: ' + repr(name))
        key = unicodedata.normalize('NFC', normalized).casefold() if platform != 'linux' else normalized
        if key in paths:
            raise ValueError('Duplicate or aliased archive path: ' + repr(name))
        paths[key] = directory
    for name in paths:
        parts = name.split('/')
        if any(paths.get('/'.join(parts[:i])) is False for i in range(1, len(parts))):
            raise ValueError('Archive file used as parent directory: ' + repr(name))


def build_info(stream, product, version, platform, arch, label):
    data = stream.read(65537)
    if len(data) > 65536:
        raise ValueError(f'{label}: oversized build metadata')
    info = json.loads(data)
    roots = info.get('packageRoots', [])
    if (info.get('version') != version or info.get('target') != TARGETS[platform, arch]
            or info.get('profile') != 'release' or info.get('sourceSnapshotVerified') is not True
            or len(roots) != 2 or set(roots) != {product, product + '-cli'}):
        raise ValueError(f'{label}: inconsistent build metadata')


def verify_archive(path, product, version, platform, arch):
    is_zip = path.name.endswith('.zip')
    archive = zipfile.ZipFile(path) if is_zip else tarfile.open(path, 'r:gz')
    with archive:
        members = archive.infolist() if is_zip else archive.getmembers()
        if is_zip and (len(members) > MAX_UPDATE_ENTRIES
                       or sum(item.file_size for item in members) > MAX_UNPACKED_BYTES):
            raise ValueError(f'{path.name}: exceeds the app updater ZIP budget')
        names = [item.filename if is_zip else item.name for item in members]
        if len(names) != len(set(names)):
            raise ValueError(f'{path.name}: duplicate archive entries')
        stem = path.name[:-7] if path.name.endswith('.tar.gz') else path.name[:-4]
        root = stem + '/' if product in {'joydeck', 'joysheet'} else ''
        validate_members(members, is_zip, root, platform)
        index = dict(zip(names, members))

        def read_file(name):
            item = index.get(name)
            if item is None or (not is_zip and not item.isfile()) or (is_zip and item.is_dir()):
                raise ValueError(f'{path.name}: missing file {name}')
            stream = archive.open(item) if is_zip else archive.extractfile(item)
            if stream is None:
                raise ValueError(f'{path.name}: unable to read {name}')
            return stream

        metadata = [root + 'BUILD-INFO.json']
        if platform == 'macos':
            metadata.append(root + MAC_APPS[product] + '.app/Contents/Resources/BUILD-INFO.json')
        if platform == 'linux' and product == 'joysheet':
            metadata.append(root + 'Joysheet.AppDir/usr/share/doc/joysheet/BUILD-INFO.json')
        for name in metadata:
            with read_file(name) as stream:
                build_info(stream, product, version, platform, arch, path.name)
        extension = '.exe' if platform == 'windows' else ''
        if product == 'joyword' and platform == 'macos':
            executables = ['JoyWord.app/Contents/MacOS/joyword',
                           'JoyWord.app/Contents/MacOS/joyword-cli']
        else:
            executables = [root + product + extension, root + product + '-cli' + extension]
            if product == 'joydeck' and platform == 'macos':
                executables += [root + 'JoyDeck.app/Contents/MacOS/JoyDeck',
                                root + 'JoyDeck.app/Contents/MacOS/joydeck-cli']
            if product == 'joysheet' and platform == 'macos':
                executables += [root + 'Joysheet.app/Contents/MacOS/joysheet',
                                root + 'Joysheet.app/Contents/MacOS/joysheet-cli']
        for name in executables:
            with read_file(name) as stream:
                if platform == 'linux':
                    payload = stream.read()
                    executable_header(io.BytesIO(payload), platform, arch)
                    check_linux_glibc_versions(payload, f'{path.name}:{name}', (2, GLIBC_MINOR[arch], 0))
                else:
                    executable_header(stream, platform, arch)
            if platform != 'windows':
                item = index[name]
                mode = (item.external_attr >> 16) if is_zip else item.mode
                if not mode & 0o111:
                    raise ValueError(f'{path.name}: executable permission missing: {name}')
        for name in (root + 'SBOM.spdx.json', root + 'SOURCE-HASHES.json'):
            with read_file(name) as stream:
                json.load(stream)
        verify_branding(read_file, root, product, platform)


def verify_branding(read_file, root, product, platform):
    def match_asset(member, source):
        expected = (BRAND / source).read_bytes()
        with read_file(member) as stream:
            if stream.read(len(expected) + 1) != expected:
                raise ValueError(f'Incorrect product icon: {member}')

    logo = f'{product}.svg'
    match_asset(root + 'assets/brand/' + logo, logo)
    if platform == 'macos':
        contents = root + f'{MAC_APPS[product]}.app/Contents/'
        icon = f'{product}.icns'
        with read_file(contents + 'Info.plist') as stream:
            if plistlib.load(stream).get('CFBundleIconFile') != icon:
                raise ValueError(f'Incorrect app icon reference: {contents}Info.plist')
        match_asset(contents + 'Resources/' + icon, icon)
    elif platform == 'linux':
        installer = root + 'install-desktop.py'
        expected = Path(__file__).with_name('install_linux_desktop.py').read_bytes()
        with read_file(installer) as stream:
            if stream.read(len(expected) + 1) != expected:
                raise ValueError(f'Incorrect desktop installer: {installer}')
        prefixes = ('Joysheet.AppDir/usr/', 'debian/usr/') if product == 'joysheet' else ('',)
        for prefix in prefixes:
            share = root + prefix + 'share/'
            match_asset(share + 'icons/hicolor/scalable/apps/' + logo, logo)
            desktop = share + f'applications/{product}.desktop'
            with read_file(desktop) as stream:
                fields = stream.read(4096).decode('utf-8').splitlines()
            icon = f'/usr/share/icons/hicolor/scalable/apps/{logo}' if prefix == 'debian/usr/' else product
            required = {f'Icon={icon}', f'Exec={product} %f', f'StartupWMClass={product}'}
            if not required.issubset(fields):
                raise ValueError(f'Incorrect desktop icon or launcher reference: {desktop}')


def verify_deb(path, product, version, arch):
    """Verify Debian metadata, xz/gz compatibility (for UOS 20 dpkg 1.19), icons, and ELF ABI."""
    members = subprocess.check_output(['ar', 't', str(path)], text=True).splitlines()
    if any(name.endswith('.zst') for name in members):
        raise ValueError(f'{path.name}: zstd-compressed Debian members are incompatible with UOS 20 dpkg')
    if not any(name in ('data.tar.xz', 'data.tar.gz') for name in members):
        raise ValueError(f'{path.name}: missing xz/gz data tarball')
    control = subprocess.check_output(['dpkg-deb', '--field', str(path)], text=True)
    fields = {}
    for line in control.splitlines():
        if ':' in line and not line[0].isspace():
            key, value = line.split(':', 1)
            fields[key.strip()] = value.strip()
    deb_arch = DEB_ARCH[arch]
    if (fields.get('Package') != product or fields.get('Version') != version
            or fields.get('Architecture') != deb_arch):
        raise ValueError(f'{path.name}: inconsistent Debian package metadata')
    depends = fields.get('Depends', '')
    if ('libssl3t64' in depends or 'libc6 (>= 2.39)' in depends
            or f'libc6 (>= 2.{GLIBC_MINOR[arch]})' not in depends):
        raise ValueError(f'{path.name}: Debian Depends incompatible with UOS 20/25: {depends}')
    raw_tar = subprocess.check_output(['dpkg-deb', '--fsys-tarfile', str(path)])
    logo = f'{product}.svg'
    expected_svg = (BRAND / logo).read_bytes()
    seen = set()
    with tarfile.open(fileobj=io.BytesIO(raw_tar), mode='r:') as archive:
        for item in archive.getmembers():
            name = item.name.lstrip('./')
            if name in (f'usr/bin/{product}', f'usr/bin/{product}-cli'):
                if not item.isfile() or not (item.mode & 0o111):
                    raise ValueError(f'{path.name}: non-executable binary {name}')
                payload = archive.extractfile(item).read()
                executable_header(io.BytesIO(payload), 'linux', arch)
                check_linux_glibc_versions(payload, f'{path.name}:{name}', (2, GLIBC_MINOR[arch], 0))
                seen.add(name)
            elif name == f'usr/share/doc/{product}/BUILD-INFO.json':
                build_info(archive.extractfile(item), product, version, 'linux', arch, path.name)
                seen.add('metadata')
            elif name == f'usr/share/icons/hicolor/scalable/apps/{logo}':
                if archive.extractfile(item).read() != expected_svg:
                    raise ValueError(f'{path.name}: incorrect product icon {name}')
                seen.add('icon')
            elif name == f'usr/share/applications/{product}.desktop':
                lines = archive.extractfile(item).read().decode('utf-8').splitlines()
                required = {
                    f'Icon=/usr/share/icons/hicolor/scalable/apps/{logo}',
                    f'Exec={product} %f',
                    f'StartupWMClass={product}',
                }
                if not required.issubset(lines):
                    raise ValueError(f'{path.name}: incorrect desktop launcher {name}')
                seen.add('desktop')
    missing = {f'usr/bin/{product}', f'usr/bin/{product}-cli', 'icon', 'desktop', 'metadata'} - seen
    if missing:
        raise ValueError(f'{path.name}: missing Debian payload entries: {sorted(missing)}')


def digest_file(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def prepare_installer(directory, product, version, platform, arch):
    path = directory / installer_filename(product, version, platform, arch)
    if platform == 'macos':
        subprocess.run(['hdiutil', 'verify', str(path)], check=True)
    elif platform == 'linux':
        verify_deb(path, product, version, arch)
    else:
        # NSIS uses a 32-bit bootstrapper for both payload architectures.
        with path.open('rb') as stream:
            executable_header(stream, platform, 'x86')
    path.with_name(path.name + '.sha256').write_text(
        f'{digest_file(path)}  {path.name}\n', encoding='ascii')


def verify_assets(directory, product, version, matrix=MATRIX):
    expected = expected_files(product, version, matrix)
    actual = {p.name for p in directory.iterdir() if p.is_file()}
    if actual != expected:
        raise ValueError(f'asset set differs: missing={sorted(expected - actual)}, unexpected={sorted(actual - expected)}')
    for name in sorted(expected):
        if name.endswith('.sha256'):
            continue
        path = directory / name
        if name.endswith(('.zip', '-setup.exe', '.deb', '.rpm')) and not 0 < path.stat().st_size <= MAX_UPDATE_BYTES:
            raise ValueError(f'{name}: exceeds the app updater download budget or is empty')
        digest = digest_file(path)
        checksum = directory / (path.name + '.sha256')
        if checksum.stat().st_size > 512:
            raise ValueError(f'{name}: exceeds the app updater checksum budget')
        sidecar = checksum.read_text(encoding='ascii').split()
        if sidecar != [digest, path.name]:
            raise ValueError(f'{path.name}: SHA-256 sidecar does not match')
        print(f'Verified checksum for {path.name}: {digest}')
    for platform, arch in matrix:
        for name in portable_filenames(product, version, platform, arch):
            path = directory / name
            verify_archive(path, product, version, platform, arch)
            print(f'Verified archive contents for {path.name}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('product', choices=['joyword', 'joydeck', 'joysheet'])
    parser.add_argument('version')
    parser.add_argument('--prepare-installer', nargs=2, metavar=('PLATFORM', 'ARCH'))
    parser.add_argument('--extra-linux', choices=('none', *EXTRA_LINUX, 'all'), default='none')
    args = parser.parse_args()
    if args.prepare_installer:
        pair = tuple(args.prepare_installer)
        if pair not in TARGETS:
            parser.error('Installer preparation requires a supported platform/architecture')
        prepare_installer(args.directory, args.product, args.version, *pair)
    else:
        verify_assets(args.directory, args.product, args.version, release_matrix(args.extra_linux))


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError, zipfile.BadZipFile, tarfile.TarError) as error:
        sys.exit(str(error))
