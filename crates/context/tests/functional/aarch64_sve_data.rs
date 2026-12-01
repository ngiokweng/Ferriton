//! SVE permutations across vector boundaries and SVE2 arithmetic selection.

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
fn pack(bits: u32, values: &[u64]) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(BigUint::from(0u32), |v, (i, x)| {
            v | (BigUint::from(*x) << (i as u32 * bits))
        })
}
fn unpack(bits: u32, lanes: usize, value: BigUint) -> Vec<u64> {
    let mask = (BigUint::from(1u32) << bits) - 1u32;
    (0..lanes)
        .map(|i| {
            ((&value >> (i as u32 * bits)) & &mask)
                .iter_u64_digits()
                .next()
                .unwrap_or(0)
        })
        .collect()
}

#[test]
fn permutations_use_the_whole_vector_and_preserve_predicate_groups() {
    for vl in [128, 384, 512, 2048] {
        let mut c = context(vl);
        let n = (vl / 32) as usize;
        let a = (1..=n as u64).collect::<Vec<_>>();
        let b = (101..101 + n as u64).collect::<Vec<_>>();
        write(&mut c, "z1", pack(32, &a));
        write(&mut c, "z2", pack(32, &b));
        execute(&mut c, 0x05a26020);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a[..n / 2]
                .iter()
                .zip(&b[..n / 2])
                .flat_map(|(x, y)| [*x, *y])
                .collect::<Vec<_>>()
        );
        execute(&mut c, 0x05a26420);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a[n / 2..]
                .iter()
                .zip(&b[n / 2..])
                .flat_map(|(x, y)| [*x, *y])
                .collect::<Vec<_>>()
        );
        execute(&mut c, 0x05a26820);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a.iter()
                .step_by(2)
                .chain(b.iter().step_by(2))
                .copied()
                .collect::<Vec<_>>()
        );
        execute(&mut c, 0x05a26c20);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a.iter()
                .skip(1)
                .step_by(2)
                .chain(b.iter().skip(1).step_by(2))
                .copied()
                .collect::<Vec<_>>()
        );
        execute(&mut c, 0x05a27020);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a.iter()
                .step_by(2)
                .zip(b.iter().step_by(2))
                .flat_map(|(x, y)| [*x, *y])
                .collect::<Vec<_>>()
        );
        execute(&mut c, 0x05a27420);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a.iter()
                .skip(1)
                .step_by(2)
                .zip(b.iter().skip(1).step_by(2))
                .flat_map(|(x, y)| [*x, *y])
                .collect::<Vec<_>>()
        );
        execute(&mut c, 0x05b83820);
        assert_eq!(
            unpack(32, n, read(&mut c, "z0")),
            a.iter().rev().copied().collect::<Vec<_>>()
        );
    }
    let mut c = context(128);
    write(&mut c, "p1", 0x4321u32.into());
    write(&mut c, "p2", 0xdcba_u32.into());
    for (word, expected) in [
        (0x05a24020, 0xb2a1),
        (0x05a24420, 0xd4c3),
        (0x05a24820, 0xca31),
        (0x05a25020, 0xc3a1),
        (0x05b44020, 0x1234),
    ] {
        execute(&mut c, word);
        assert_eq!(read(&mut c, "p0"), BigUint::from(expected as u32));
    }
}

#[test]
fn table_indices_remain_symbolic_and_can_cross_128_bit_chunks() {
    let mut c = context(512);
    let table = (1..=64).collect::<Vec<u64>>();
    write(&mut c, "z1", pack(8, &table));
    let mut indices = vec![0; 64];
    indices[..5].copy_from_slice(&[31, 63, 64, 255, 16]);
    write(&mut c, "z2", pack(8, &indices));
    let index = c.register("z2").unwrap();
    let variable = c
        .symbolize_register(&index, "lookup indices".into())
        .unwrap();
    c.set_register_taint(&index, true).unwrap();
    execute(&mut c, 0x05223020);
    assert_eq!(&unpack(8, 64, read(&mut c, "z0"))[..5], &[32, 64, 0, 0, 17]);
    let output = c.register("z0").unwrap();
    let root = c.register_ast(&output).unwrap();
    c.set_concrete_variable_value(&variable, pack(8, &[47; 64]))
        .unwrap();
    assert_eq!(root.evaluate(), pack(8, &[48; 64]));
    assert!(c.is_register_tainted(&output).unwrap());
    c.concretize_register(&index).unwrap();
    write(&mut c, "z0", pack(8, &[0xaa; 64]));
    write(&mut c, "z2", pack(8, &indices));
    execute(&mut c, 0x05222c20);
    assert_eq!(
        &unpack(8, 64, read(&mut c, "z0"))[..5],
        &[32, 64, 0xaa, 0xaa, 17]
    );

    write(&mut c, "z2", pack(8, &[99; 64]));
    write(&mut c, "z3", pack(8, &[64; 64]));
    execute(&mut c, 0x05232820);
    assert_eq!(read(&mut c, "z0"), pack(8, &[99; 64]));
}

