"""Run pinned LLVM tests and capture their actual calls as ARM AST scenarios."""
import importlib
import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'rust/reference'))
from llvm import _native
from inputs import request


def main():
    """Execute three original enabled suites and serialize every LLVM call without source edits."""
    t,_ = _native()
    assert t.VERSION.LLVM_INTERFACE
    sys.path.insert(0,str(ROOT/'rust/oracle-native/triton-pinned/src/testers/unittests'))
    captured=[]
    tags = {getattr(t.AST_NODE,name):name.lower().removesuffix('_node') for name in dir(t.AST_NODE) if name.isupper()}
    tags[227] = 'lxor'
    def spec(node):
        kind=node.getType(); name=tags[kind]; children=node.getChildren()
        if kind == t.AST_NODE.VARIABLE:
            v=node.getSymbolicVariable()
            return ['var',v.getId(),v.getBitSize(),v.getAlias()]
        if kind == t.AST_NODE.BV: return ['bv',str(node.evaluate()),node.getBitvectorSize()]
        if kind == t.AST_NODE.ARRAY: return ['array',children[0].getInteger()]
        if kind == t.AST_NODE.REFERENCE: return ['ref',spec(node.getSymbolicExpression().getAst())]
        if name in ('sx','zx'): return [name,children[0].getInteger(),spec(children[1])]
        if name == 'extract': return [name,children[0].getInteger(),children[1].getInteger(),spec(children[2])]
        if name in ('bvrol','bvror'): return [name+'_node',spec(children[0]),['bv',str(children[1].getInteger()),children[0].getBitvectorSize()]]
        return [name,*map(spec,children)]
    class Proxy:
        """Forward the original Context while observing only LLVM entry points."""
        def __init__(self,*args): self.owner=t.TritonContext(*args)
        def __getattr__(self,name): return getattr(self.owner,name)
        def liftToLLVM(self,node,**kwargs):
            expression = hasattr(node,'getAst')
            root = node.getAst() if expression else node
            values=['0']*8
            for i,v in self.owner.getSymbolicVariables().items(): values[i]=str(self.owner.getConcreteVariableValue(v))
            captured.append(request(spec(root),op='expression' if expression else 'lift',fname=kwargs.get('fname','__triton'),optimize=kwargs.get('optimize',False),values=values,updates=[]))
            return self.owner.liftToLLVM(node,**kwargs)
        def simplify(self,node,**kwargs):
            if kwargs.get('llvm'):
                values=['0']*8
                for i,v in self.owner.getSymbolicVariables().items(): values[i]=str(self.owner.getConcreteVariableValue(v))
                captured.append(request(spec(node),op='simplify',values=values,updates=[]))
            return self.owner.simplify(node,**kwargs)
    suite=unittest.TestSuite()
    for module_name,class_name,test_name in (
        ('test_ast_simplification','TestAstSimplificationLLVM','test_1'),
        ('test_ast_representation','TestAstRepresentation','test_lifting'),
        ('test_smt_array','TestSMTArray','test_lift_to_llvm'),
    ):
        module=importlib.import_module(module_name)
        module.TritonContext=Proxy
        suite.addTest(getattr(module,class_name)(test_name))
    result=unittest.TextTestRunner(verbosity=2).run(suite)
    assert result.wasSuccessful() and result.testsRun==3 and not result.skipped
    assert len(captured)>45
    folder=Path(__file__).parent
    (folder/'original-calls.json').write_text(json.dumps(captured,indent=2)+'\n',encoding='utf-8')
    (ROOT/'rust/llvm-integration/original-tests.json').write_text(json.dumps(dict(passed=True,tests=result.testsRun,skipped=len(result.skipped),captured=len(captured)),indent=2)+'\n')
    print(f'Captured {len(captured)} actual original suite calls')

if __name__ == '__main__': main()
