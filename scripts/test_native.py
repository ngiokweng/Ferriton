"""Fast SDK-manager regressions; no downloads or native toolchain required."""
from __future__ import annotations

import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import native


class NativeTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="ferriton sdk '")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)

    def files(self, *names):
        for name in names:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()

    def windows_sdks(self):
        self.files("z3/include/z3.h", "z3/bin/libz3.dll", "z3/bin/libz3.lib",
                   "bitwuzla/include/bitwuzla/c/bitwuzla.h", "bitwuzla/bin/bitwuzla.dll",
                   "bitwuzla/lib/bitwuzla.lib", "llvm/bin/libclang.dll",
                   "llvm/bin/LLVM-C.dll", "llvm/lib/LLVM-C.lib")

    def test_windows_build_and_loader_paths_share_persistent_root(self):
        self.windows_sdks()
        base = {"PATH": "unrelated-toolchain", "LIBCLANG_PATH": "obsolete-path"}
        env = native.sdk_environment(self.root, list(native.BACKENDS), base, windows=True)
        self.assertEqual(env["LIBCLANG_PATH"], str(self.root / "llvm/bin"))
        self.assertEqual(env["BITWUZLA_LIB_DIR"], str(self.root / "bitwuzla/lib"))
        self.assertEqual(env["Z3_SYS_Z3_HEADER"], str(self.root / "z3/include/z3.h"))
        self.assertEqual(env["LLVM_SYS_201_PREFIX"], str(self.root / "llvm"))
        self.assertEqual(env["PATH"].split(";")[-1], "unrelated-toolchain")
        self.assertEqual(base["LIBCLANG_PATH"], "obsolete-path")

    def test_bitwuzla_does_not_require_other_backends(self):
        self.files("bitwuzla/include/bitwuzla/c/bitwuzla.h", "bitwuzla/bin/bitwuzla.dll",
                   "bitwuzla/lib/bitwuzla.lib")
        env = native.sdk_environment(self.root, ["bitwuzla"], {}, windows=True)
        self.assertNotIn("LIBCLANG_PATH", env)
        self.assertNotIn("LLVM_SYS_201_PREFIX", env)

    def test_repeated_activation_does_not_duplicate_dll_paths(self):
        self.windows_sdks()
        first = native.sdk_environment(self.root, list(native.BACKENDS),
                                       {"PATH": "toolchain"}, windows=True)
        again = native.sdk_environment(self.root, list(native.BACKENDS), first, windows=True)
        self.assertEqual(first["PATH"], again["PATH"])

    def test_z3_requires_libclang_even_without_llvm_feature(self):
        self.files("z3/include/z3.h", "z3/bin/libz3.dll", "z3/bin/libz3.lib")
        with self.assertRaisesRegex(RuntimeError, "libclang"):
            native.sdk_environment(self.root, ["z3"], {}, windows=True)

    def test_linux_build_and_runtime_paths(self):
        self.files("z3/include/z3.h", "z3/bin/libz3.so",
                   "bitwuzla/include/bitwuzla/c/bitwuzla.h", "bitwuzla/lib/libbitwuzla.so",
                   "llvm/lib/libclang.so", "llvm/bin/llvm-config")
        env = native.sdk_environment(self.root, list(native.BACKENDS),
                                     {"PATH": "/bin", "LD_LIBRARY_PATH": "/custom"}, windows=False)
        self.assertEqual(env["Z3_NO_PKG_CONFIG"], "1")
        self.assertEqual(env["FERRITON_LLVM_CONFIG"], str(self.root / "llvm/bin/llvm-config"))
        self.assertTrue(env["LD_LIBRARY_PATH"].endswith(":/custom"))

    def test_incomplete_sdk_fails_before_running_builds(self):
        with self.assertRaisesRegex(RuntimeError, "Incomplete SDK"):
            native.sdk_environment(self.root, ["llvm"], {}, windows=True)

    def test_cached_download_must_match_pin(self):
        archive = self.root / "sdk.zip"
        archive.write_bytes(b"verified SDK")
        pins = {"assets": {"test": {"file": archive.name,
                "sha256": hashlib.sha256(archive.read_bytes()).hexdigest()}}}
        with patch.object(native, "PINS", pins):
            self.assertEqual(native.fetch("test", self.root, offline=True), archive)
            archive.write_bytes(b"corrupted SDK")
            with self.assertRaisesRegex(RuntimeError, "SHA-256 mismatch"):
                native.fetch("test", self.root, offline=True)

    def test_missing_offline_archive_does_not_download(self):
        with patch.object(native.urllib.request, "urlopen") as network:
            with self.assertRaisesRegex(RuntimeError, "Offline cache is missing"):
                native.fetch("z3_windows", self.root, offline=True)
            network.assert_not_called()

    def test_shell_output_quotes_spaces_and_apostrophes(self):
        value = "C:/SDK's folder"
        self.assertEqual(native.shell_assignments({"SDK": value}, "powershell"),
                         "$env:SDK = 'C:/SDK''s folder'")
        self.assertIn("'\"'\"'", native.shell_assignments({"SDK": value}, "sh"))
        with self.assertRaisesRegex(RuntimeError, "newlines"):
            native.shell_assignments({"SDK": "x\ny"}, "github")

    def test_archive_cannot_write_outside_destination(self):
        archive = self.root / "bad.zip"
        with zipfile.ZipFile(archive, "w") as package:
            package.writestr("../escape.txt", "outside")
        with self.assertRaisesRegex(RuntimeError, "Unsafe archive member"):
            native.unpack(archive, self.root / "extracted")
        self.assertFalse((self.root / "escape.txt").exists())

    def test_command_resolves_tool_from_subprocess_environment(self):
        self.files("tools/ferriton-test.exe")
        tool = self.root / "tools/ferriton-test.exe"
        tool.chmod(0o700)
        arguments = native.executable_command(["ferriton-test.exe", "--version"],
                                               {"PATH": str(tool.parent)})
        self.assertEqual(Path(arguments[0]), tool)
        self.assertEqual(arguments[1], "--version")

    def test_manifest_uses_fixed_urls_and_full_sha256(self):
        for pin in native.PINS["assets"].values():
            self.assertTrue(pin["url"].startswith("https://"))
            self.assertRegex(pin["sha256"], r"^[a-f0-9]{64}$")
            self.assertNotIn("/latest/", pin["url"])

    def test_doctor_rejects_mismatched_loaded_version(self):
        result = native.subprocess.CompletedProcess([], 0, '{"z3":"0.0.0"}', "")
        with patch.object(native, "sdk_environment", return_value={}), \
                patch.object(native.subprocess, "run", return_value=result):
            with self.assertRaisesRegex(RuntimeError, "expected 4.13.3"):
                native.doctor(self.root, ["z3"])


if __name__ == "__main__":
    unittest.main()
