"""Rebuild the dedicated direct-converter observer from immutable pinned native dependencies."""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / 'rust/smt-converter-unit'
AUDIT = ROOT / 'rust/smt-converter-integration'
BUILD = ROOT / 'target/solver-native'


def digest(path):
    """Return a SHA256 seal for one immutable input or rebuilt native artifact."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build():
    """Build only this observer, reusing the previously pinned enabled native library."""
    cmake = shutil.which('cmake')
    if cmake is None:
        raise RuntimeError('CMake is required; import rust/solver-fixtures/dev-env.ps1 first.')
    definitions = dict(TRITON_SOURCE=ROOT / 'rust/oracle-native/triton-pinned', TRITON_BUILD=BUILD / 'triton-z3',
        CAPSTONE_INCLUDE=ROOT / 'rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include',
        Z3_INCLUDE=BUILD / 'z3-4.13.3-x64-win/include', BITWUZLA_INCLUDE=BUILD / 'Bitwuzla-Win64-x86_64-static/include',
        Z3_LIBRARY=BUILD / 'z3-4.13.3-x64-win/bin/libz3.lib', BITWUZLA_LIBRARY=BUILD / 'bitwuzla-shared/bitwuzla.lib')
    subprocess.run([cmake, '-S', str(ROOT / 'rust/smt-converter-fixtures/native'), '-B', str(ROOT / 'target/smt-converter-native'), '-G', 'Visual Studio 18 2026', *[f'-D{k}={v}' for k,v in definitions.items()]], check=True)
    subprocess.run([cmake, '--build', str(ROOT / 'target/smt-converter-native'), '--config', 'Release'], check=True)


def seal():
    """Replay original observations twice and refuse to replace an existing source/corpus seal."""
    reference = ROOT / 'rust/reference/smt_converters.py'
    spec = importlib.util.spec_from_file_location('native_smt_converters', reference)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    cases = [json.loads(line) for line in (UNIT / 'cases.jsonl').read_text(encoding='utf-8').split('\n') if line]
    for repeat in range(2):
        for index,case in enumerate(cases):
            actual=module.scenario(*case['args'])
            if actual!=case['ok']: raise RuntimeError(f'native repeat {repeat} case {index} changed')
    pinned=ROOT / 'rust/oracle-native/triton-pinned'
    paths=[reference, UNIT / 'cases.jsonl', ROOT / 'rust/smt-converter-fixtures/inputs.jsonl',
        ROOT / 'rust/smt-converter-fixtures/native/probe.cpp', ROOT / 'rust/smt-converter-fixtures/native/CMakeLists.txt',
        ROOT / 'target/smt-converter-native/Release/smt_converter_probe.dll', BUILD / 'triton-z3/src/libtriton/Release/triton.dll',
        BUILD / 'z3-4.13.3-x64-win/bin/libz3.dll', BUILD / 'bitwuzla-shared/bitwuzla.dll', Path(sys.executable)]
    paths += [pinned / 'src/libtriton' / p for p in ['includes/triton/tritonToZ3.hpp','includes/triton/z3ToTriton.hpp','includes/triton/tritonToBitwuzla.hpp','ast/z3/tritonToZ3.cpp','ast/z3/z3ToTriton.cpp','ast/bitwuzla/tritonToBitwuzla.cpp']]
    files={str(p.relative_to(ROOT)).replace('\\','/') if p.is_relative_to(ROOT) else str(p):digest(p) for p in paths}
    value=dict(passed=True, native_repeats=2, cases=len(cases), original_revision=subprocess.check_output(['git','-C',str(pinned),'rev-parse','HEAD'],text=True).strip(), files=files)
    receipt=AUDIT / 'native-source.json'
    if receipt.exists() and json.loads(receipt.read_text(encoding='utf-8')) != value:
        raise RuntimeError('Existing native source/corpus seal differs; preserve it and investigate the inputs.')
    receipt.write_text(json.dumps(value,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(dict(passed=True,cases=len(cases),native_repeats=2)))


def main():
    """Build on request, then verify and seal this module's exact native characterization."""
    parser=argparse.ArgumentParser()
    parser.add_argument('--build',action='store_true')
    args=parser.parse_args()
    if args.build: build()
    seal()


if __name__=='__main__':
    main()
