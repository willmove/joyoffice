"""Check the exact JoyOffice dependency baseline and headless isolation."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
FORBIDDEN = re.compile(r'^(egui(?:[-_].*)?|eframe|epaint(?:[-_].*)?|craft-ui)$')
REGISTRY = 'registry+https://github.com/rust-lang/crates.io-index'
LINUX = 'gpui_platform_linux'
KIT = ('gpui-kit', 'gpui-base', 'gpui-component', 'gpui-component-macros', 'gpui-kit-assets')
EXPECTED = {'krilla': '0.8.2', 'serde': '1.0.228', 'serde_json': '1.0.157',
            **dict.fromkeys(KIT, '1.1.0'), 'gpui-pre-macros': '0.3.16',
            'gpui': '0.3.0', 'gpui_platform': '0.3.0', 'gpui-macros': '0.3.0', LINUX: '0.3.0'}


def check_linux_patch():
    reviewed = 'third-party/gpui_platform_linux'
    manifest = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf-8'))
    if manifest.get('patch', {}).get('crates-io', {}).get(LINUX) != {'path': reviewed}:
        return [f'{LINUX} path differs from the reviewed patch']
    # Include all paths and bytes, even on a host without the registry archive.
    digests = hashlib.sha256()
    directory = ROOT / reviewed
    for item in sorted(directory.rglob('*'), key=lambda path: path.relative_to(directory).as_posix()):
        if item.is_symlink():
            return [f'{LINUX} patch contains a symlink']
        if item.is_file():
            digests.update(item.relative_to(directory).as_posix().encode() + b'\0')
            digests.update(hashlib.sha256(item.read_bytes()).digest())
    if digests.hexdigest() != 'b341573680a0124970f023d5b83e87f644aac65689624c157b73e7579e770793':
        return [f'{LINUX} patch differs from its reviewed build inputs']
    return []


def check_lock(lock):
    errors = []
    packages = lock['package']
    expected = EXPECTED.copy()
    for package in packages:
        name = package['name']
        if name.startswith('gpui_'):
            expected[name] = EXPECTED['gpui']
        elif name == 'gpui-fast' or name.startswith('gpui-fast-'):
            # Locked by Kit's weak optional feature edges. No product may enable it.
            expected[name] = '0.1.24'
        elif name.startswith('gpui-') and name not in EXPECTED:
            errors.append(f'unreviewed GPUI package: {name}')
        if FORBIDDEN.fullmatch(name):
            errors.append('egui dependency entered the workspace: ' + name)
    for name, version in expected.items():
        matches = [p for p in packages if p['name'] == name]
        if len(matches) != 1 or matches[0]['version'] != version:
            errors.append(f'{name} must resolve exactly once to {version}')
        elif matches[0].get('source') != (None if name == LINUX else REGISTRY):
            errors.append(f'{name} has an unexpected dependency source')
    return errors + check_linux_patch()


def main():
    lock = tomllib.loads((ROOT / 'Cargo.lock').read_text(encoding='utf-8'))
    errors = check_lock(lock)
    for package in ['joydeck-cli', 'joydeck-shell', 'joydeck-engine', 'joydeck-color', 'joydeck-geom', 'joydeck-model', 'joydeck-render', 'joydeck-pptx', 'joydeck-format', 'joydeck-pdf', 'joydeck-legacy']:
        tree = subprocess.check_output(['cargo', 'tree', '--locked', '--offline', '-p', package, '--edges', 'normal,build', '--prefix', 'none'], cwd=ROOT, encoding='utf-8')
        for line in tree.splitlines():
            name = line.split(' ', 1)[0]
            if 'gpui' in name or name.startswith(('joyword', 'joysheet')):
                errors.append(f'{package} acquired a GUI/other-product dependency: ' + name)
    features = subprocess.check_output(['cargo', 'tree', '--locked', '--offline', '--workspace', '--all-features', '--target', 'all', '--prefix', 'none'], cwd=ROOT, encoding='utf-8')
    if re.search(r'^gpui-fast(?:-| )', features, re.MULTILINE):
        errors.append('gpui-fast was enabled without a baseline change')
    workspace = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf-8'))
    if workspace['workspace']['dependencies']['krilla'] != {'version': '=0.8.2', 'default-features': False} or tomllib.loads((ROOT / 'crates/joydeck-pdf/Cargo.toml').read_text(encoding='utf-8'))['dependencies']['krilla'] != {'workspace': True, 'features': ['raster-images']}:
        errors.append('Krilla must match JoyOffice official 0.8.2 raster-images-only baseline')
    for name, pin in {'sha2': '=0.10.9', 'getrandom': '=0.3.4'}.items():
        if workspace['workspace']['dependencies'][name] != pin:
            errors.append(f'{name} must match the JoyOffice direct pin {pin}')
    for path in (ROOT / 'crates/joydeck-engine/src').rglob('*.rs'):
        if re.search(r'std::(?:fs|io|process)|joydeck_(?:pdf|media|shell)', path.read_text(encoding='utf-8')):
            errors.append('IO/service dependency in pure engine: ' + str(path.relative_to(ROOT)))
    print('\n'.join(errors) if errors else 'Exact dependency baseline and CLI/core isolation passed')
    return bool(errors)


if __name__ == '__main__':
    sys.exit(main())
