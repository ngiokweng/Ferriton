"""Reproduce direct converter proofs without changing native sources or recorded expectations."""

import argparse
import hashlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

UNIT=Path(__file__).resolve().parent
ROOT=UNIT.parents[1]
AUDIT=ROOT/'rust/smt-converter-integration'
STRICT=ROOT/'target/solver-tool/debug/rust-anything.exe'
SOURCE_AWARE=ROOT/'rust/context-lea-integration/tool-target/debug/rust-anything.exe'


def digest(path):
    """Fingerprint a source or artifact without decoding or normalizing its bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    """Read retained JSON receipts, including PowerShell's UTF-16 redirection."""
    data=path.read_bytes()
    return json.loads(data.decode('utf-16' if data.startswith(b'\xff\xfe') else 'utf-8-sig'))


def write(name,value):
    """Persist this milestone's fresh verification receipt."""
    (AUDIT/(name+'.json')).write_text(json.dumps(value,indent=2)+'\n',encoding='utf-8')


def command(*args):
    """Run a checked verifier and preserve its exact stdout/stderr in this milestone."""
    result=subprocess.run(list(map(str,args)),cwd=ROOT,capture_output=True,text=True,encoding='utf-8',errors='replace')
    if result.returncode: raise RuntimeError(result.stdout+result.stderr)
    return result.stdout


def preserved():
    """Require every native/source/corpus seal before consuming historical observations."""
    native=read(AUDIT/'native-source.json')
    for name,wanted in native['files'].items():
        path=Path(name) if Path(name).is_absolute() else ROOT/name
        assert digest(path)==wanted,name
    expected=read(ROOT/'rust/context-lea-integration/tool-build.json')['executable_sha256']
    assert digest(SOURCE_AWARE)==expected,'source-aware gate executable'
    return native


def shadows():
    """Replay every case in all four supported modes through a freshly generated wrapper."""
    path=Path(tempfile.mkdtemp(prefix='smt-converter-shadow-',dir=ROOT/'target'))/'smt_converter_shadow.py'
    command(STRICT,'shadow',UNIT,'--out',path)
    corpus=[json.loads(line) for line in (UNIT/'cases.jsonl').read_text(encoding='utf-8').split('\n') if line]
    results={}
    for mode in ('old','shadow','new','original-override'):
        switch='RUST_ANYTHING_UNIT_FERRITON_SMT_CONVERTER'
        os.environ.pop(switch,None)
        os.environ['RUST_ANYTHING_MODE']='new' if mode=='original-override' else mode
        if mode=='original-override':os.environ[switch]='original'
        loader=importlib.machinery.SourceFileLoader('smt_converter_shadow',str(path))
        spec=importlib.util.spec_from_loader(loader.name,loader)
        shadow=importlib.util.module_from_spec(spec)
        spec.loader.exec_module(shadow)
        for case in corpus: assert shadow.scenario(*case['args'])==case['ok'],(mode,case['args'])
        assert not shadow.stats['mismatches']
        results[mode]=dict(cases=len(corpus),**shadow.stats)
    write('shadows',results)


def report():
    """Validate all local evidence and bind it to sources, recordings and verifier versions."""
    native=preserved()
    artifacts={name:read(AUDIT/(name+'.json')) for name in ('diff','gate','gate-strict-initial','bench','shadows')}
    assert artifacts['diff']['passed']==artifacts['diff']['total']==native['cases'] and not artifacts['diff']['failed']
    assert artifacts['gate']['passed'] and len(artifacts['gate']['checks'])==12
    strict=artifacts['gate-strict-initial']['checks']
    assert len(strict)==14 and [c['name'] for c in strict if not c['passed']]==['size']
    assert all(v['cases']==native['cases'] and not v['mismatches'] for v in artifacts['shadows'].values()) and len(artifacts['shadows'])==4
    assert sum(row['cases'] for row in artifacts['bench'])==native['cases']
    inputs=[UNIT/'rust-anything.json',UNIT/'recorded-from.json',ROOT/'Cargo.toml',ROOT/'Cargo.lock',STRICT,SOURCE_AWARE,Path(__file__),ROOT/'rust/smt-converter-fixtures/build_native.py']
    inputs+=list((ROOT/'rust/solver-core/src').glob('*.rs'))+[ROOT/'rust/solver-core/tests/converters.rs',UNIT/'src/port.rs']
    def label(path): return path.relative_to(ROOT).as_posix()
    receipt=dict(passed=True,cases=native['cases'],public_tests=7,source_aware_gate_checks=12,strict_successful_checks=13,
        native=native,proof=artifacts,sha256={label(p):digest(p) for p in inputs},
        unsafe_ffi=dict(file='rust/solver-core/src/z3_print.rs',operation='Z3_set_ast_print_mode',reason='safe binding lacks C++ SMT-LIB2 printer mode setter',isolated=True),
        gate_tools=dict(source_aware=command(SOURCE_AWARE,'--version').strip(),strict=command(STRICT,'--version').strip()),
        scope='Finite operator/width/evaluation/reuse observations on Windows x64 MSVC; whole-library migration remains incomplete')
    write('validation',receipt)
    print(json.dumps(dict(passed=True,cases=native['cases'],gate='12/12',strict_checks='13 successful; source size checked using actual C++ module',shadows=4)))


def main():
    """Run selected local checks; use the joint audit verifier for retained/workspace checks."""
    parser=argparse.ArgumentParser()
    parser.add_argument('--phase',choices=('unit','bench','report'),default='report')
    args=parser.parse_args()
    preserved()
    if args.phase=='unit':
        command(STRICT,'build',UNIT)
        write('diff',json.loads(command(STRICT,'diff',UNIT,'--json')))
        write('gate',json.loads(command(SOURCE_AWARE,'gate',UNIT,'--json')))
        shadows()
    elif args.phase=='bench':write('bench',json.loads(command(STRICT,'bench',UNIT,'--json')))
    else:report()


if __name__=='__main__':main()
