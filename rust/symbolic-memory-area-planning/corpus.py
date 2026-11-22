"""A bounded matrix of native area contracts, including non-access lengths."""

ARCHITECTURES = ("arm32", "aarch64")
MODES = ("bitvector", "aligned", "array", "array-aligned", "array-optimized")
BASE = 0x1000
SIZES = (0, 1, 3, 5, 17, 65, 129)


def workloads():
    for arch in ARCHITECTURES:
        for mode in MODES:
            for fixture in ("read", "symbolize"):
                for size in SIZES:
                    yield dict(arch=arch, mode=mode, fixture=fixture, base=BASE, size=size)
            for size in (1, 3, 5):
                yield dict(arch=arch, mode=mode, fixture="resymbolize", base=BASE, size=size)
            for fixture, size in (("sparse", 5), ("concretize-byte-flags", 3),
                                  ("concretize-access-flags", 2), ("empty", 0),
                                  ("mode-transition", 3)):
                yield dict(arch=arch, mode=mode, fixture=fixture, base=BASE, size=size)
            for base in (0xFFFFFFFE, 0x100000000, 0xFFFFFFFFFFFFFFFE):
                yield dict(arch=arch, mode=mode, fixture="symbolize", base=base, size=5)