#[test]
fn compact_splice_and_last_select_follow_symbolic_masks() {
    let mut c = context(128);
    write(&mut c, "z0", pack(32, &[10, 20, 30, 40]));
    write(&mut c, "z1", pack(32, &[1, 2, 3, 4]));
    write(&mut c, "p0", 0x1010u32.into());
    let p = c.register("p0").unwrap();
    let variable = c.symbolize_register(&p, "selection mask".into()).unwrap();
    c.set_register_taint(&p, true).unwrap();
    execute(&mut c, 0x05a18020);
    assert_eq!(read(&mut c, "z0"), pack(32, &[2, 4, 0, 0]));
    let out = c.register("z0").unwrap();
    let compact = c.register_ast(&out).unwrap();
    c.set_concrete_variable_value(&variable, 0x0101u32.into())
        .unwrap();
    assert_eq!(compact.evaluate(), pack(32, &[1, 3, 0, 0]));
    assert!(c.is_register_tainted(&out).unwrap());
    c.concretize_register(&p).unwrap();
    write(&mut c, "p0", 0x1010u32.into());
    c.concretize_register(&out).unwrap();
    write(&mut c, "z0", pack(32, &[10, 20, 30, 40]));
    execute(&mut c, 0x05ac8020);
    assert_eq!(read(&mut c, "z0"), pack(32, &[20, 30, 40, 1]));
    execute(&mut c, 0x05a0a020);
    assert_eq!(read(&mut c, "w0"), 1u32.into());
    execute(&mut c, 0x05a1a020);
    assert_eq!(read(&mut c, "w0"), 4u32.into());
    write(&mut c, "p0", 0u32.into());
    write(&mut c, "w0", 99u32.into());
    execute(&mut c, 0x05b0a020);
    assert_eq!(read(&mut c, "w0"), 99u32.into());
    execute(&mut c, 0x05a1a020);
    assert_eq!(read(&mut c, "w0"), 4u32.into());
    execute(&mut c, 0x05a0a020);
    assert_eq!(read(&mut c, "w0"), 1u32.into());
}

#[test]
fn extract_and_insert_handle_offsets_beyond_runtime_vl() {
    let mut c = context(128);
    let a = (1..=16).collect::<Vec<u64>>();
    let b = (101..=116).collect::<Vec<u64>>();
    write(&mut c, "z0", pack(8, &a));
    write(&mut c, "z1", pack(8, &b));
    execute(&mut c, 0x05201c20);
    assert_eq!(
        unpack(8, 16, read(&mut c, "z0")),
        a[7..].iter().chain(&b[..7]).copied().collect::<Vec<_>>()
    );
    write(&mut c, "z0", pack(8, &a));
    execute(&mut c, 0x05240020);
    assert_eq!(read(&mut c, "z0"), pack(8, &a));
    write(&mut c, "z0", pack(32, &[1, 2, 3, 4]));
    write(&mut c, "w1", 99u32.into());
    execute(&mut c, 0x05a43820);
    assert_eq!(read(&mut c, "z0"), pack(32, &[99, 1, 2, 3]));
    c.concretize_register(&c.register("z0").unwrap()).unwrap();
    write(&mut c, "z1", pack(8, &a));
    write(&mut c, "z2", pack(8, &b));
    execute(&mut c, 0x05601c20);
    assert_eq!(
        unpack(8, 16, read(&mut c, "z0")),
        a[7..].iter().chain(&b[..7]).copied().collect::<Vec<_>>()
    );
    write(&mut c, "z1", pack(32, &[1, 2, 3, 4]));
    write(&mut c, "z2", pack(32, &[11, 12, 13, 14]));
    write(&mut c, "p0", 0x0100u32.into());
    execute(&mut c, 0x05ad8020);
    assert_eq!(read(&mut c, "z0"), pack(32, &[3, 11, 12, 13]));
}

