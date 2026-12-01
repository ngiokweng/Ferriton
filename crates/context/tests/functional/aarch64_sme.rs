//! SME mode transitions, shared ZA slice views and predicated outer products.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c
}
fn write(c: &mut ArmContext, name: &str, v: impl Into<BigUint>) {
    c.write_register(&c.register(name).unwrap(), &v.into(), false)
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
            .unwrap_or_else(|e| panic!("{word:08x} {} {e}", i.borrow().disassembly())),
        ExecutionFault::NoFault
    );
}
fn pack(values: &[u32]) -> BigUint {
    BigUint::from_bytes_le(
        &values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>(),
    )
}

#[test]
fn streaming_mode_changes_clear_symbolic_vector_state_and_taint_at_both_widths() {
    let mut c = context();
    c.set_sme_vector_length(512).unwrap();
    write(&mut c, "q1", 0x12345678u32);
    let r = c.register("q1").unwrap();
    let variable = c.symbolize_register(&r, "input".into()).unwrap();
    let original = c.register_ast(&r).unwrap();
    c.set_register_taint(&r, true).unwrap();
    write(&mut c, "p1", 0xffffu32);
    write(&mut c, "ffr", 0xffffu32);
    execute(&mut c, 0xd503477f);
    assert_eq!(read(&mut c, "svcr"), 3u32.into());
    let z = c.register("z1").unwrap();
    assert_eq!(z.get_bit_size(), 512);
    let root = c.register_ast(&z).unwrap();
    assert!(!root.is_symbolized());
    c.set_concrete_variable_value(&variable, 0xabcdefu32.into())
        .unwrap();
    assert_eq!(original.evaluate(), 0xabcdefu32.into());
    assert_eq!(root.evaluate(), BigUint::default());
    assert!(!c.is_register_tainted(&z).unwrap());
    assert_eq!(read(&mut c, "p1"), BigUint::default());
    assert_eq!(read(&mut c, "ffr"), BigUint::default());
    assert_eq!(read(&mut c, "fpsr"), 0x0800009fu32.into());
    write(&mut c, "z1", 0xdeadbeefu32);
    c.symbolize_register(&z, "streaming input".into()).unwrap();
    execute(&mut c, 0xd503467f);
    assert_eq!(c.register("z1").unwrap().get_bit_size(), 128);
    let z = c.register("z1").unwrap();
    assert!(!c.register_ast(&z).unwrap().is_symbolized());
    assert_eq!(read(&mut c, "z1"), BigUint::default());
}

#[test]
fn za_only_transitions_reset_tiles_and_repeated_enables_preserve_live_state() {
    let mut c = context();
    c.set_sme_vector_length(384).unwrap();
    write(&mut c, "z3", 0x1234u32);
    write(&mut c, "p3", 0xffffu32);
    write(&mut c, "fpsr", 0x42u32);
    write(&mut c, "za_row47", 0xdeadbeefu32);
    let register = c.register("za_row47").unwrap();
    c.symbolize_register(&register, "discarded tile".into())
        .unwrap();
    c.set_register_taint(&register, true).unwrap();
    execute(&mut c, 0xd503457f);
    assert_eq!(read(&mut c, "svcr"), 2u32.into());
    assert_eq!(read(&mut c, "za_row47"), BigUint::default());
    assert!(!c.is_register_tainted(&register).unwrap());
    assert_eq!(read(&mut c, "z3"), 0x1234u32.into());
    assert_eq!(read(&mut c, "p3"), 0xffffu32.into());
    assert_eq!(read(&mut c, "fpsr"), 0x42u32.into());
    write(&mut c, "za_row47", 0xabcdefu32);
    let old = c.symbolize_register(&register, "live tile".into()).unwrap();
    let old_root = c.register_ast(&register).unwrap();
    execute(&mut c, 0xd503457f);
    c.set_concrete_variable_value(&old, 0x7654321u32.into())
        .unwrap();
    assert_eq!(
        c.register_ast(&register).unwrap().evaluate(),
        0x7654321u32.into()
    );
    execute(&mut c, 0xd503447f);
    let arbitrary = c.register_ast(&register).unwrap();
    assert!(arbitrary.is_symbolized());
    c.set_concrete_variable_value(&old, 7u32.into()).unwrap();
    assert_eq!(old_root.evaluate(), 7u32.into());
    assert_eq!(arbitrary.evaluate(), BigUint::default());
    let variables = c.symbolic_variables().unwrap();
    let new = variables
        .values()
        .find(|v| {
            v.borrow().get_alias() == "Disabled ZA state"
                && v.borrow().get_id() != old.borrow().get_id()
        })
        .unwrap();
    assert_eq!(new.borrow().get_size(), 384);
    execute(&mut c, 0xd503457f);
    assert!(!c.register_ast(&register).unwrap().is_symbolized());
    assert_eq!(read(&mut c, "za_row47"), BigUint::default());
}

