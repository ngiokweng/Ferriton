//! Exhaustive unsigned estimate indices and symbolic SIMD/SVE dependencies.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context(vl: u32) -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c.set_sve_vector_length(vl).unwrap();
    c
}
fn write(c: &mut ArmContext, name: &str, value: BigUint) {
    c.write_register(&c.register(name).unwrap(), &value, false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}
fn pack(values: &[u32]) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(0u32.into(), |v, (i, x)| v | (BigUint::from(*x) << (i * 32)))
}
fn execute(c: &mut ArmContext, word: u32) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i)
            .unwrap_or_else(|e| { panic!("{word:08x} {}: {e}", i.borrow().disassembly()) }),
        ExecutionFault::NoFault
    );
}
fn reference(value: u32, root: bool) -> u32 {
    if value < if root { 0x40000000 } else { 0x80000000 } {
        return u32::MAX;
    }
    let a = (value >> 23) as u64;
    let estimate = if root {
        let a = if a < 256 {
            a * 2 + 1
        } else {
            ((a >> 1) * 2 + 1) * 2
        };
        let mut b = 512;
        while a * (b + 1) * (b + 1) < 1 << 28 {
            b += 1;
        }
        b.div_ceil(2)
    } else {
        ((1u64 << 19) / (a * 2 + 1)).div_ceil(2)
    };
    (estimate as u32) << 23
}

#[test]
fn unsigned_estimates_cover_every_architectural_index_without_fp_side_effects() {
    for root in [false, true] {
        let mut c = context(2048);
        write(&mut c, "p0", (BigUint::from(1u32) << 256) - 1u32);
        write(&mut c, "fpsr", 0x81u32.into());
        let control = c.register("fpcr").unwrap();
        c.symbolize_register(&control, "unused FP control".into())
            .unwrap();
        c.set_register_taint(&control, true).unwrap();
        for batch in 0..8u32 {
            let source = (batch * 64..batch * 64 + 64)
                .map(|i| (i << 23) | 0x123456)
                .collect::<Vec<_>>();
            write(&mut c, "z1", pack(&source));
            execute(&mut c, if root { 0x4481a020 } else { 0x4480a020 });
            assert_eq!(
                read(&mut c, "z0"),
                pack(
                    &source
                        .iter()
                        .map(|v| reference(*v, root))
                        .collect::<Vec<_>>()
                )
            );
            assert!(!c.is_register_tainted(&c.register("z0").unwrap()).unwrap());
        }
        assert_eq!(read(&mut c, "fpsr"), 0x81u32.into());
    }
}

#[test]
fn fixed_estimates_clear_upper_vector_bits_and_keep_symbolic_sources() {
    for (word, root, lanes) in [
        (0x0ea1c820, false, 2),
        (0x4ea1c820, false, 4),
        (0x2ea1c820, true, 2),
        (0x6ea1c820, true, 4),
    ] {
        let mut c = context(512);
        write(&mut c, "z0", (BigUint::from(1u32) << 512) - 1u32);
        let values = [0x80000000, u32::MAX, 0x40000000, 0x7fffffff];
        write(&mut c, "q1", pack(&values));
        let source = c.register("q1").unwrap();
        let variable = c
            .symbolize_register(&source, "unsigned estimate input".into())
            .unwrap();
        c.set_register_taint(&source, true).unwrap();
        execute(&mut c, word);
        let dst = c.register("z0").unwrap();
        let result = c.register_ast(&dst).unwrap();
        assert_eq!(
            result.evaluate(),
            pack(
                &values[..lanes]
                    .iter()
                    .map(|v| reference(*v, root))
                    .collect::<Vec<_>>()
            )
        );
        c.set_concrete_variable_value(&variable, pack(&[0, 0xc0000000, 1, 0x60000000]))
            .unwrap();
        assert_eq!(
            result.evaluate(),
            pack(
                &[0, 0xc0000000, 1, 0x60000000][..lanes]
                    .iter()
                    .map(|v| reference(*v, root))
                    .collect::<Vec<_>>()
            )
        );
        assert!(c.is_register_tainted(&dst).unwrap());
    }
}