#[test]
fn widening_selects_alternating_sources_and_preserves_symbolic_signed_products() {
    let mut c = context(256);
    write(
        &mut c,
        "z1",
        pack(
            16,
            &[
                0xffff, 2, 0xfffe, 4, 0xfffd, 6, 0xfffc, 8, 0xfffb, 10, 0xfffa, 12, 0xfff9, 14,
                0xfff8, 16,
            ],
        ),
    );
    write(
        &mut c,
        "z2",
        pack(
            16,
            &[
                10, 11, 20, 21, 30, 31, 40, 41, 50, 51, 60, 61, 70, 71, 80, 81,
            ],
        ),
    );
    let neg = |n: i32| n as u32 as u64;
    for (word, expected) in [
        (0x45820020, vec![9, 18, 27, 36, 45, 54, 63, 72]),
        (0x45820420, vec![13, 25, 37, 49, 61, 73, 85, 97]),
        (0x45828020, vec![10, 19, 28, 37, 46, 55, 64, 73]),
        (
            0x45828820,
            vec![
                neg(-12),
                neg(-23),
                neg(-34),
                neg(-45),
                neg(-56),
                neg(-67),
                neg(-78),
                neg(-89),
            ],
        ),
        (
            0x45827020,
            vec![
                neg(-10),
                neg(-40),
                neg(-90),
                neg(-160),
                neg(-250),
                neg(-360),
                neg(-490),
                neg(-640),
            ],
        ),
    ] {
        execute(&mut c, word);
        assert_eq!(read(&mut c, "z0"), pack(32, &expected));
    }
    let input = c.register("z1").unwrap();
    let variable = c
        .symbolize_register(&input, "signed factors".into())
        .unwrap();
    c.set_register_taint(&input, true).unwrap();
    execute(&mut c, 0x45827020);
    let output = c.register("z0").unwrap();
    let root = c.register_ast(&output).unwrap();
    c.set_concrete_variable_value(&variable, pack(16, &[1; 16]))
        .unwrap();
    assert_eq!(root.evaluate(), pack(32, &[10, 20, 30, 40, 50, 60, 70, 80]));
    assert!(c.is_register_tainted(&output).unwrap());
    c.concretize_register(&input).unwrap();
    write(&mut c, "z1", pack(16, &[1; 16]));
    execute(&mut c, 0x44aac820);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[21, 21, 21, 21, 61, 61, 61, 61])
    );
}

#[test]
fn narrowing_saturates_and_inserts_alternating_elements_without_updating_qc() {
    let mut c = context(128);
    write(
        &mut c,
        "z1",
        pack(32, &[0x7fff_ffff, 0x8000_0000, 1234, 0xffff_ffff]),
    );
    write(&mut c, "fpsr", 17u32.into());
    execute(&mut c, 0x45304020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[0x7fff, 0, 0x8000, 0, 1234, 0, 0xffff, 0])
    );
    write(&mut c, "z0", pack(16, &[1, 2, 3, 4, 5, 6, 7, 8]));
    execute(&mut c, 0x45304420);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[1, 0x7fff, 3, 0x8000, 5, 1234, 7, 0xffff])
    );
    execute(&mut c, 0x45305020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[0xffff, 0, 0, 0, 1234, 0, 0, 0])
    );
    assert_eq!(read(&mut c, "fpsr"), 17u32.into());
    write(&mut c, "z1", pack(32, &[15, 16, 0xffff_ffff, 7]));
    execute(&mut c, 0x453d1020);
    assert_eq!(read(&mut c, "z0"), pack(16, &[1, 0, 2, 0, 0xffff, 0, 0, 0]));
    execute(&mut c, 0x453d1c20);
    assert_eq!(read(&mut c, "z0"), pack(16, &[1, 2, 2, 2, 0xffff, 0, 0, 1]));
}