#[test]
fn sm_only_transitions_reset_all_vectors_predicates_and_ffr_but_retain_enabled_za() {
    for (vl, svl) in [(128, 128), (384, 256)] {
        let mut c = context();
        c.set_sve_vector_length(vl).unwrap();
        c.set_sme_vector_length(svl).unwrap();
        execute(&mut c, 0xd503457f);
        write(&mut c, "za_row0", 0xbeefu32);
        for word in [0xd503437f, 0xd503427f] {
            for index in 0..32 {
                let name = format!("z{index}");
                write(&mut c, &name, 123u32);
                c.set_register_taint(&c.register(&name).unwrap(), true)
                    .unwrap();
            }
            for index in 0..16 {
                let name = format!("p{index}");
                write(&mut c, &name, 1u32);
                c.set_register_taint(&c.register(&name).unwrap(), true)
                    .unwrap();
            }
            write(&mut c, "ffr", 1u32);
            c.set_register_taint(&c.register("ffr").unwrap(), true)
                .unwrap();
            execute(&mut c, word);
            for name in (0..32)
                .map(|i| format!("z{i}"))
                .chain((0..16).map(|i| format!("p{i}")))
                .chain(["ffr".into()])
            {
                assert_eq!(read(&mut c, &name), BigUint::default(), "{name}");
                assert!(
                    !c.is_register_tainted(&c.register(&name).unwrap()).unwrap(),
                    "{name}"
                );
            }
            assert_eq!(read(&mut c, "za_row0"), 0xbeefu32.into());
            assert_eq!(read(&mut c, "fpsr"), 0x0800009fu32.into());
            write(&mut c, "z2", 123u32);
            write(&mut c, "fpsr", 17u32);
            execute(&mut c, word);
            assert_eq!(read(&mut c, "z2"), 123u32.into());
            assert_eq!(read(&mut c, "fpsr"), 17u32.into());
        }
    }
}

#[test]
fn msr_svcr_uses_explicit_symbolic_mode_paths_and_same_mode_writes_keep_vectors() {
    let mut c = context();
    c.set_sme_vector_length(256).unwrap();
    write(&mut c, "x0", 3u32);
    write(&mut c, "q1", 123u32);
    let source = c
        .symbolize_register(&c.register("x0").unwrap(), "mode selector".into())
        .unwrap();
    execute(&mut c, 0xd51b4240);
    assert_eq!(read(&mut c, "svcr"), 3u32.into());
    assert_eq!(read(&mut c, "z1"), BigUint::default());
    assert_eq!(c.path_constraint_count().unwrap(), 2);
    let path = c.path_predicate().unwrap();
    for (value, allowed) in [
        (0u32, false),
        (1, false),
        (2, false),
        (3, true),
        (0xffff, true),
    ] {
        c.set_concrete_variable_value(&source, value.into())
            .unwrap();
        assert_eq!(path.evaluate() != BigUint::default(), allowed);
    }
    c.set_concrete_variable_value(&source, 3u32.into()).unwrap();
    write(&mut c, "z1", 0xabcdu32);
    write(&mut c, "fpsr", 0x12u32);
    execute(&mut c, 0xd51b4240);
    assert_eq!(read(&mut c, "z1"), 0xabcdu32.into());
    assert_eq!(read(&mut c, "fpsr"), 0x12u32.into());
}

#[test]
fn horizontal_and_vertical_slices_share_rows_and_zero_respects_tile_mask() {
    let mut c = context();
    execute(&mut c, 0xd503477f);
    write(&mut c, "p0", 0x1111u32);
    write(&mut c, "z1", pack(&[11, 22, 33, 44]));
    execute(&mut c, 0xc0800021);
    assert_eq!(read(&mut c, "za_row4"), pack(&[11, 22, 33, 44]));
    execute(&mut c, 0xc0820020);
    assert_eq!(read(&mut c, "z0"), pack(&[11, 22, 33, 44]));
    write(&mut c, "z1", pack(&[1, 2, 3, 4]));
    execute(&mut c, 0xc0808021);
    assert_eq!(read(&mut c, "za_row0"), pack(&[0, 1, 0, 0]));
    assert_eq!(read(&mut c, "za_row4"), pack(&[11, 2, 33, 44]));
    write(&mut c, "za_row1", u128::MAX);
    execute(&mut c, 0xc0080011);
    for row in [0, 4, 8, 12] {
        assert_eq!(read(&mut c, &format!("za_row{row}")), 0u32.into());
    }
    assert_eq!(read(&mut c, "za_row1"), u128::MAX.into());
}

