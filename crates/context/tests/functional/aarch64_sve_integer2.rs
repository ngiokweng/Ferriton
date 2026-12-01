//! SVE2 integer boundary values and symbolic shift-count and mask dependencies.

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
fn pack(bits: u32, values: &[u64]) -> BigUint {
    values.iter().enumerate().fold(0u32.into(), |v, (i, x)| {
        v | (BigUint::from(*x) << (i as u32 * bits))
    })
}
fn execute(c: &mut ArmContext, word: u32) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i)
            .unwrap_or_else(|e| panic!("{word:08x} {}: {e}", i.borrow().disassembly())),
        ExecutionFault::NoFault
    );
}

#[test]
fn halving_and_mixed_saturating_operations_cover_all_byte_inputs() {
    for (word, kind) in [
        (0x44108040, 0),
        (0x44128040, 1),
        (0x44178040, 2),
        (0x441c8040, 3),
        (0x441d8040, 4),
    ] {
        let mut c = context(2048);
        write(&mut c, "p0", (BigUint::from(1u32) << 256) - 1u32);
        for other in [0u64, 1, 127, 128, 255] {
            let a = (0..256).collect::<Vec<u64>>();
            let b = vec![other; 256];
            write(&mut c, "z0", pack(8, &a));
            write(&mut c, "z2", pack(8, &b));
            let expected = a
                .iter()
                .map(|v| {
                    let s = *v as u8 as i8 as i32;
                    let t = other as u8 as i8 as i32;
                    let value = match kind {
                        0 => (s + t) >> 1,
                        1 => (s - t) >> 1,
                        2 => (other as i32 - *v as i32) >> 1,
                        3 => (s + other as i32).clamp(-128, 127),
                        _ => (*v as i32 + t).clamp(0, 255),
                    };
                    value as u8 as u64
                })
                .collect::<Vec<_>>();
            execute(&mut c, word);
            assert_eq!(read(&mut c, "z0"), pack(8, &expected), "{word:08x} {other}");
            assert_eq!(read(&mut c, "fpsr"), 0u32.into());
        }
    }
}

#[test]
fn pairwise_results_interleave_sources_and_long_accumulates() {
    let mut c = context(256);
    write(&mut c, "p0", 0x1111_1111u32.into());
    write(&mut c, "z0", pack(32, &[1, 2, 3, 4, 5, 6, 7, 8]));
    write(&mut c, "z2", pack(32, &[10, 20, 30, 40, 50, 60, 70, 80]));
    execute(&mut c, 0x4491a040);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[3, 30, 7, 70, 11, 110, 15, 150])
    );
    write(&mut c, "z0", pack(32, &[1, 2, 3, 4, 5, 6, 7, 8]));
    execute(&mut c, 0x4494a040);
    assert_eq!(read(&mut c, "z0"), pack(32, &[2, 20, 4, 40, 6, 60, 8, 80]));
    write(&mut c, "z0", pack(32, &[1; 8]));
    write(
        &mut c,
        "z1",
        pack(
            16,
            &[
                0xffff, 2, 0x8000, 0x8000, 0x7fff, 0x7fff, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
            ],
        ),
    );
    execute(&mut c, 0x4484a020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[2, 0xffff0001, 65535, 16, 20, 24, 28, 32])
    );
}

