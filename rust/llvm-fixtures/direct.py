"""Exercise every supported reverse opcode and native-only converter/stream contract."""
from pathlib import Path
import hashlib
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
FOLDER = Path(__file__).parent / 'direct'
AUDIT = ROOT / 'rust/llvm-integration'


def fixtures():
    """Yield deterministic valid IR, selected direct values, and persistent-cache sequences."""
    def function(body, width=8, result=None, params=None):
        return f'define i{result or width} @f({params if params is not None else f"i{width} %x, i{width} %y"}) {{\nentry:\n{body}\n}}\n'
    for width in (1, 7, 8, 16, 32, 64, 128, 512):
        for op in ('add','sub','mul','and','or','xor','ashr','lshr','shl','sdiv','udiv','srem','urem'):
            text = function(f' %v = {op} i{width} %x, %y\n ret i{width} %v', width)
            yield f'{op}-{width}', text, 'context', ['f','f']
        for predicate in ('eq','ne','uge','ugt','ule','ult','sge','sgt','sle','slt'):
            yield f'icmp-{predicate}-{width}', function(f' %v = icmp {predicate} i{width} %x, %y\n ret i1 %v',width,1), 'context', ['f']
    for logical in ('and','or','xor'):
        body = f' %a = icmp eq i8 %x, %y\n %b = icmp ugt i8 %x, %y\n %v = {logical} i1 %a, %b\n ret i1 %v'
        yield 'logical-'+logical, function(body,result=1), 'context', ['f']
    for op in ('zext','sext','trunc'):
        for logical in (False,True):
            source = 1 if logical else (16 if op == 'trunc' else 8)
            dest = 1 if op == 'trunc' else 32
            if logical and op == 'trunc': continue
            prefix = ' %c = icmp eq i8 %x, %y\n' if logical else ''
            operand = '%c' if logical else '%x'
            width = 8 if logical else source
            yield f'{op}-{logical}', function(prefix+f' %v = {op} i{source} {operand} to i{dest}\n ret i{dest} %v',width,dest), 'context', ['f']
    for condition in ('true','false','%c'):
        body = (' %c = icmp eq i8 %x, %y\n' if condition == '%c' else '') + f' %v = select i1 {condition}, i8 %x, i8 %y\n ret i8 %v'
        yield 'select-'+condition, function(body), 'context', ['f']
    for family in ('bswap','ctpop','fshl'):
        for width in (8,16,32,64,128):
            for count in ((0,1,width,width+1) if family == 'fshl' else (0,)):
                operands = f'i{width} %x, i{width} %y, i{width} {count}' if family == 'fshl' else f'i{width} %x'
                decl = ', '.join([f'i{width}']*(3 if family == 'fshl' else 1))
                text = f'declare i{width} @llvm.{family}.i{width}({decl})\n' + function(f' %v = call i{width} @llvm.{family}.i{width}({operands})\n ret i{width} %v',width)
                yield f'{family}-{width}-{count}', text, 'context', ['f']
    for width in (1,7,8,64,65,128,256,512):
        for value in (0,1,(1<<width)-1,1<<(width-1)):
            yield f'constant-{width}-{value}', function(f' ret i{width} {value}',width,params=''), 'value', ['f']
    for label, text in {
        'unknown-call': 'declare i8 @other(i8)\n'+function(' %v = call i8 @other(i8 %x)\n ret i8 %v'),
        'load': function(' %v = load i8, ptr %p\n ret i8 %v', params='ptr %p'),
        'phi': 'define i8 @f(i8 %x) {\nentry:\n %v = phi i8 [ %x, %entry ]\n ret i8 %v\n}\n',
        'unsupported-freeze': function(' %v = freeze i8 %x\n ret i8 %v'),
        'unsupported-branch': 'define i8 @f() { entry: br label %tail\ntail: ret i8 1 }',
        'unsupported-pointer': 'define ptr @f(ptr %p) { entry: ret ptr %p }',
        'unsupported-float': 'define float @f() { entry: ret float 1.0 }',
        'float-argument': 'define float @f(float %x) { entry: ret float %x }',
        'vector-argument': 'define <2 x i8> @f(<2 x i8> %x) { entry: ret <2 x i8> %x }',
        'aggregate-argument': 'define {i8, i8} @f({i8, i8} %x) { entry: ret {i8, i8} %x }',
        'pointer-call': 'declare ptr @other()\ndefine ptr @f() { %v = call ptr @other()\nret ptr %v }',
        'float-call': 'declare float @other()\ndefine float @f() { %v = call float @other()\nret float %v }',
        'float-load': 'define float @f(ptr %p) { %v = load float, ptr %p\nret float %v }',
        'undef': function(' ret i8 undef', params=''),
        'poison': function(' ret i8 poison', params=''),
        'cache-width': 'define i8 @f(i8 %same) { ret i8 %same }\ndefine i16 @g(i16 %same) { ret i16 %same }',
        'empty-name': 'define i8 @f(i8, i8) { %3 = add i8 %0, %1\n ret i8 %3 }',
    }.items():
        names = ['f','g','f'] if label == 'cache-width' else ['f','f']
        yield label,text,'context',names
    yield 'missing-function', function(' ret i8 %x'), 'context', ['missing','f']
    text = function(' %v = add i8 %SymVar_0, 1\n ret i8 %v',params='i8 %SymVar_0')
    yield 'ast-existing',text,'ast',['f','f']
    yield 'ast-absent',function(' ret i8 %x'),'ast',['f','f']
    text = function(' %a = sub i8 %x, %y\n %v = add i8 %a, 1\n ret i8 %v')
    yield 'direct-value',text,'value',['f:v','f:a','f:x','f:y']
    yield 'direct-instruction',text,'instruction',['f:v','f:a','f']


def main():
    """Run independent native and Rust executables and persist exact observations."""
    FOLDER.mkdir(exist_ok=True)
    native = ROOT / 'target/llvm-probe/Release/llvm_probe.exe'
    rust = ROOT / 'target/debug/examples/direct.exe'
    env = dict(os.environ)
    env['PATH'] = os.pathsep.join([str(ROOT / 'target/llvm-native/triton/src/libtriton/Release'), str(ROOT / 'rust/oracle-native'), env['PATH']])
    observations = []
    def check(label, args, text=None):
        outputs = []
        for executable in (native,rust):
            result = subprocess.run([str(executable),*map(str,args)],env=env,capture_output=True,encoding='utf-8',errors='replace',timeout=30)
            if result.returncode: raise RuntimeError(f'{label}: {executable.name} exit {result.returncode}: {result.stderr}')
            outputs.append(result.stdout)
        row = dict(name=label,args=[str(a) for a in args],native=outputs[0],rust=outputs[1],passed=outputs[0]==outputs[1])
        observations.append(row)
        if not row['passed']:
            (AUDIT/'direct-failure.json').write_text(json.dumps(row,indent=2)+'\n')
            raise AssertionError(label)
    for label,text,mode,names in fixtures():
        path = FOLDER/(label+'.ll')
        path.write_text(text,encoding='utf-8')
        check(label,[mode,path,*names])
    for optimized in (0,1): check('forward-persistent-'+str(optimized),['forward',optimized,'same','same','other'])
    check('stream-append',['stream',0,'test'])
    files = [native,rust,*FOLDER.glob('*.ll'),Path(__file__),ROOT/'rust/llvm-fixtures/native/probe.cpp']
    receipt = dict(passed=True,cases=len(observations),observations=observations,sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in files})
    (AUDIT/'direct.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8')
    print(f'{len(observations)} direct/native API scenarios match exactly')

if __name__ == '__main__': main()
