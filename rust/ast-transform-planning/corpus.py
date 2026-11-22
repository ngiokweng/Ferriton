"""Original-only transformation graph workloads; no Rust expected algorithm."""
import importlib.util
from pathlib import Path

path = Path(__file__).resolve().parents[1] / "ast-foundation-planning/corpus.py"
spec = importlib.util.spec_from_file_location("_transform_case_builder", path)
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
Case = base.Case
KINDS = ("bswap", "rol", "ror", "concat", "extract", "sx", "zx")
ARITY = dict(zip(KINDS, (1, 2, 2, 2, 3, 2, 2)))


def transform(c, key, kind, node="a", ctx="c"):
    fields = {"node": node}
    if kind in ("rol", "ror"):
        fields["rot"] = 3
    elif kind == "concat":
        fields = {"children": [node, "b"]}
    elif kind == "extract":
        fields.update(high=6, low=1)
    elif kind in ("sx", "zx"):
        fields["size_ext"] = 8
    return c.node(key, kind, ctx=ctx, **fields)


def printers(c, *keys):
    for mode in range(3):
        c.add("representation", ctx="c", id=mode).state(*keys)
    return c


def workloads():
    for width in range(1, 513):
        c = Case(f"transform-width-{width}", "all-widths-and-printers")
        c.bv("a", (1 << (width-1)) | 1, width).variable(size=width, id=width)
        c.node("count", "integer", value=hex((1 << 32)+width+1))
        keys = []
        for kind in ("rol", "ror"):
            c.node(kind, kind, node="a", rotation="count")
            c.node("s_"+kind, kind, node="v", rot=1)
            keys += [kind, "s_"+kind]
        c.node("extract", "extract", node="a", high=max(0,width-2), low=0)
        c.node("s_extract", "extract", node="v", high=max(0,width-2), low=0)
        keys += ["extract", "s_extract"]
        for kind in ("sx", "zx"):
            c.node(kind, kind, node="a", size_ext=512-width)
            c.node("s_"+kind, kind, node="v", size_ext=512-width)
            keys += [kind, "s_"+kind]
        if width % 8 == 0:
            c.node("bswap", "bswap", node="a").node("s_bswap", "bswap", node="v")
            keys += ["bswap", "s_bswap"]
        else:
            c.node("invalid_bswap", "bswap", node="a")
        printers(c, *keys)
        c.add("variable_update", ctx="c", name=f"SymVar_{width}", value=hex((1 << 512)-1)).state(*keys[1::2])
        yield c.result()

    for result_width in range(2,513):
        c = Case(f"extension-result-width-{result_width}","extension-result-widths")
        c.bv("a",(1 << (result_width-1))-1,result_width-1)
        for kind in ("sx","zx"):
            c.node(kind,kind,node="a",size_ext=1)
        printers(c,"sx","zx")
        yield c.result()

    for width in range(2, 513):
        left = width//2
        c = Case(f"concat-width-{width}", "concat-widths-and-overloads")
        c.variable(size=left).bv("b", (1 << (width-left))-1, width-left)
        c.node("binary", "concat", left="v", right="b")
        c.node("vector", "concat", children=["v", "b"])
        c.node("list", "concat", children=["v", "b"], list=True)
        c.add("variable_update", ctx="c", name="SymVar_0", value=hex((1 << left)-1))
        printers(c, "binary", "vector", "list")
        yield c.result()

    for width in (1, 2, 7, 8, 31, 32, 33, 64, 127, 255, 256, 511, 512):
        for optimized in (False, True):
            for folded in (False, True):
                for symbolic in (False, True):
                    for kind in ("rol", "ror"):
                        c = Case(f"rotate-{width}-{optimized}-{folded}-{symbolic}-{kind}", "rotation-modes-overloads-and-updates")
                        for mid, enabled in ((1,optimized),(3,folded),(8,symbolic)):
                            c.add("mode", ctx="c", id=mid, enabled=enabled)
                        c.bv("a", (1 << (width-1)) | 1, width).variable(size=width)
                        c.variable("count_var", size=width, id=1)
                        for count in (0,1,width-1,width,width+1,0xffffffff,1 << 32,(1 << 32)+1,(1 << 512)-1):
                            c.bv("count", count, width)
                            c.node("ast", kind, node="a", rotation="count")
                            c.node("integer", kind, node="a", rot=count & 0xffffffff)
                            c.state("ast", "integer")
                        c.node("s", kind, node="v", rotation="count_var")
                        c.add("variable_update", ctx="c", name="SymVar_0", value="0x81")
                        c.add("variable_update", ctx="c", name="SymVar_1", value="0x3")
                        printers(c, "s", "count_var", "v")
                        yield c.result()

    for optimized in (False, True):
        for folded in (False, True):
            for symbolic in (False, True):
                c = Case(f"identity-and-shape-{optimized}-{folded}-{symbolic}", "identity-folding-and-simplifiers")
                for mid, enabled in ((1,optimized),(3,folded),(8,symbolic)):
                    c.add("mode", ctx="c", id=mid, enabled=enabled)
                c.variable(size=32).bv("a", 0x12345678,32)
                for source in ("v","a"):
                    for kind in ("sx","zx"):
                        c.node(kind+source,kind,node=source,size_ext=0).add("compare",left=kind+source,right=source)
                    c.node("full"+source,"extract",node=source,high=31,low=0).add("compare",left="full"+source,right=source)
                    for as_list in (False,True):
                        c.node("one","concat",children=[source],list=as_list).add("compare",left="one",right=source)
                    c.node("swap"+source,"bswap",node=source)
                    for i in range(4):
                        c.node(f"part{i}","extract",node=source,high=31-8*i,low=24-8*i)
                    c.node("joined"+source,"concat",children=[f"part{i}" for i in range(4)])
                    c.add("compare",left="joined"+source,right=source)
                printers(c,"joinedv","joineda","swapv","swapa")
                for kind in ("sx","zx"):
                    c.node("wide",kind,node="v",size_ext=32)
                    c.node("low","extract",node="wide",high=31,low=0).add("compare",left="low",right="v")
                    c.node("subset","extract",node="wide",high=20,low=2).state("subset")
                c.node("nested","extract",node="v",high=28,low=3)
                c.node("nested2","extract",node="nested",high=10,low=2).state("nested2")
                yield c.result()

    for kind in KINDS:
        c = Case(f"mutation-{kind}","mutation-errors-extra-children-and-recovery")
        c.bv("a",0x81).bv("b",3).bv("bad_width",1,7).bv("huge",1,512).variable()
        for name,value in (("zero",0),("one",1),("seven",7),("eight",8),("high",513),("narrow",(1 << 32)+3),("wrap",0xffffffff)):
            c.node(name,"integer",value=hex(value))
        transform(c,"r",kind)
        c.state("r").add("set_child",node="r",index=99,child=None).add("set_child",node="r",index=0,child=None)
        if kind == "bswap":
            c.add("set_child",node="r",index=0,child="bad_width").state("r")
            c.add("set_child",node="r",index=0,child="a").state("r")
        elif kind in ("rol","ror"):
            c.add("set_child",node="r",index=1,child="b").state("r",render=False)
            c.add("set_child",node="r",index=1,child="narrow").state("r")
        elif kind == "extract":
            for index,child in ((0,"b"),(0,"seven"),(1,"high"),(1,"one"),(0,"high"),(0,"seven"),(0,"narrow"),(0,"seven")):
                c.add("set_child",node="r",index=index,child=child).state("r",render=False)
            c.state("r")
        elif kind in ("sx","zx"):
            for child in ("b","high","wrap","narrow","eight"):
                c.add("set_child",node="r",index=0,child=child).state("r",render=False)
            c.state("r")
        elif kind == "concat":
            c.add("set_child",node="r",index=0,child="huge").state("r",render=False)
            c.add("set_child",node="r",index=0,child="a").state("r")
        arity = ARITY[kind]
        c.add("child",key="last",node="r",index=arity-1)
        c.add("resize_children",node="r",count=arity-1).add("init",node="r",parents=False).state("r",render=False)
        c.add("add_child",node="r",child="last").add("init",node="r",parents=False).state("r")
        c.add("add_child",node="r",child="v").add("init",node="r",parents=False).state("r","v")
        c.add("variable_update",ctx="c",name="SymVar_0",value="0xff").state("r")
        c.add("duplicate",key="copy",node="r").state("copy")
        yield c.result()

        c = Case(f"references-and-ownership-{kind}","references-parents-copies-and-contexts")
        c.variable().bv("a",1).bv("b",3)
        transform(c,"r",kind,node="v")
        c.expression(node="r").node("ref","reference",expr="e")
        c.add("duplicate",key="copy",node="ref").add("unroll",key="unrolled",node="ref")
        c.add("variable_update",ctx="c",name="SymVar_0",value="0xa5")
        c.state("r","ref","copy","unrolled")
        c.add("expression_ast",expr="e",node="a").state("ref","copy","unrolled")
        c.add("extract",node="unrolled",unroll=True,reverse=False)
        c.add("context",key="other").add("representation",ctx="other",id=1)
        transform(c,"mixed",kind,node="v",ctx="other")
        c.state("mixed").add("watch_context",key="c",ctx="c").add("drop_context",key="c").state("mixed")
        c.add("alive_context",key="c")
        yield c.result()

    for folded in (False,True):
        c = Case(f"raw-or-{folded}","unmasked-or-descendants")
        c.bv("a",1).bv("wide",256,16).binary("raw","or","a","wide").bv("b",1)
        c.add("mode",ctx="c",id=3,enabled=folded)
        keys = ["raw"]
        for kind in KINDS:
            transform(c,kind,kind,node="raw")
            keys.append(kind)
        c.node("reverse","concat",children=["b","raw"])
        for kind in ("rol","ror"):
            for count in (0,1,8,9,0xffffffff):
                c.node("r",kind,node="raw",rot=count).state("r")
        printers(c,*keys,"reverse")
        yield c.result()

    for kind in KINDS:
        for optimized in (False,True):
            for folded in (False,True):
                for symbolic in (False,True):
                    c=Case(f"mixed-context-{kind}-{optimized}-{folded}-{symbolic}","mixed-context-modes")
                    c.add("context",key="other").bv("a",0x81).bv("b",2)
                    for mid,enabled in ((1,optimized),(3,folded),(8,symbolic)):
                        c.add("mode",ctx="other",id=mid,enabled=enabled)
                    c.add("representation",ctx="other",id=1)
                    transform(c,"r",kind,ctx="other")
                    c.state("r")
                    if kind=="concat":
                        c.node("binary","concat",ctx="other",left="a",right="b").state("binary")
                        c.node("singleton","concat",ctx="other",children=["a"],list=True).state("singleton")
                        c.add("compare",left="singleton",right="a")
                    c.add("watch_context",key="c",ctx="c").add("drop_context",key="c").state("r").add("alive_context",key="c")
                    yield c.result()

    for kind in ("rol","ror","extract","sx","zx"):
        c=Case(f"large-integer-printers-{kind}","integer-payload-narrowing-and-printers")
        c.bv("a",0x81).bv("b",1)
        transform(c,"r",kind)
        slot=1 if kind in ("rol","ror") else 0
        c.add("set_child",node="r",index=slot,child="b")
        printers(c,"r")
        for value in (1<<32,(1<<32)+3,(1<<256)+3,(1<<512)-1):
            # EXTRACT requires a high bound at least its low bound. Values
            # ending in 0xffffffff are invalid there, so record cache state
            # without rendering and restore a supported bound afterward.
            c.node("payload","integer",value=hex(value))
            c.add("set_child",node="r",index=slot,child="payload")
            if kind=="extract" and value==(1<<512)-1:
                c.state("r",render=False)
            else:
                printers(c,"r")
        yield c.result()

    c=Case("full-width-extract-by-mutation","identity-folding-and-simplifiers")
    c.bv("a",(1<<512)-1,512)
    c.node("r","extract",node="a",high=510,low=0).node("high","integer",value="0x1ff")
    c.add("set_child",node="r",index=0,child="high")
    printers(c,"r")
    c.add("compare",left="r",right="a")
    yield c.result()

    c = Case("constructor-errors","constructor-errors")
    c.bv("a",1).bv("b",2,16).bv("big",1,512)
    for high,low in ((1,2),(8,0),(512,0),(0xffffffff,0xffffffff)):
        c.node("bad","extract",node="a",high=high,low=low)
    for kind in ("sx","zx"):
        for ext in (505,512,0xfffffff9,0xfffffffa,0xffffffff):
            c.node("r",kind,node="a",size_ext=ext)
            if ext>=0xfffffff9:
                printers(c,"r")
        c.state("r")
    c.node("empty","concat",children=[]).node("emptylist","concat",children=[],list=True)
    c.node("oversize","concat",children=["a","big"])
    for kind in ("rol","ror"):
        for symbolic in (False,True):
            c.add("mode",ctx="c",id=8,enabled=symbolic)
            c.node("r",kind,node="a",rotation="b").state("r")
    yield c.result()

    for kind in KINDS:
        for target in (511,512,513):
            c = Case(f"depth-{kind}-{target}","hash-depth-boundaries")
            c.bv("a",1).bv("b",1)
            for i in range(target-3):
                c.binary("chain"+str(i),"add","a" if i==0 else "chain"+str(i-1),"b")
            transform(c,"r",kind,node="chain"+str(target-4))
            c.state("r",render=False).add("duplicate",key="copy",node="r").state("copy",render=False)
            yield c.result()
