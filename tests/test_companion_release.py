"""Companion packaging and install/uninstall lifecycle tests in temporary paths."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
APP_ID = 'io.github.OleksiyM.GnomeClipNotes.Companion'


def load_packager():
    spec = importlib.util.spec_from_file_location('package_companion', ROOT / 'scripts/package-companion.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CompanionPackagingTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='gcn-companion-pkg-test-')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.project = self.base / 'project'
        self.out_a = self.base / 'out-a'
        self.out_b = self.base / 'out-b'
        (self.project / 'target/release').mkdir(parents=True)
        (self.project / 'data').mkdir(parents=True)
        (self.project / 'Cargo.toml').write_text('[package]\nname = "gnome-clip-notes"\nversion = "1.7.0"\n')
        binary = self.project / 'target/release/gnome-clip-notes-companion'
        binary.write_text('#!/bin/sh\nexit 0\n')
        binary.chmod(0o755)
        for name in (f'{APP_ID}.svg', f'{APP_ID}.desktop.in'):
            shutil.copyfile(ROOT / 'data' / name, self.project / 'data' / name)
        for name in ('LICENSE', 'README.md', 'install-companion.sh', 'uninstall-companion.sh'):
            shutil.copyfile(ROOT / name, self.project / name)
        self.packager = load_packager()

    def test_deterministic_archive_and_manifest(self):
        archive_a = self.packager.package(self.project, self.out_a)
        archive_b = self.packager.package(self.project, self.out_b)
        self.assertEqual(
            hashlib.sha256(archive_a.read_bytes()).hexdigest(),
            hashlib.sha256(archive_b.read_bytes()).hexdigest(),
        )
        prefix = f'gnome-clip-notes-companion-1.7.0-{platform.machine()}'
        self.assertEqual(archive_a.name, f'{prefix}.tar.gz')
        with tarfile.open(archive_a, 'r:gz') as tar:
            members = {m.name: m for m in tar.getmembers()}
            names = set(members)
            expected_files = {
                f'{prefix}/target/release/gnome-clip-notes-companion',
                f'{prefix}/data/{APP_ID}.svg',
                f'{prefix}/data/{APP_ID}.desktop.in',
                f'{prefix}/install-companion.sh',
                f'{prefix}/uninstall-companion.sh',
                f'{prefix}/LICENSE',
                f'{prefix}/README.md',
                f'{prefix}/release.json',
            }
            file_names = {m.name for m in members.values() if m.isfile()}
            self.assertEqual(file_names, expected_files)
            for forbidden in ('gnome-clip-notes', 'gnome-clip-notes-editor', 'extension/metadata.json'):
                self.assertFalse(any(name.endswith(f'/{forbidden}') for name in names))
            for exe in ('target/release/gnome-clip-notes-companion', 'install-companion.sh', 'uninstall-companion.sh'):
                self.assertEqual(members[f'{prefix}/{exe}'].mode & 0o777, 0o755)
            manifest = json.loads(tar.extractfile(f'{prefix}/release.json').read().decode('utf-8'))
            self.assertEqual(manifest['format'], 1)
            self.assertEqual(manifest['version'], '1.7.0')
            self.assertEqual(manifest['app_id'], APP_ID)
            self.assertEqual(manifest['platform']['arch'], platform.machine())
            self.assertEqual(manifest['files'], sorted(n.removeprefix(f'{prefix}/') for n in expected_files))

    def test_rejects_missing_binary_and_symlink_input(self):
        binary = self.project / 'target/release/gnome-clip-notes-companion'
        binary.unlink()
        with self.assertRaises(ValueError):
            self.packager.package(self.project, self.out_a)
        real = self.base / 'real-bin'
        real.write_text('#!/bin/sh\nexit 0\n')
        binary.symlink_to(real)
        with self.assertRaises(ValueError):
            self.packager.package(self.project, self.out_a)


@unittest.skipIf(os.geteuid() == 0, 'Companion installer deliberately refuses root; run as a regular user')
class CompanionInstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='gcn-companion-install-test-')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.bin = self.base / 'bin'
        self.bin.mkdir()
        self.app = self.base / 'Applications with spaces' / 'GnomeClipNotesCompanion'
        self.data = self.base / 'data'
        self.config = self.base / 'config'
        self.env = dict(
            os.environ,
            PATH=str(self.bin),
            GNOME_CLIP_NOTES_COMPANION_APP_DIR=str(self.app),
            XDG_DATA_HOME=str(self.data),
            XDG_CONFIG_HOME=str(self.config),
            COMPANION_FIXTURE=str(self.base),
        )
        for name in ('tar', 'gzip', 'sha256sum', 'awk', 'sed', 'install', 'mktemp',
                     'uname', 'rm', 'chmod', 'rmdir'):
            (self.bin / name).symlink_to(shutil.which(name))
        for name in ('update-desktop-database', 'gtk-update-icon-cache'):
            self.executable(name, '#!/bin/sh\nprintf "%s\\n" "$0 $*" >> "$COMPANION_FIXTURE/desktop.log"\n')
        arch = platform.machine()
        self.package = f'gnome-clip-notes-companion-1.7.0-{arch}'
        stage = self.base / self.package
        (stage / 'target/release').mkdir(parents=True)
        (stage / 'data').mkdir(parents=True)
        (stage / 'target/release/gnome-clip-notes-companion').write_text('#!/bin/sh\nexit 0\n')
        for name in (f'{APP_ID}.svg', f'{APP_ID}.desktop.in'):
            shutil.copyfile(ROOT / 'data' / name, stage / 'data' / name)
        self.archive = self.base / f'{self.package}.tar.gz'
        with tarfile.open(self.archive, 'w:gz') as tar:
            tar.add(stage, arcname=self.package)
        self.hash = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        (self.base / 'SHA256SUMS').write_text(f'{self.hash}  {self.archive.name}\n')
        self.executable('curl', f'''#!{sys.executable}
import os, pathlib, shutil, sys
args = sys.argv[1:]
root = pathlib.Path(os.environ['COMPANION_FIXTURE'])
if '--head' in args:
    print('https://github.com/OleksiyM/GnomeClipNotes/releases/tag/v1.7.0', end='')
else:
    dest = pathlib.Path(args[args.index('--output') + 1])
    if dest.name.endswith('.sigstore.json'):
        dest.write_text('{{}}')
    else:
        shutil.copyfile(root / dest.name, dest)
''')
        (self.data / 'gnome-clip-notes').mkdir(parents=True)
        (self.data / 'gnome-clip-notes/data.db').write_text('main db fixture')
        (self.config / 'gnome-clip-notes').mkdir(parents=True)
        (self.config / 'gnome-clip-notes/settings.json').write_text('{"main": true}')
        (self.config / 'gnome-clip-notes/companion.json').write_text('{"mode": "local"}')
        (self.config / 'gnome-clip-notes/client.json').write_text('{"legacy": true}')
        (self.config / 'autostart').mkdir(parents=True)
        (self.config / f'autostart/{APP_ID}.desktop').write_text('[Desktop Entry]\nName=Companion\n')
        (self.config / 'autostart/io.github.OleksiyM.GnomeClipNotes.desktop').write_text('[Desktop Entry]\nName=Main\n')

    def executable(self, name, content):
        path = self.bin / name
        path.write_text(content)
        path.chmod(0o755)

    def run_script(self, name, *args):
        return subprocess.run(
            ['/bin/bash', '-s', '--', *args],
            input=(ROOT / name).read_text(),
            text=True,
            capture_output=True,
            env=self.env,
            timeout=30,
        )

    def test_install_repeat_uninstall_preserves_data_and_main_app(self):
        for _ in range(2):
            result = self.run_script('install-companion.sh')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('Provenance skipped', result.stdout)
            self.assertIn('Installed successfully', result.stdout)
        self.assertTrue((self.app / 'gnome-clip-notes-companion').is_file())
        desktop = (self.data / f'applications/{APP_ID}.desktop').read_text()
        self.assertIn(str(self.app / 'gnome-clip-notes-companion'), desktop)
        self.assertNotIn('@BINARY@', desktop)
        self.assertTrue((self.data / f'icons/hicolor/scalable/apps/{APP_ID}.svg').is_file())
        (self.app / 'unrelated').write_text('keep')
        result = self.run_script('uninstall-companion.sh')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.app / 'gnome-clip-notes-companion').exists())
        self.assertFalse((self.data / f'applications/{APP_ID}.desktop').exists())
        self.assertFalse((self.data / f'icons/hicolor/scalable/apps/{APP_ID}.svg').exists())
        self.assertFalse((self.config / f'autostart/{APP_ID}.desktop').exists())
        self.assertTrue((self.config / 'autostart/io.github.OleksiyM.GnomeClipNotes.desktop').exists())
        self.assertTrue((self.app / 'unrelated').exists())
        self.assertTrue((self.config / 'gnome-clip-notes/companion.json').exists())
        self.assertTrue((self.config / 'gnome-clip-notes/client.json').exists())
        self.assertTrue((self.config / 'gnome-clip-notes/settings.json').exists())
        self.assertTrue((self.data / 'gnome-clip-notes/data.db').exists())
        desktop_log = (self.base / 'desktop.log').read_text()
        self.assertIn('update-desktop-database', desktop_log)
        self.assertIn('gtk-update-icon-cache', desktop_log)

    def test_purge_removes_only_companion_config(self):
        self.assertEqual(self.run_script('install-companion.sh').returncode, 0)
        result = self.run_script('uninstall-companion.sh', '--purge')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.config / 'gnome-clip-notes/companion.json').exists())
        self.assertFalse((self.config / 'gnome-clip-notes/client.json').exists())
        self.assertTrue((self.config / 'gnome-clip-notes/settings.json').exists())
        self.assertTrue((self.data / 'gnome-clip-notes/data.db').exists())

    def test_old_gh_optional_or_required(self):
        self.executable('gh', '#!/bin/sh\necho "old gh"\nexit 1\n')
        result = self.run_script('install-companion.sh', '--require-provenance')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.app.exists())
        self.assertEqual(self.run_script('install-companion.sh').returncode, 0)

    def test_provenance_success_and_failure(self):
        flags = '--bundle --repo --signer-workflow --source-ref --cert-oidc-issuer --deny-self-hosted-runners --predicate-type'
        for status in (1, 0):
            self.executable('gh', f'#!/bin/sh\nif [ "$3" = --help ]; then echo "{flags}"; exit 0; fi\nexit {status}\n')
            result = self.run_script('install-companion.sh', '--require-provenance')
            self.assertEqual(result.returncode, status, result.stderr)
            self.assertEqual(self.app.exists(), status == 0)

    def test_bad_checksum_leaves_install_untouched(self):
        (self.base / 'SHA256SUMS').write_text(f'{"0" * 64}  {self.archive.name}\n')
        result = self.run_script('install-companion.sh')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.app.exists())


if __name__ == '__main__':
    unittest.main()
