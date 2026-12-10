"""Regression tests for product isolation and release routing, without building."""
import importlib.util
from pathlib import Path
import tempfile
import subprocess
import sys
import json
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location('product', Path(__file__).with_name('product.py'))
product = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(product)

def graph():
    names = ['joydeck', 'joydeck-cli', 'joydeck-model', 'joydeck-shell', 'joyword',
             'joyword-cli', 'joyword-model', 'joyoffice-opc', 'joyoffice-cfb', 'joyoffice-omml', 'joyoffice-xtask',
             'joysheet', 'joysheet-cli', 'joysheet-model', 'joysheet-engine', 'joysheet-ui-gpui', 'joysheet-platform']
    return {'workspace_members': names,
            'packages': [{'id': n, 'name': n} for n in names],
            'resolve': {'nodes': [{'id': n, 'deps': [{'pkg': d} for d in {
                'joydeck-shell': ['joyoffice-opc'], 'joyoffice-opc': ['joyoffice-cfb']}.get(n, [])]}
                for n in names]}}

class DeckHeadlessBoundary(unittest.TestCase):
    def test_new_deck_ui_is_excluded_from_headless_selection(self):
        data = graph()
        data['workspace_members'] += ['joydeck-ui-gpui', 'joyoffice-ui']
        data['packages'] += [{'id': n, 'name': n} for n in ['joydeck-ui-gpui', 'joyoffice-ui', 'gpui-kit']]
        data['resolve']['nodes'] += [
            {'id': 'joydeck-ui-gpui', 'deps': [{'pkg': 'joyoffice-ui'}]},
            {'id': 'joyoffice-ui', 'deps': [{'pkg': 'gpui-kit'}]},
            {'id': 'gpui-kit', 'deps': []}]
        headless = product.product_packages(data, 'joydeck', True)
        self.assertNotIn('joydeck-ui-gpui', headless)
        self.assertNotIn('joyoffice-ui', headless)
        desktop = product.product_packages(data, 'joydeck', False)
        self.assertIn('joydeck-ui-gpui', desktop)
        self.assertIn('joyoffice-ui', desktop)