#[test]
fn floating_conversions_use_container_predicates_and_ignore_half_ahp() {
    let mut c = context(128);
    write(&mut c, "p0", 0x0101u32.into());
    write(
        &mut c,
        "z1",
        pack(64, &[(-1.75f64).to_bits(), 2.5f64.to_bits()]),
    );
    execute(&mut c, 0x65d8a020);
    assert_eq!(read(&mut c, "z0"), pack(64, &[u64::MAX, 2]));
    execute(&mut c, 0x65caa020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(64, &[(-1.75f32).to_bits().into(), 2.5f32.to_bits().into()])
    );
    write(
        &mut c,
        "z1",
        pack(
            32,
            &[
                1.0f32.to_bits().into(),
                0x7f80_0001,
                2.0f32.to_bits().into(),
                0x7f80_0001,
            ],
        ),
    );
    write(&mut c, "fpsr", 0u32.into());
    execute(&mut c, 0x65cba020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(64, &[1.0f64.to_bits(), 2.0f64.to_bits()])
    );
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
    let source = c.register("z1").unwrap();
    let variable = c
        .symbolize_register(&source, "convert source".into())
        .unwrap();
    c.set_register_taint(&source, true).unwrap();
    execute(&mut c, 0x65cba020);
    let out = c.register("z0").unwrap();
    let root = c.register_ast(&out).unwrap();
    c.set_concrete_variable_value(
        &variable,
        pack(
            32,
            &[3.0f32.to_bits().into(), 0, 4.0f32.to_bits().into(), 0],
        ),
    )
    .unwrap();
    assert_eq!(
        root.evaluate(),
        pack(64, &[3.0f64.to_bits(), 4.0f64.to_bits()])
    );
    assert!(c.is_register_tainted(&out).unwrap());
    c.concretize_register(&source).unwrap();
    c.concretize_register(&out).unwrap();
    write(&mut c, "fpcr", (1u32 << 26).into());
    write(&mut c, "p0", 0x1111u32.into());
    write(&mut c, "z0", pack(16, &[11, 12, 13, 14, 15, 16, 17, 18]));
    write(
        &mut c,
        "z1",
        pack(32, &[0x7f80_0000, 0x3f80_0000, 0xc000_0000, 0x3f00_0000]),
    );
    execute(&mut c, 0x6488a020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[11, 0x7c00, 13, 0x3c00, 15, 0xc000, 17, 0x3800])
    );
    execute(&mut c, 0x658aa020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[0x7f80, 0, 0x3f80, 0, 0xc000, 0, 0x3f00, 0])
    );
    execute(&mut c, 0x648aa020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            16,
            &[
                0x7f80, 0x7f80, 0x3f80, 0x3f80, 0xc000, 0xc000, 0x3f00, 0x3f00
            ]
        )
    );
    write(
        &mut c,
        "z1",
        pack(
            16,
            &[
                0x7c01, 0x3c00, 0x7c01, 0x4000, 0x7c01, 0xc000, 0x7c01, 0x3800,
            ],
        ),
    );
    write(&mut c, "fpsr", 0u32.into());
    execute(&mut c, 0x6489a020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0x3f80_0000, 0x4000_0000, 0xc000_0000, 0x3f00_0000])
    );
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
    write(&mut c, "z1", pack(64, &[(-2i64) as u64, 3]));
    execute(&mut c, 0x65d4a020);
    assert_eq!(read(&mut c, "z0"), pack(64, &[0xc000_0000, 0x4040_0000]));
    write(&mut c, "z1", pack(32, &[u32::MAX.into(), 0, 1, 0]));
    execute(&mut c, 0x65d1a020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(64, &[4294967295.0f64.to_bits(), 1.0f64.to_bits()])
    );
    write(&mut c, "z1", pack(32, &[0xbfc0_0000, 0, 0x4020_0000, 0]));
    execute(&mut c, 0x65dda020);
    assert_eq!(read(&mut c, "z0"), pack(64, &[0, 2]));
    assert_eq!(read(&mut c, "fpsr"), 0x11u32.into());
}

#[test]
fn indexed_fma_uses_each_128_bit_segment_and_inactive_fadda_preserves_minus_zero() {
    let mut c = context(256);
    let bits = |x: f32| u64::from(x.to_bits());
    write(&mut c, "z0", pack(32, &[bits(1.0); 8]));
    write(&mut c, "z1", pack(32, &[bits(2.0); 8]));
    write(
        &mut c,
        "z2",
        pack(
            32,
            &[
                bits(0.0),
                bits(0.0),
                bits(0.0),
                bits(3.0),
                bits(0.0),
                bits(0.0),
                bits(0.0),
                bits(5.0),
            ],
        ),
    );
    execute(&mut c, 0x64ba0020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            32,
            &[
                bits(7.0),
                bits(7.0),
                bits(7.0),
                bits(7.0),
                bits(11.0),
                bits(11.0),
                bits(11.0),
                bits(11.0)
            ]
        )
    );
    c.concretize_register(&c.register("z0").unwrap()).unwrap();
    write(&mut c, "s0", 0x8000_0000u32.into());
    write(&mut c, "p0", 0u32.into());
    write(&mut c, "z1", pack(32, &[0x7f80_0001; 8]));
    write(&mut c, "fpsr", 0u32.into());
    execute(&mut c, 0x65982020);
    assert_eq!(read(&mut c, "s0"), 0x8000_0000u32.into());
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
}