#[test]
fn shifts_use_full_signed_elements_and_keep_symbolic_counts() {
    let mut c = context(128);
    write(&mut c, "p0", 0x5555u32.into());
    let data = [0x7fff, 0x8000, 3, 0xfffd, 1, 0xffff, 0x1234, 0x8000];
    let count = [1, 1, 0xffff, 0xffff, 257, 0xff00, 0, 0x8000];
    write(&mut c, "z0", pack(16, &data));
    write(&mut c, "z2", pack(16, &count));
    let reg = c.register("z2").unwrap();
    let variable = c
        .symbolize_register(&reg, "full shift counts".into())
        .unwrap();
    c.set_register_taint(&reg, true).unwrap();
    execute(&mut c, 0x44428040);
    let out = c.register("z0").unwrap();
    let result = c.register_ast(&out).unwrap();
    assert_eq!(
        result.evaluate(),
        pack(16, &[0xfffe, 0, 2, 0xffff, 0, 0, 0x1234, 0])
    );
    c.set_concrete_variable_value(&variable, pack(16, &[0xffff; 8]))
        .unwrap();
    assert_eq!(
        result.evaluate(),
        pack(16, &[0x4000, 0xc000, 2, 0xffff, 1, 0, 0x091a, 0xc000])
    );
    assert!(c.is_register_tainted(&out).unwrap());
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
    let mut c = context(128);
    write(&mut c, "p0", 0x5555u32.into());
    write(
        &mut c,
        "z0",
        pack(16, &[1, 0xffff, 0x8000, 0x7fff, 0, 5, 100, 3]),
    );
    write(
        &mut c,
        "z2",
        pack(16, &[16, 16, 1, 1, 1000, 0xffff, 0xfffe, 0xfff0]),
    );
    execute(&mut c, 0x444b8040);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[65535, 65535, 65535, 65534, 0, 3, 25, 0])
    );
}

#[test]
fn immediate_shifts_insert_accumulate_and_round_toward_zero() {
    let mut c = context(128);
    write(&mut c, "p0", 0x0101u32.into());
    write(&mut c, "z0", pack(64, &[u64::MAX, 0x8000_0000_0000_0000]));
    execute(&mut c, 0x04848000);
    assert_eq!(read(&mut c, "z0"), 0u32.into());
    write(&mut c, "z0", pack(64, &[7, 8]));
    write(&mut c, "z1", pack(64, &[u64::MAX, 1]));
    execute(&mut c, 0x4580ec20);
    assert_eq!(read(&mut c, "z0"), pack(64, &[8, 8]));
    write(&mut c, "z0", pack(8, &[0xe0; 16]));
    write(&mut c, "z1", pack(8, &[0xab; 16]));
    execute(&mut c, 0x450df020);
    assert_eq!(read(&mut c, "z0"), pack(8, &[0xf5; 16]));
    write(&mut c, "z0", pack(16, &[0x000f; 8]));
    write(&mut c, "z1", pack(16, &[0x1234; 8]));
    execute(&mut c, 0x4514f420);
    assert_eq!(read(&mut c, "z0"), pack(16, &[0x234f; 8]));
}

#[test]
fn multiply_high_saturation_and_fused_rounding_use_wide_intermediates() {
    let mut c = context(128);
    write(
        &mut c,
        "z1",
        pack(16, &[0x8000, 0x7fff, 0x4000, 0xc000, 1, 0xffff, 123, 456]),
    );
    write(
        &mut c,
        "z2",
        pack(16, &[0x8000, 0x7fff, 0x4000, 0x4000, 0x7fff, 0x8000, 2, 3]),
    );
    execute(&mut c, 0x04627020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[0x7fff, 0x7ffe, 0x2000, 0xe000, 0, 1, 0, 0])
    );
    write(
        &mut c,
        "z0",
        pack(32, &[0x7fffffff, 0x80000000, 1, 0xffffffff]),
    );
    write(
        &mut c,
        "z1",
        pack(32, &[0x80000000, 0x7fffffff, 0x40000000, 0xffffffff]),
    );
    write(
        &mut c,
        "z2",
        pack(32, &[0x80000000, 0x7fffffff, 0x40000000, 0x40000000]),
    );
    execute(&mut c, 0x44827020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0x7fffffff, 0xfffffffe, 0x20000001, 0xffffffff])
    );
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
}

