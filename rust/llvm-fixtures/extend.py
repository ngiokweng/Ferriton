"""Extend the native recording with valid rotations, poison boundaries and original suite calls."""
import json
from pathlib import Path
import sys

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'rust/reference'))
from llvm import scenario
from inputs import request


def main():
    """Retain the exact original corpus prefix and preflight repeatable additional inputs."""
    folder=Path(__file__).parent
    extras=[]
    for width in (8,16,32,64,128):
        x=['var',0,width,'x']
        for rotation in ('bvrol_node','bvror_node'):
            for amount in (0,1,width-1,width,width+3):
                node=[rotation,x,['bv',str(amount),width]]
                extras.extend([request(node,optimize=False),request(node,optimize=True),request(node,op='simplify')])
        for op in ('bvudiv','bvsdiv','bvurem','bvsrem','bvshl','bvlshr','bvashr'):
            for amount in (0,width,width+1,(1<<width)-1):
                node=[op,x,['bv',str(amount),width]]
                extras.extend([request(node,optimize=True),request(node,op='simplify')])
        for op in ('bvudiv','bvsdiv','bvurem','bvsrem'):
            node=[op,['bv',str(1<<(width-1)),width],['bv',str((1<<width)-1),width]]
            extras.extend([request(node),request(node,op='simplify')])
    extras += json.loads((folder/'original-calls.json').read_text(encoding='utf-8'))
    extras += [request(None), request(['var',8,8,'invalid']), request(['forall'])]
    first=[scenario(json.dumps(arg,ensure_ascii=False)) for arg in extras]
    assert first==[scenario(json.dumps(arg,ensure_ascii=False)) for arg in extras]
    rows=[dict(fn='scenario',args=[json.dumps(arg,separators=(',',':'),ensure_ascii=False)]) for arg in extras]
    (folder/'complete-inputs.jsonl').write_bytes((folder/'inputs.jsonl').read_bytes()+''.join(json.dumps(row,ensure_ascii=False)+'\n' for row in rows).encode())
    (ROOT/'rust/llvm-integration/extended-preflight.json').write_text(json.dumps(dict(cases=len(extras),repeat_differences=[]),indent=2)+'\n')
    print(f'{len(extras)} additional native cases repeat exactly')

if __name__ == '__main__': main()