#[test]
fn integer_outer_products_use_grouped_elements_and_symbolic_predicates() {
    let mut c = context();
    execute(&mut c, 0xd503477f);
    write(&mut c, "p0", 0xffffu32);
    write(&mut c, "p1", 0xffffu32);
    write(
        &mut c,
        "z1",
        BigUint::from_bytes_le(&(1u8..=16).collect::<Vec<_>>()),
    );
    write(&mut c, "z2", BigUint::from_bytes_le(&[2; 16]));
    let source = c.register("z1").unwrap();
    let variable = c.symbolize_register(&source, "bytes".into()).unwrap();
    c.set_register_taint(&source, true).unwrap();
    execute(&mut c, 0xa0822020);
    assert_eq!(read(&mut c, "za_row0"), pack(&[20, 20, 20, 20]));
    assert_eq!(read(&mut c, "za_row4"), pack(&[52, 52, 52, 52]));
    let row = c.register("za_row0").unwrap();
    let result = c.register_ast(&row).unwrap();
    c.set_concrete_variable_value(&variable, BigUint::from_bytes_le(&[0xff; 16]))
        .unwrap();
    assert_eq!(result.evaluate(), pack(&[(-8i32) as u32; 4]));
    assert!(c.taint_engine().unwrap().is_register_tainted(&row));
}

#[test]
fn floating_outer_products_and_slice_memory_preserve_masked_lanes() {
    let mut c = context();
    execute(&mut c, 0xd503477f);
    write(&mut c, "p0", 0x1111u32);
    write(&mut c, "p1", 0x1111u32);
    write(
        &mut c,
        "z1",
        pack(&[
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            3.0f32.to_bits(),
            4.0f32.to_bits(),
        ]),
    );
    write(&mut c, "z2", pack(&[2.0f32.to_bits(); 4]));
    execute(&mut c, 0x80822020);
    assert_eq!(read(&mut c, "za_row0"), pack(&[2.0f32.to_bits(); 4]));
    assert_eq!(read(&mut c, "za_row4"), pack(&[4.0f32.to_bits(); 4]));
    write(&mut c, "x1", 0x1000u32);
    write(&mut c, "p0", 0x0101u32);
    c.write_memory_area(
        0x1000,
        &[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0],
        false,
    )
    .unwrap();
    execute(&mut c, 0xe09f0020);
    assert_eq!(read(&mut c, "za_row0"), pack(&[1, 0, 3, 0]));
    write(&mut c, "x1", 0x2000u32);
    c.write_memory_area(0x2000, &[0xaa; 16], false).unwrap();
    execute(&mut c, 0xe0bf0020);
    assert_eq!(
        c.read_memory_area(0x2000, 16, false).unwrap(),
        vec![
            1, 0, 0, 0, 0xaa, 0xaa, 0xaa, 0xaa, 3, 0, 0, 0, 0xaa, 0xaa, 0xaa, 0xaa
        ]
    );
}

#[test]
fn whole_za_and_typed_tiles_share_symbolic_rows_and_taint() {
    let mut c = context();
    write(&mut c, "za_row1", 11u32);
    let row = c.register("za_row1").unwrap();
    let variable = c.symbolize_register(&row, "matrix row".into()).unwrap();
    c.set_register_taint(&row, true).unwrap();
    let za = c.register("za").unwrap();
    let tile = c.register("za1s").unwrap();
    let whole = c.register_ast(&za).unwrap();
    let typed = c.register_ast(&tile).unwrap();
    assert_eq!(whole.evaluate(), BigUint::from(11u32) << 128);
    assert_eq!(typed.evaluate(), 11u32.into());
    assert!(c.is_register_symbolized(&za).unwrap());
    assert!(c.symbolic_register(&tile).unwrap().unwrap().is_symbolized());
    assert!(c.taint_engine().unwrap().is_register_tainted(&za));
    assert!(c.taint_engine().unwrap().is_register_tainted(&tile));
    c.set_concrete_variable_value(&variable, 33u32.into())
        .unwrap();
    assert_eq!(whole.evaluate(), BigUint::from(33u32) << 128);
    assert_eq!(typed.evaluate(), 33u32.into());

    let variable = c.symbolize_register(&tile, "matrix tile".into()).unwrap();
    let row5 = c.register("za_row5").unwrap();
    let root = c.register_ast(&row5).unwrap();
    c.set_concrete_variable_value(&variable, BigUint::from(0x55u32) << 128)
        .unwrap();
    assert_eq!(root.evaluate(), 0x55u32.into());
    c.set_register_taint(&tile, false).unwrap();
    assert!(!c.is_register_tainted(&row).unwrap());
    c.set_register_taint(&tile, true).unwrap();
    assert!(c.is_register_tainted(&row5).unwrap());
    c.concretize_register(&tile).unwrap();
    assert!(!c.is_register_symbolized(&row5).unwrap());
    assert!(!c.is_register_symbolized(&za).unwrap());
}