#[test]
fn three_input_boolean_operators_preserve_selector_dependencies() {
    for (word, kind) in [
        (0x04613840, 0),
        (0x04613c40, 1),
        (0x04a13c40, 2),
        (0x04e13c40, 3),
    ] {
        let mut c = context(128);
        let a = 0xa5a5_a5a5_a5a5_a5a5u64;
        let b = 0x1234_5678_9abc_def0u64;
        let d = 0xff00_ff00_ff00_ff00u64;
        write(&mut c, "z0", pack(64, &[a; 2]));
        write(&mut c, "z1", pack(64, &[b; 2]));
        write(&mut c, "z2", pack(64, &[d; 2]));
        let reg = c.register("z2").unwrap();
        let var = c
            .symbolize_register(&reg, "Boolean selector".into())
            .unwrap();
        execute(&mut c, word);
        let out = c.register_ast(&c.register("z0").unwrap()).unwrap();
        let reference = |selector: u64| match kind {
            0 => a ^ (b & !selector),
            1 => (!a & selector) | (b & !selector),
            2 => (a & selector) | (!b & !selector),
            _ => !((a & selector) | (b & !selector)),
        };
        assert_eq!(out.evaluate(), pack(64, &[reference(d); 2]));
        c.set_concrete_variable_value(&var, pack(64, &[!d; 2]))
            .unwrap();
        assert_eq!(out.evaluate(), pack(64, &[reference(!d); 2]));
    }
}

#[test]
fn narrowing_shift_and_high_half_arithmetic_interleave_bottom_and_top() {
    let mut c = context(128);
    write(
        &mut c,
        "z1",
        pack(16, &[0x7fff, 0x8000, 0xffff, 2040, 2048, 0, 8, 7]),
    );
    execute(&mut c, 0x452d2020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            8,
            &[127, 0, 128, 0, 255, 0, 127, 0, 127, 0, 0, 0, 1, 0, 0, 0]
        )
    );
    execute(&mut c, 0x452c3420);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            8,
            &[
                127, 255, 128, 255, 255, 255, 127, 127, 127, 128, 0, 0, 1, 0, 0, 0
            ]
        )
    );
    write(
        &mut c,
        "z1",
        pack(32, &[0x7fffffff, 0x80000000, 0xffff8000, 0x00008000]),
    );
    execute(&mut c, 0x45300820);
    assert_eq!(read(&mut c, "z0"), pack(16, &[32768, 0, 0, 0, 0, 0, 1, 0]));
    write(
        &mut c,
        "z1",
        pack(16, &[0xffff, 0xffff, 0, 0, 0x1234, 0x5678, 1, 0x8000]),
    );
    write(
        &mut c,
        "z2",
        pack(16, &[1, 0xffff, 0xffff, 0, 0x4321, 0xabcd, 0xffff, 0x8000]),
    );
    execute(&mut c, 0x45626020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(8, &[0, 0, 255, 0, 255, 0, 0, 0, 0x55, 0, 2, 0, 0, 0, 0, 0])
    );
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
}

#[test]
fn widening_doubling_products_saturate_before_accumulating() {
    let mut c = context(128);
    write(
        &mut c,
        "z0",
        pack(32, &[0x80000000, 0x7fffffff, 1, 0xffffffff]),
    );
    write(
        &mut c,
        "z1",
        pack(16, &[0x8000, 9, 0x7fff, 10, 0x4000, 11, 0xffff, 12]),
    );
    write(
        &mut c,
        "z2",
        pack(16, &[0x8000, 13, 0x7fff, 14, 0x4000, 15, 0x8000, 16]),
    );
    execute(&mut c, 0x44826020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0xffffffff, 0x7fffffff, 0x20000001, 0xffff])
    );
    write(
        &mut c,
        "z1",
        pack(
            8,
            &[0x80, 1, 0x7f, 2, 0xff, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],
        ),
    );
    write(
        &mut c,
        "z2",
        pack(
            8,
            &[0x7f, 1, 0x80, 2, 0x7f, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],
        ),
    );
    execute(&mut c, 0x45423020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[255, 255, 128, 0, 0, 0, 0, 0])
    );
}

#[test]
fn overwritten_destination_does_not_create_a_false_taint_dependency() {
    let mut c = context(128);
    let dst = c.register("z0").unwrap();
    c.set_register_taint(&dst, true).unwrap();
    c.symbolize_register(&dst, "overwritten destination".into())
        .unwrap();
    write(&mut c, "z1", pack(16, &[0x8000; 8]));
    write(&mut c, "z2", pack(16, &[0x8000; 8]));
    execute(&mut c, 0x04627020);
    assert!(!c.is_register_tainted(&dst).unwrap());
    assert!(!c.register_ast(&dst).unwrap().is_symbolized());
}