class ProductRouting(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for name, version in [('joyword', '0.2.1'), ('joydeck', '0.1.3'), ('joysheet', '0.1.4')]:
            directory = self.root / 'apps' / name
            directory.mkdir(parents=True)
            (directory / 'Cargo.toml').write_text('[package]\nname = "' + name + '"\nversion = "' + version + '"\n', encoding='utf-8')
            cli = self.root / 'apps' / (name + '-cli')
            cli.mkdir()
            (cli / 'Cargo.toml').write_text('[package]\nname = "' + name + '-cli"\nversion = "' + version + '"\n', encoding='utf-8')
        (self.root / 'Cargo.toml').write_text('[workspace.package]\nversion = "9.9.9"\n', encoding='utf-8')

    def test_versions_are_product_scoped(self):
        self.assertEqual(product.manifest_version('joydeck', self.root), '0.1.3')
        self.assertEqual(product.manifest_version('joyword', self.root), '0.2.1')

    def test_workspace_version_routes_each_product_tag(self):
        for name, apps in product.PRODUCTS.items():
            for app in apps:
                (self.root / 'apps' / app / 'Cargo.toml').write_text(
                    '[package]\nversion.workspace = true\n', encoding='utf-8')
            with self.subTest(product=name):
                tag = f'{name}-v9.9.9'
                self.assertEqual(product.release_target(tag, root=self.root),
                                 {'product': name, 'version': '9.9.9', 'tag': tag})

    def test_legacy_tags_route_only_to_word(self):
        self.assertEqual(product.release_target('v0.2.1', root=self.root),
                         {'product': 'joyword', 'version': '0.2.1', 'tag': 'v0.2.1'})
        with self.assertRaises(ValueError):
            product.release_target('v0.1.3', root=self.root)

    def test_product_tag_cannot_release_other_product(self):
        self.assertEqual(product.release_target('joydeck-v0.1.3', root=self.root)['product'], 'joydeck')
        with self.assertRaises(ValueError):
            product.release_target('joydeck-v0.2.1', root=self.root)
        with self.assertRaises(ValueError):
            product.release_target('joydeck-v0.1.3', product='joyword', root=self.root)
        with self.assertRaises(ValueError):
            product.release_target('joysheet-v0.1.0', root=self.root)

    def test_cli_version_must_match_application(self):
        (self.root / 'apps/joydeck-cli/Cargo.toml').write_text('[package]\nversion = "0.1.2"\n', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'CLI version'):
            product.release_target('joydeck-v0.1.3', root=self.root)

    def test_manual_release_requires_matching_product_version(self):
        value = product.release_target(product='joydeck', version='0.1.3', root=self.root)
        self.assertEqual(value['tag'], 'joydeck-v0.1.3')
        with self.assertRaises(ValueError):
            product.release_target(product='joydeck', version='9.9.9', root=self.root)

    def test_normal_release_rejects_suffixes_and_noncanonical_versions(self):
        for version in ['0.2.0-preview.1', '0.2.0-rc.1', '0.2.0+build.1', '00.2.0', '0.02.0', '0.2.00']:
            for app in product.PRODUCTS['joydeck']:
                (self.root / 'apps' / app / 'Cargo.toml').write_text(
                    '[package]\nversion = "' + version + '"\n', encoding='utf-8')
            with self.subTest(version=version), self.assertRaisesRegex(ValueError, 'normal releases'):
                product.release_target('joydeck-v' + version, root=self.root)
            with self.subTest(manual=version), self.assertRaisesRegex(ValueError, 'normal releases'):
                product.release_target(product='joydeck', version=version, root=self.root)

    def test_tests_select_owned_and_consumed_shared_packages(self):
        self.assertEqual(product.product_packages(graph(), 'joydeck', headless=True),
                         ['joydeck-cli', 'joydeck-model', 'joydeck-shell', 'joyoffice-cfb', 'joyoffice-opc'])
        with patch.object(product, 'metadata', return_value=graph()), patch.object(product, 'run') as run:
            product.main(['test', 'joydeck', '--headless'])
        command = run.call_args.args[0]
        self.assertNotIn('--workspace', command)
        self.assertNotIn('joydeck', command)
        self.assertNotIn('joyword-model', command)
        self.assertIn('joydeck-model', command)
        self.assertIn('joyoffice-opc', command)

    def test_cross_product_dependency_is_rejected(self):
        data = graph()
        data['resolve']['nodes'][7]['deps'].append({'pkg': 'joyword-model'})
        with self.assertRaisesRegex(ValueError, 'another product'):
            product.product_packages(data, 'joydeck')

    def test_cargo_metadata_decodes_utf8_under_windows_ansi_locale(self):
        metadata = {'workspace_members': [], 'packages': [], 'unicode': '中文文稿😀'}
        payload = json.dumps(metadata, ensure_ascii=False).encode('utf-8')
        real_output = subprocess.check_output
        def cargo_output(command, **kwargs):
            self.assertEqual(command[:2], ['cargo', 'metadata'])
            return real_output([sys.executable, '-c',
                                'import sys; sys.stdout.buffer.write(' + repr(payload) + ')'], **kwargs)
        # Force the exact non-UTF8 text default used on the failing Windows
        # runner. Without explicit encoding, this corrupts or rejects metadata.
        with patch.object(product.subprocess, 'check_output', side_effect=cargo_output), \
                patch.object(subprocess, '_text_encoding', return_value='cp1252'):
            self.assertEqual(product.metadata(), metadata)

    def test_build_selects_only_application_entrypoints(self):
        with patch.object(product.sys, 'platform', 'linux'), \
                patch.object(product, 'metadata', return_value=graph()), patch.object(product, 'run') as run:
            product.main(['build', 'joydeck', '--release'])
        self.assertEqual(run.call_args.args[0],
                         ['cargo', 'build', '-p', 'joydeck', '-p', 'joydeck-cli', '--locked', '--release'])

    def test_macos_deck_run_builds_helper_beside_target_cli(self):
        data = {**graph(), 'target_directory': self.root / 'target'}
        target = 'aarch64-apple-darwin'
        with patch.object(product.sys, 'platform', 'darwin'), \
                patch.object(product, 'metadata', return_value=data), patch.object(product, 'run') as run:
            product.main(['run', 'joydeck', '--headless', '--target', target, '--', 'capabilities'])
        helper, cli = [call.args[0] for call in run.call_args_list]
        self.assertEqual(helper, [sys.executable, 'scripts/joydeck/build-macos-helpers.py', '--output',
                                  self.root / 'target' / target / 'debug', '--target', target])
        self.assertEqual(cli, ['cargo', 'run', '--locked', '-p', 'joydeck-cli',
                               '--target', target, '--', 'capabilities'])

    def test_windows_deck_run_uses_embedded_adapters_from_cargo(self):
        data = {**graph(), 'target_directory': self.root / 'target'}
        with patch.object(product.sys, 'platform', 'win32'), \
                patch.object(product, 'metadata', return_value=data), patch.object(product, 'run') as run:
            product.main(['run', 'joydeck', '--', 'example.pptx'])
        run.assert_called_once_with(['cargo', 'run', '--locked', '-p', 'joydeck', '--', 'example.pptx'])

    def test_macos_deck_test_builds_native_helpers(self):
        data = {**graph(), 'target_directory': self.root / 'target'}
        with patch.object(product.sys, 'platform', 'darwin'), \
                patch.object(product, 'metadata', return_value=data), patch.object(product, 'run') as run:
            product.main(['test', 'joydeck'])
        helper, cargo_test = [call.args[0] for call in run.call_args_list]
        self.assertEqual(helper, [sys.executable, 'scripts/joydeck/build-macos-helpers.py', '--output',
                                  self.root / 'target' / 'debug'])
        self.assertEqual(cargo_test[:2], ['cargo', 'test'])

    def test_sheet_release_uses_its_own_version_and_tag(self):
        self.assertEqual(product.release_target('joysheet-v0.1.4', root=self.root),
                         {'product': 'joysheet', 'version': '0.1.4', 'tag': 'joysheet-v0.1.4'})
        with self.assertRaisesRegex(ValueError, 'does not belong'):
            product.release_target('joysheet-v0.1.4', product='joydeck', root=self.root)

    def test_macos_desktop_run_uses_cargo_artifact_inside_product_bundle(self):
        data = {**graph(), 'target_directory': self.root / 'target'}
        for name in product.PRODUCTS:
            with self.subTest(product=name):
                binary = self.root / 'custom-target/release' / name
                binary.parent.mkdir(parents=True, exist_ok=True)
                binary.write_bytes(b'native executable')
                binary.chmod(0o755)
                output = json.dumps({'reason': 'compiler-artifact', 'target': {'name': name},
                                     'executable': str(binary)})
                with patch.object(product.sys, 'platform', 'darwin'), \
                        patch.object(product, 'metadata', return_value=data), \
                        patch.object(product.subprocess, 'check_output', return_value=output) as build, \
                        patch.object(product, 'run') as run:
                    product.main(['run', name, '--release', '--', '中文 document'])
                self.assertIn('--release', build.call_args.args[0])
                executable, argument = run.call_args.args[0]
                executable = Path(executable)
                self.assertEqual(executable.read_bytes(), binary.read_bytes())
                self.assertEqual(executable.parts[-3:], ('Contents', 'MacOS', name))
                self.assertEqual(argument, '中文 document')

    def test_sheet_headless_selects_core_and_cli_without_ui_adapter(self):
        chosen = product.product_packages(graph(), 'joysheet', headless=True)
        self.assertEqual(chosen, ['joysheet-cli', 'joysheet-engine', 'joysheet-model'])
        with patch.object(product, 'metadata', return_value=graph()), patch.object(product, 'run') as run:
            product.main(['test', 'joysheet', '--headless'])
        command = run.call_args.args[0]
        self.assertIn('joysheet-model', command)
        self.assertNotIn('joysheet-platform', command)
        self.assertNotIn('joysheet-ui-gpui', command)

    def test_headless_cannot_hide_a_transitive_gui_dependency(self):
        data = graph()
        data['packages'].append({'id': 'gpui-registry', 'name': 'gpui-pre'})
        data['resolve']['nodes'].append({'id': 'gpui-registry', 'deps': []})
        node = next(n for n in data['resolve']['nodes'] if n['id'] == 'joysheet-model')
        node['deps'].append({'pkg': 'gpui-registry'})
        with self.assertRaisesRegex(ValueError, 'GPUI'):
            product.product_packages(data, 'joysheet', headless=True)

    def test_sheet_validation_enables_automation_explicitly(self):
        with patch.object(product, 'metadata', return_value=graph()), patch.object(product, 'run') as run:
            product.main(['test', 'joysheet', '--validation'])
        self.assertIn('joysheet/automation', run.call_args.args[0])
        with patch.object(product, 'metadata', return_value=graph()), patch.object(product, 'run') as run:
            product.main(['build', 'joysheet'])
        self.assertNotIn('--features', run.call_args.args[0])

if __name__ == '__main__':
    unittest.main()
