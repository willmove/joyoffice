"""Build an RPM from the same verified /usr payload as the corresponding DEB."""
import argparse
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile

from package_installers import PRODUCT_META, RPM_ARCH, sha256_file, write_sha256_sidecar
from verify_release_assets import installer_filename, verify_deb


def specification(product, version):
    if product not in PRODUCT_META or not re.fullmatch(r'(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)', version):
        raise ValueError('Invalid RPM product or stable version')
    summary = PRODUCT_META[product]['description']
    # Shipping already-built executables. Keep rpmbuild's ELF dependency
    # generator, but disable stripping, build-id links and doc recompression.
    return f"""%global debug_package %{{nil}}
%global _build_id_links none
%global __os_install_post %{{nil}}
%global _binary_filedigest_algorithm 8
%global _binary_payload w6.xzdio
Name: {product}
Version: {version}
Release: 1
Summary: {summary}
License: MIT
URL: https://github.com/willmove/joyoffice
Requires: xdg-utils
Requires: libvulkan.so.1()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit)
Requires: libwayland-client.so.0()(64bit)

%description
{summary} and command-line tools.

%install
mkdir -p "%{{buildroot}}"
cp -a "%{{_sourcedir}}/usr" "%{{buildroot}}/"

%files
%defattr(-,root,root,-)
/usr/bin/{product}
/usr/bin/{product}-cli
/usr/share/doc/{product}
/usr/share/applications/{product}.desktop
/usr/share/icons/hicolor/scalable/apps/{product}.svg
"""


def verify_rpm(path, product, version, arch, source):
    subprocess.run(['rpmkeys', '--checksig', '--nosignature', str(path)], check=True)
    query = ('%{NAME} %{VERSION} %{RELEASE} %{ARCH} %{FILEDIGESTALGO}\\n'
             '[%{FILENAMES}\\t%{FILEMODES}\\t%{FILEDIGESTS}\\n]')
    fields = subprocess.check_output(['rpm', '-qp', '--queryformat', query, str(path)], encoding='utf-8').splitlines()
    if not fields or fields[0] != f'{product} {version} 1 {RPM_ARCH[arch]} 8':
        raise ValueError('RPM product, version, architecture or digest algorithm mismatch')
    files = {}
    for row in fields[1:]:
        name, mode, digest = row.split('\t')
        mode = int(mode)
        if stat.S_ISDIR(mode):
            continue
        if not stat.S_ISREG(mode) or name in files:
            raise ValueError('Unexpected RPM entry: ' + name)
        files[name] = (digest, mode & 0o7777)
    expected = {'/' + p.relative_to(source).as_posix(): (sha256_file(p), stat.S_IMODE(p.stat().st_mode))
                for p in (source / 'usr').rglob('*') if p.is_file()}
    if files != expected or not files:
        raise ValueError('RPM payload differs from the verified Debian package')


def build_rpm(directory, product, version, arch):
    spec = specification(product, version)
    deb = directory / installer_filename(product, version, 'linux', arch)
    rpm = deb.with_suffix('.rpm')
    if rpm.exists() or rpm.with_suffix('.rpm.sha256').exists():
        raise FileExistsError(f'Existing RPM is preserved: {rpm}')
    verify_deb(deb, product, version, arch)
    with tempfile.TemporaryDirectory(prefix='joyoffice-rpm-') as temp:
        top = Path(temp)
        source = top / 'SOURCES'
        subprocess.run(['dpkg-deb', '--extract', str(deb), str(source)], check=True)
        specfile = top / (product + '.spec')
        specfile.write_text(spec, encoding='utf-8')
        subprocess.run(['rpmbuild', '-bb', '--define', f'_topdir {top}', '--target', RPM_ARCH[arch], str(specfile)], check=True)
        package, = (top / 'RPMS').rglob('*.rpm')
        verify_rpm(package, product, version, arch, source)
        with package.open('rb') as src, rpm.open('xb') as dst:
            shutil.copyfileobj(src, dst)
    write_sha256_sidecar(rpm)
    return rpm


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('product', choices=PRODUCT_META)
    parser.add_argument('version')
    parser.add_argument('arch', choices=RPM_ARCH)
    args = parser.parse_args()
    print(build_rpm(args.directory, args.product, args.version, args.arch))