#[test]
fn shrinking_svl_discards_removed_symbolic_rows_and_resizes_surviving_rows() {
    let mut c = context();
    c.set_sme_vector_length(512).unwrap();
    for name in ["za_row0", "za_row40"] {
        write(
            &mut c,
            name,
            (BigUint::from(1u32) << 400) | BigUint::from(7u32),
        );
        let r = c.register(name).unwrap();
        c.symbolize_register(&r, name.into()).unwrap();
        c.set_register_taint(&r, true).unwrap();
    }
    c.set_sme_vector_length(128).unwrap();
    assert!(c.register("za_row40").is_err());
    let low = c.register("za_row0").unwrap();
    assert_eq!(c.register_ast(&low).unwrap().evaluate(), 7u32.into());
    assert!(c.is_register_symbolized(&low).unwrap());
    assert!(c.is_register_tainted(&low).unwrap());
    c.set_sme_vector_length(512).unwrap();
    let high = c.register("za_row40").unwrap();
    assert!(!c.is_register_symbolized(&high).unwrap());
    assert!(!c.is_register_tainted(&high).unwrap());
    assert_eq!(read(&mut c, "za_row40"), 0u32.into());
}

#[test]
fn horizontal_and_vertical_vector_additions_share_symbolic_tile_rows() {
    let mut c = context();
    execute(&mut c, 0xd503477f);
    write(&mut c, "p0", 0x0101u32);
    write(&mut c, "p1", 0x1010u32);
    write(&mut c, "z2", pack(&[1, 2, 3, 4]));
    let source = c.register("z2").unwrap();
    let variable = c.symbolize_register(&source, "add vector".into()).unwrap();
    c.set_register_taint(&source, true).unwrap();
    execute(&mut c, 0xc0902041);
    assert_eq!(read(&mut c, "za_row1"), pack(&[0, 2, 0, 4]));
    assert_eq!(read(&mut c, "za_row5"), 0u32.into());
    assert_eq!(read(&mut c, "za_row9"), pack(&[0, 2, 0, 4]));
    execute(&mut c, 0xc0912041);
    assert_eq!(read(&mut c, "za_row1"), pack(&[0, 3, 0, 5]));
    assert_eq!(read(&mut c, "za_row9"), pack(&[0, 5, 0, 7]));
    let row = c.register("za_row9").unwrap();
    let root = c.register_ast(&row).unwrap();
    c.set_concrete_variable_value(&variable, pack(&[10, 20, 30, 40]))
        .unwrap();
    assert_eq!(root.evaluate(), pack(&[0, 50, 0, 70]));
    assert!(c.is_register_tainted(&row).unwrap());
}

#[test]
fn slice_index_wraps_by_element_count_at_non_power_of_two_streaming_lengths() {
    let mut c = context();
    c.set_sme_vector_length(384).unwrap();
    execute(&mut c, 0xd503477f);
    write(&mut c, "w12", 12u32);
    write(&mut c, "p0", 0x1111_1111_1111u64);
    write(&mut c, "z1", pack(&[7; 12]));
    execute(&mut c, 0xc0800020);
    assert_eq!(read(&mut c, "za_row0"), pack(&[7; 12]));
    assert_eq!(read(&mut c, "za_row16"), 0u32.into());
}

#[test]
fn public_svcr_writes_rebind_symbolic_aliases_and_concrete_only_taint() {
    let mut c = context();
    c.set_sme_vector_length(512).unwrap();
    write(&mut c, "q1", 7u32);
    let q = c.register("q1").unwrap();
    let variable = c
        .symbolize_register(&q, "public streaming control".into())
        .unwrap();
    c.set_register_taint(&q, true).unwrap();
    let other = c.register("q2").unwrap();
    c.set_register_taint(&other, true).unwrap();
    write(&mut c, "svcr", 3u32);
    let z = c.register("z1").unwrap();
    assert_eq!(z.get_bit_size(), 512);
    let root = c.register_ast(&z).unwrap();
    c.set_concrete_variable_value(&variable, 11u32.into())
        .unwrap();
    assert_eq!(root.evaluate(), 11u32.into());
    assert!(c.is_register_tainted(&z).unwrap());
    assert!(c.is_register_tainted(&c.register("z2").unwrap()).unwrap());
    c.set_sve_vector_length(384).unwrap();
    write(&mut c, "svcr", 0u32);
    let z = c.register("z1").unwrap();
    assert_eq!(z.get_bit_size(), 384);
    assert!(c.register_ast(&z).unwrap().is_symbolized());
    assert!(c.is_register_tainted(&c.register("z2").unwrap()).unwrap());
    c.set_sve_vector_length(128).unwrap();
    assert!(c.is_register_tainted(&c.register("q2").unwrap()).unwrap());
}
