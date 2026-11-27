"""Build the independent native-only LLVM API observer against the pinned SDK."""
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]

def main():
    """Configure and compile an MT probe using the same native libraries as the oracle."""
    import json
    receipt = json.loads((ROOT / 'rust/llvm-integration/native-build.json').read_text())
    installation = Path(subprocess.check_output([r'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe', '-latest', '-products', '*', '-property', 'installationPath'], text=True).strip())
    cmake = installation / 'Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe'
    sdk = ROOT / 'target/llvm-native/clang+llvm-20.1.8-x86_64-pc-windows-msvc'
    solver = ROOT / 'target/solver-native'
    args = [cmake, '-S', ROOT / 'rust/llvm-fixtures/native', '-B', ROOT / 'target/llvm-probe', '-G', 'Visual Studio 18 2026',
            '-DTRITON_SOURCE=' + str(ROOT / 'rust/oracle-native/triton-pinned'),
            '-DTRITON_BUILD=' + str(ROOT / 'target/llvm-native/triton'), '-DLLVM_SDK=' + str(sdk),
            '-DLLVM_LIBS=' + ';'.join(receipt['libraries']),
            '-DCAPSTONE_INCLUDE=' + str(ROOT / 'rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include'),
            '-DZ3_INCLUDE=' + str(solver / 'z3-4.13.3-x64-win/include'),
            '-DBITWUZLA_INCLUDE=' + str(solver / 'Bitwuzla-Win64-x86_64-static/include')]
    subprocess.run(list(map(str,args)), check=True)
    subprocess.run([cmake, '--build', ROOT / 'target/llvm-probe', '--config', 'Release', '--parallel', '4'], check=True)

if __name__ == '__main__': main()