#[test]
fn predicate_logic_and_breaks_follow_governing_bits_and_symbolic_last_active() {
    let mut c = context(128);
    write(&mut c, "p1", 0x55u32.into());
    write(&mut c, "p2", 0x3cu32.into());
    write(&mut c, "p3", 0x5au32.into());
    for (word, expected) in [
        (0x25034440, 0x10),
        (0x25834440, 0x54),
        (0x25034450, 0x04),
        (0x25834450, 0x15),
        (0x25034640, 0x44),
        (0x25834650, 0x45),
        (0x25834640, 0x01),
        (0x25014640, 0x41),
        (0x25034650, 0x1e),
    ] {
        execute(&mut c, word);
        assert_eq!(read(&mut c, "p0"), BigUint::from(expected as u32));
    }
    write(&mut c, "p1", 0xffffu32.into());
    write(&mut c, "p2", 0x10u32.into());
    execute(&mut c, 0x25104440);
    assert_eq!(read(&mut c, "p0"), 0x1fu32.into());
    execute(&mut c, 0x25904440);
    assert_eq!(read(&mut c, "p0"), 0x0fu32.into());
    execute(&mut c, 0x25504440);
    assert_eq!(read(&mut c, "n"), 1u32.into());
    assert_eq!(read(&mut c, "z"), 0u32.into());
    assert_eq!(read(&mut c, "c"), 1u32.into());
    let r = c.register("p2").unwrap();
    let variable = c.symbolize_register(&r, "break condition".into()).unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0x25104440);
    let output = c.register("p0").unwrap();
    let root = c.register_ast(&output).unwrap();
    c.set_concrete_variable_value(&variable, 0x80u32.into())
        .unwrap();
    assert_eq!(root.evaluate(), 0xffu32.into());
    assert!(c.is_register_tainted(&output).unwrap());
    c.concretize_register(&r).unwrap();
    write(&mut c, "p2", 0x8000u32.into());
    write(&mut c, "p3", 0x10u32.into());
    execute(&mut c, 0x2503c440);
    assert_eq!(read(&mut c, "p0"), 0x1fu32.into());
    execute(&mut c, 0x2503c450);
    assert_eq!(read(&mut c, "p0"), 0x0fu32.into());
    write(&mut c, "p2", 0u32.into());
    execute(&mut c, 0x2503c440);
    assert_eq!(read(&mut c, "p0"), 0u32.into());
}

#[test]
fn predicate_iteration_unpacking_and_descending_while_place_bits_in_architectural_order() {
    let mut c = context(128);
    write(&mut c, "p0", 0x80u32.into());
    write(&mut c, "p1", 0x14u32.into());
    execute(&mut c, 0x2558c020);
    assert_eq!(read(&mut c, "p0"), 0x84u32.into());
    write(&mut c, "p0", 0u32.into());
    write(&mut c, "p1", 0x1111u32.into());
    for expected in [1u32, 0x10, 0x100, 0x1000, 0] {
        execute(&mut c, 0x2599c420);
        assert_eq!(read(&mut c, "p0"), expected.into());
    }
    write(&mut c, "p1", 0x81a5u32.into());
    execute(&mut c, 0x05304020);
    assert_eq!(read(&mut c, "p0"), pack(2, &[1, 0, 1, 0, 0, 1, 0, 1]));
    execute(&mut c, 0x05314020);
    assert_eq!(read(&mut c, "p0"), pack(2, &[1, 0, 0, 0, 0, 0, 0, 1]));
    write(&mut c, "x1", 5u32.into());
    write(&mut c, "x2", 3u32.into());
    execute(&mut c, 0x25a21030);
    assert_eq!(read(&mut c, "p0"), 0x1100u32.into());
    assert_eq!(read(&mut c, "n"), 0u32.into());
    assert_eq!(read(&mut c, "c"), 0u32.into());
}

