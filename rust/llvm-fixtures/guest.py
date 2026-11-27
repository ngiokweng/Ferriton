"""Record real ARM producers and consumers through the enabled native LLVM module."""
import json
from pathlib import Path
import sys

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'rust/reference'))
from llvm import _native


def main():
    """Save exact LLVM IR, graph caches and reevaluated consumer values for three ISAs."""
    t,_=_native()
    rows=[]
    for name,thumb,codes in (
        ('aarch64',False,(0x2A2003E1,0x11000421,0x11000443)),
        ('arm32',False,(0xE1E01000,0xE2811001,0xE2823001)),
        ('thumb',True,(0x43C1,0x1C49,0x1C53)),
    ):
        ctx=t.TritonContext(t.ARCH.AARCH64 if name=='aarch64' else t.ARCH.ARM32)
        ctx.setThumb(thumb)
        registers=[getattr(ctx.registers,('w' if name=='aarch64' else 'r')+str(i)) for i in range(4)]
        ctx.setConcreteRegisterValue(registers[0],37)
        variable=ctx.symbolizeRegister(registers[0],'guest_input')
        for index,code in enumerate(codes[:2]):
            assert ctx.processing(t.Instruction(0x4000+index*(2 if thumb else 4),code.to_bytes(2 if thumb else 4,'little')))==t.EXCEPTION.NO_FAULT
        source=ctx.getRegisterAst(registers[1]); before=str(source)
        ir=ctx.liftToLLVM(source,fname='guest',optimize=True)
        output=ctx.simplify(source,llvm=True)
        assert output is not None
        assigned=ctx.getAstContext().zx(32,output) if name=='aarch64' else output
        expression=ctx.newSymbolicExpression(assigned,'LLVM guest value')
        ctx.assignSymbolicExpressionToRegister(expression,ctx.registers.x2 if name=='aarch64' else registers[2])
        assert ctx.processing(t.Instruction(0x5000,codes[2].to_bytes(2 if thumb else 4,'little')))==t.EXCEPTION.NO_FAULT
        values=[]
        for value in (0,1,37,0xFFFFFFFF):
            ctx.setConcreteVariableValue(variable,value)
            values.append([str(source.evaluate()),str(output.evaluate()),str(ctx.getRegisterAst(registers[3]).evaluate())])
        rows.append(dict(architecture=name,input=before,output=str(output),hash=str(output.getHash()),width=output.getBitvectorSize(),level=output.getLevel(),values=values,ir=ir,source_unchanged=before==str(source)))
    target=Path(__file__).with_name('native-guest.json')
    data=json.dumps(rows,indent=2)+'\n'
    if target.exists(): assert target.read_text()==data
    else: target.write_text(data)
    print('Three native LLVM ARM guest programs recorded')

if __name__=='__main__': main()
