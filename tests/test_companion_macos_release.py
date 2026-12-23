"""macOS Companion installer/uninstaller tests using mocked macOS tools in temp paths."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
APP_NAME = 'GnomeClipNotes Companion.app'
PLIST_REL = 'Library/LaunchAgents/io.github.OleksiyM.GnomeClipNotes.Companion.plist'
CONFIG_REL = 'Library/Application Support/GnomeClipNotesCompanion/companion.json'


@unittest.skipIf(os.geteuid() == 0, 'Installer deliberately refuses root; run as a regular user')
class CompanionMacOSInstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='gcn-companion-macos-test-')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.bin = self.base / 'bin'
        self.bin.mkdir()
        self.home = self.base / 'home'
        self.home.mkdir()
        self.app_dir = self.base / 'Applications with spaces'
        self.env = dict(
            os.environ,
            PATH=str(self.bin),
            HOME=str(self.home),
            GNOME_CLIP_NOTES_COMPANION_APP_DIR=str(self.app_dir),
            MACOS_FIXTURE=str(self.base),
            TMPDIR=str(self.base / 'tmp'),
        )
        (self.base / 'tmp').mkdir()
        for name in ('awk', 'mktemp', 'rm', 'mv', 'mkdir', 'cp', 'sha256sum', 'dirname'):
            tool = shutil.which(name)
            if tool:
                (self.bin / name).symlink_to(tool)

        self.executable(
            'uname',
            '#!/bin/sh\nif [ "$1" = "-s" ]; then echo Darwin; elif [ "$1" = "-m" ]; then echo arm64; else echo Darwin; fi\n',
        )
        self.executable(
            'hdiutil',
            f'''#!{sys.executable}
import os, pathlib, sys
args = sys.argv[1:]
root = pathlib.Path(os.environ['MACOS_FIXTURE'])
with (root / 'hdiutil.log').open('a') as log:
    log.write(' '.join(args) + '\\n')
if args[0] == 'attach':
    mp = pathlib.Path(args[args.index('-mountpoint') + 1])
    app = mp / {APP_NAME!r} / 'Contents' / 'MacOS'
    app.mkdir(parents=True, exist_ok=True)
    (app / 'GnomeClipNotesCompanion').write_text('#!/bin/sh\\nexit 0\\n')
''',
        )
        self.executable(
            'xattr',
            '#!/bin/sh\nprintf "%s\\n" "$*" >> "$MACOS_FIXTURE/xattr.log"\n',
        )

        self.archive_name = 'gnome-clip-notes-companion-1.7.0-macos-arm64.dmg'
        self.archive = self.base / self.archive_name
        self.archive.write_bytes(b'fake dmg payload')
        self.hash = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        (self.base / 'SHA256SUMS').write_text(f'{self.hash}  {self.archive_name}\n')

        self.executable(
            'curl',
            f'''#!{sys.executable}
import os, pathlib, shutil, sys
args = sys.argv[1:]
root = pathlib.Path(os.environ['MACOS_FIXTURE'])
if '--head' in args:
    print('https://github.com/OleksiyM/GnomeClipNotes/releases/tag/v1.7.0', end='')
else:
    dest = pathlib.Path(args[args.index('--output') + 1])
    if dest.name.endswith('.sigstore.json'):
        dest.write_text('{{}}')
    else:
        shutil.copyfile(root / dest.name, dest)
''',
        )

        plist_path = self.home / PLIST_REL
        plist_path.parent.mkdir(parents=True)
        plist_path.write_text('<plist/>')
        cfg_path = self.home / CONFIG_REL
        cfg_path.parent.mkdir(parents=True)
        cfg_path.write_text('{"mode": "ssh"}')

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

    def test_install_repeat_uninstall_clears_quarantine_and_keeps_config(self):
        for _ in range(2):
            result = self.run_script('install-companion-macos.sh')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('Provenance skipped', result.stdout)
            self.assertIn('com.apple.quarantine was cleared', result.stdout)

        dest_app = self.app_dir / APP_NAME
        self.assertTrue((dest_app / 'Contents/MacOS/GnomeClipNotesCompanion').is_file())
        xattr_log = (self.base / 'xattr.log').read_text()
        self.assertIn(f'-dr com.apple.quarantine {dest_app}', xattr_log)
        hdiutil_log = (self.base / 'hdiutil.log').read_text()
        self.assertIn('attach', hdiutil_log)
        self.assertIn('detach', hdiutil_log)

        (self.app_dir / 'unrelated').write_text('keep')
        result = self.run_script('uninstall-companion-macos.sh')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(dest_app.exists())
        self.assertTrue((self.app_dir / 'unrelated').exists())
        self.assertFalse((self.home / PLIST_REL).exists())
        self.assertTrue((self.home / CONFIG_REL).exists())

    def test_purge_removes_application_support_config(self):
        self.assertEqual(self.run_script('install-companion-macos.sh').returncode, 0)
        result = self.run_script('uninstall-companion-macos.sh', '--purge')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.home / CONFIG_REL).parent.exists())

    def test_old_gh_optional_or_required(self):
        self.executable('gh', '#!/bin/sh\necho "old gh"\nexit 1\n')
        result = self.run_script('install-companion-macos.sh', '--require-provenance')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.app_dir / APP_NAME).exists())
        self.assertEqual(self.run_script('install-companion-macos.sh').returncode, 0)

    def test_provenance_success_and_failure(self):
        flags = '--bundle --repo --signer-workflow --source-ref --cert-oidc-issuer --deny-self-hosted-runners --predicate-type'
        for status in (1, 0):
            self.executable('gh', f'#!/bin/sh\nif [ "$3" = --help ]; then echo "{flags}"; exit 0; fi\nexit {status}\n')
            result = self.run_script('install-companion-macos.sh', '--require-provenance')
            self.assertEqual(result.returncode, status, result.stderr)
            self.assertEqual((self.app_dir / APP_NAME).exists(), status == 0)

    def test_bad_checksum_leaves_install_untouched(self):
        (self.base / 'SHA256SUMS').write_text(f'{"0" * 64}  {self.archive_name}\n')
        result = self.run_script('install-companion-macos.sh')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.app_dir / APP_NAME).exists())
        self.assertFalse((self.base / 'hdiutil.log').exists())


if __name__ == '__main__':
    unittest.main()