#[test]
fn scalable_aes_rounds_match_fips_states_and_keep_blocks_independent() {
    let bytes = |s: &str| {
        BigUint::from_bytes_le(
            &(0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>(),
        )
    };
    let input = bytes("00102030405060708090a0b0c0d0e0f0");
    let substituted = bytes("6353e08c0960e104cd70b751bacad0e7");
    let mixed = bytes("5f72641557f5bc92f7be3b291db9f91a");
    let repeated = pack(8, &[0x63; 16]);
    let mut c = context(256);
    write(&mut c, "z0", input.clone());
    write(&mut c, "z1", 0u32.into());
    let key = c.register("z1").unwrap();
    let variable = c.symbolize_register(&key, "block keys".into()).unwrap();
    c.set_register_taint(&key, true).unwrap();
    execute(&mut c, 0x4522e020);
    assert_eq!(read(&mut c, "z0"), substituted.clone() | (&repeated << 128));
    let out = c.register("z0").unwrap();
    let root = c.register_ast(&out).unwrap();
    c.set_concrete_variable_value(&variable, pack(8, &[1; 16]) << 128)
        .unwrap();
    assert_eq!(
        root.evaluate(),
        substituted.clone() | (pack(8, &[0x7c; 16]) << 128)
    );
    assert!(c.is_register_tainted(&out).unwrap());
    c.concretize_register(&key).unwrap();
    c.concretize_register(&out).unwrap();
    write(&mut c, "z0", substituted.clone() | (&repeated << 128));
    execute(&mut c, 0x4520e000);
    assert_eq!(read(&mut c, "z0"), mixed | (&repeated << 128));
    execute(&mut c, 0x4520e400);
    assert_eq!(read(&mut c, "z0"), substituted | (&repeated << 128));
    write(&mut c, "z1", 0u32.into());
    execute(&mut c, 0x4522e420);
    assert_eq!(read(&mut c, "z0"), input);
}

#[test]
fn scalable_sm4_key_schedule_and_encryption_match_the_standard_in_each_block() {
    let repeat = |words: &[u64]| {
        pack(
            32,
            &words.iter().cycle().take(12).copied().collect::<Vec<_>>(),
        )
    };
    let plain = [0x01234567u64, 0x89abcdef, 0xfedcba98, 0x76543210];
    let fk = [0xa3b1bac6u64, 0x56aa3350, 0x677d9197, 0xb27022dc];
    let mut key = repeat(&plain.iter().zip(fk).map(|(a, b)| a ^ b).collect::<Vec<_>>());
    let mut keys = Vec::new();
    let mut c = context(384);
    for group in 0..8 {
        let ck = (group * 4..group * 4 + 4)
            .map(|i| (0..4).fold(0u64, |v, j| (v << 8) | ((i * 4 + j) * 7 % 256)))
            .collect::<Vec<_>>();
        write(&mut c, "z1", key);
        write(&mut c, "z2", repeat(&ck));
        execute(&mut c, 0x4522f020);
        key = read(&mut c, "z0");
        keys.push(key.clone());
    }
    assert_eq!(
        &unpack(32, 12, keys[0].clone())[..4],
        &[0xf12186f9, 0x41662b61, 0x5a6ab19a, 0x7ba92077]
    );
    write(&mut c, "z0", repeat(&plain));
    for key in keys {
        write(&mut c, "z1", key);
        execute(&mut c, 0x4523e020);
    }
    assert_eq!(
        read(&mut c, "z0"),
        repeat(&[0x536e4246, 0x86b3e94f, 0xd206965e, 0x681edf34])
    );
}

#[test]
fn scalable_polynomial_products_and_sha3_rotations_select_their_encoded_elements() {
    let mut c = context(256);
    write(&mut c, "z1", pack(64, &[1 << 63, 3, 5, 7]));
    write(&mut c, "z2", pack(64, &[2, 3, 7, 9]));
    execute(&mut c, 0x45026820);
    assert_eq!(
        read(&mut c, "z0"),
        (BigUint::from(1u32) << 64) | (BigUint::from(27u32) << 128)
    );
    execute(&mut c, 0x45026c20);
    assert_eq!(
        read(&mut c, "z0"),
        BigUint::from(5u32) | (BigUint::from(63u32) << 128)
    );
    execute(&mut c, 0x4522f420);
    assert_eq!(
        read(&mut c, "z0"),
        pack(64, &[(1 << 63) ^ 4, 3 ^ 6, 5 ^ 14, 7 ^ 18])
    );
    write(&mut c, "z0", pack(64, &[1, 2, 3, 4]));
    execute(&mut c, 0x04ef3420);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            64,
            &[
                (1u64 ^ (1 << 63)).rotate_right(17),
                (2u64 ^ 3).rotate_right(17),
                (3u64 ^ 5).rotate_right(17),
                (4u64 ^ 7).rotate_right(17)
            ]
        )
    );
}
