"""RPM readback, including a real rpmbuild on Linux CI."""
from pathlib import Path
import json
import platform
import shutil
import stat
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import package_rpm as rpm
from package_installers import build_linux_deb, sha256_file
from verify_release_assets import installer_filename


class RpmTests(unittest.TestCase):
    def test_spec_uses_product_paths_and_rejects_injected_headers(self):
        for product in ('joyword', 'joydeck', 'joysheet'):
            spec = rpm.specification(product, '0.5.0')
            self.assertIn(f'/usr/bin/{product}-cli\n', spec)
            self.assertIn(f'/usr/share/doc/{product}\n', spec)
            self.assertIn(f'/usr/share/applications/{product}.desktop\n', spec)
        for product, version in [('other', '0.5.0'), ('joyword', '1.2.3\n%install'), ('joysheet', '2.0.0-rc')]:
            with self.assertRaises(ValueError):
                rpm.specification(product, version)

    def test_rpm_must_match_every_installed_file(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(rpm.subprocess, 'run'), patch.object(rpm.subprocess, 'check_output') as query:
            root = Path(temp)
            app = root / 'usr/bin/joydeck'
            app.parent.mkdir(parents=True)
            app.write_bytes(b'desktop')
            mode = stat.S_IFREG | stat.S_IMODE(app.stat().st_mode)
            valid = f'joydeck 1.0.0 1 aarch64 8\n/usr/bin/joydeck\t{mode}\t{sha256_file(app)}\n'
            args = (root / 'app.rpm', 'joydeck', '1.0.0', 'aarch64', root)
            query.return_value = valid
            rpm.verify_rpm(*args)
            for invalid in [valid.replace('aarch64', 'x86_64'), valid.replace(sha256_file(app), 'bad'),
                            valid.replace(str(mode), str(mode ^ 1)), valid.splitlines()[0]]:
                query.return_value = invalid
                with self.assertRaises(ValueError):
                    rpm.verify_rpm(*args)

    @unittest.skipUnless(sys.platform == 'linux' and shutil.which('rpmbuild') and shutil.which('dpkg-deb')
                         and platform.machine() in ('x86_64', 'aarch64'), 'needs native Linux packaging tools')
    def test_native_rpm_from_deb(self):
        # Link a small real ELF without libc to keep the UOS ABI requirement.
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            program = root / 'demo'
            rpm.subprocess.run(['cc', '-nostdlib', '-static', '-x', 'c', '-', '-o', str(program)],
                               input=b'void _start(void) {}', check=True)
            arch = platform.machine()
            deb = root / installer_filename('joyword', '0.5.0', 'linux', arch)
            notice = root / 'NOTICE'
            notice.write_bytes(b'notice')
            info = root / 'BUILD-INFO.json'
            info.write_text(json.dumps({'profile': 'release', 'version': '0.5.0', 'target': arch + '-unknown-linux-gnu',
                                        'sourceSnapshotVerified': True, 'packageRoots': ['joyword', 'joyword-cli']}))
            build_linux_deb('joyword', '0.5.0', arch, deb, binary=program, cli_binary=program,
                            doc_entries=[('NOTICE', notice), ('BUILD-INFO.json', info)])
            output = rpm.build_rpm(root, 'joyword', '0.5.0', arch)
            self.assertEqual(output.with_suffix('.rpm.sha256').read_text().split(), [sha256_file(output), output.name])
            with self.assertRaises(FileExistsError):
                rpm.build_rpm(root, 'joyword', '0.5.0', arch)
