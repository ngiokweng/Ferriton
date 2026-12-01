use ferriton_aarch64_core::{Aarch64Cpu, P_REGISTER_BASE, Z_REGISTER_BASE};
use ferriton_architecture_values_core::{RegisterId, RegisterSource, RegisterState};
use num_bigint::BigUint;

fn put(cpu: &mut Aarch64Cpu, name: &str, value: &BigUint) {
    let register = cpu.register(name).unwrap();
    cpu.set_concrete_register_value(register, value).unwrap();
}

fn get(cpu: &mut Aarch64Cpu, name: &str) -> BigUint {
    let register = cpu.register(name).unwrap();
    cpu.get_concrete_register_value(register)
}

#[test]
fn vector_lengths_control_metadata_and_reject_invalid_lengths() {
    let mut cpu = Aarch64Cpu::new();
    assert_eq!(cpu.sve_vector_length(), 128);
    assert_eq!(
        cpu.register("z0").unwrap().parent_id(),
        cpu.register("q0").unwrap().id()
    );
    for bits in [128, 256, 512, 2048] {
        cpu.set_sve_vector_length(bits).unwrap();
        assert_eq!(cpu.register("z31").unwrap().bit_size(), bits);
        assert_eq!(cpu.register("p15").unwrap().bit_size(), bits / 8);
        assert_eq!(cpu.register("ffr").unwrap().bit_size(), bits / 8);
        assert_eq!(
            cpu.get_register(RegisterId(Z_REGISTER_BASE))
                .unwrap()
                .get_bit_size(),
            bits
        );
        assert_eq!(
            cpu.get_register(RegisterId(P_REGISTER_BASE))
                .unwrap()
                .get_bit_size(),
            bits / 8
        );
        assert_eq!(
            cpu.register("q0").unwrap().parent_id(),
            if bits == 128 { 360 } else { Z_REGISTER_BASE }
        );
    }
    for bits in [0, 64, 129, 192, 2049, 4096] {
        assert!(cpu.set_sve_vector_length(bits).is_err());
        assert!(cpu.set_sme_vector_length(bits).is_err());
    }
    assert_eq!(cpu.sve_vector_length(), 2048);
}

#[test]
fn scalable_values_alias_simd_and_preserve_low_bits_when_resized() {
    let mut cpu = Aarch64Cpu::new();
    cpu.set_sve_vector_length(512).unwrap();
    let value = (BigUint::from(0xabu32) << 400)
        | (BigUint::from(0x1234u32) << 120)
        | BigUint::from(0x5678u32);
    put(&mut cpu, "z0", &value);
    assert_eq!(get(&mut cpu, "d0"), BigUint::from(0x5678u32));
    put(&mut cpu, "b0", &BigUint::from(0xfeu32));
    assert_eq!(
        get(&mut cpu, "z0"),
        (&value >> 8 << 8) | BigUint::from(0xfeu32)
    );
    put(&mut cpu, "q0", &BigUint::from(7u32));
    assert_eq!(
        get(&mut cpu, "z0"),
        (&value >> 128 << 128) | BigUint::from(7u32)
    );
    cpu.set_sve_vector_length(128).unwrap();
    cpu.set_sve_vector_length(2048).unwrap();
    assert_eq!(get(&mut cpu, "z0"), BigUint::from(7u32));
    cpu.write_concrete_register_value(
        RegisterId(P_REGISTER_BASE),
        &((BigUint::from(1u32) << 255) | BigUint::from(5u32)),
    )
    .unwrap();
    cpu.set_sve_vector_length(128).unwrap();
    cpu.set_sve_vector_length(2048).unwrap();
    assert_eq!(get(&mut cpu, "p0"), BigUint::from(5u32));
}

#[test]
fn streaming_length_and_za_views_share_snapshot_state() {
    let mut cpu = Aarch64Cpu::new();
    cpu.set_sve_vector_length(256).unwrap();
    cpu.set_sme_vector_length(512).unwrap();
    assert_eq!(cpu.register("za").unwrap().bit_size(), 512 * 64);
    assert_eq!(cpu.register("za_row63").unwrap().bit_size(), 512);
    assert!(cpu.register("za_row64").is_err());
    put(&mut cpu, "za_row1", &BigUint::from(0x55u32));
    assert_eq!(get(&mut cpu, "za1s"), BigUint::from(0x55u32));
    assert_eq!(get(&mut cpu, "za"), BigUint::from(0x55u32) << 512);
    put(&mut cpu, "svcr", &BigUint::from(3u32));
    assert_eq!(cpu.register("z0").unwrap().bit_size(), 512);
    put(&mut cpu, "z31", &(BigUint::from(1u32) << 500));
    let snapshot = cpu.concrete_snapshot();
    let mut assigned = Aarch64Cpu::new();
    assigned.assign_concrete_state(&snapshot);
    assert_eq!(assigned.sme_vector_length(), 512);
    assert_eq!(get(&mut assigned, "z31"), BigUint::from(1u32) << 500);
    assert_eq!(get(&mut assigned, "za_row1"), BigUint::from(0x55u32));
    cpu.clear();
    assert_eq!(cpu.sve_vector_length(), 256);
    assert_eq!(cpu.sme_vector_length(), 512);
    assert_eq!(get(&mut cpu, "svcr"), BigUint::default());
    assert_eq!(get(&mut cpu, "z31"), BigUint::default());
    assert_eq!(get(&mut cpu, "za"), BigUint::default());
}

#[test]
fn decoder_retains_scalable_registers_and_sme_index_metadata() {
    let mut cpu = Aarch64Cpu::new();
    cpu.set_sve_vector_length(2048).unwrap();
    let ptrue = cpu
        .disassemble_with_properties(&0x2518_e3e0u32.to_le_bytes(), Some(0))
        .unwrap();
    assert_eq!(ptrue["operands"][0]["reg"]["name"], "p0");
    assert_eq!(ptrue["operands"][0]["reg"]["bits"], 256);
    let add = cpu
        .disassemble_with_properties(&0x04a2_0020u32.to_le_bytes(), Some(0))
        .unwrap();
    assert_eq!(add["operands"][0]["reg"]["name"], "z0");
    assert_eq!(add["operands"][0]["reg"]["bits"], 2048);
    let start = cpu
        .disassemble_with_properties(&0xd503_437fu32.to_le_bytes(), Some(0))
        .unwrap();
    assert_eq!(start["operands"][0]["imm"]["value"], "0x1");
    let mova = cpu
        .disassemble_with_properties(&0xc080_0001u32.to_le_bytes(), Some(0))
        .unwrap();
    assert_ne!(mova["operands"][0]["reg"]["id"], 0);
    assert_eq!(mova["operands"][0]["reg"]["vector_index"], 1);
    assert_eq!(
        mova["operands"][0]["reg"]["shift_register"],
        cpu.register("w12").unwrap().id()
    );
    assert!(cpu
        .disassemble_with_properties(&0xc008_00ffu32.to_le_bytes(), Some(0))
        .is_ok());
    let load = cpu
        .disassemble_with_properties(&0xa400_a400u32.to_le_bytes(), Some(0))
        .unwrap();
    assert_eq!(load["operands"][2]["mem"]["bits"], 8);
    assert!(cpu
        .disassemble_with_properties(&0xe5c2_a440u32.to_le_bytes(), Some(0))
        .is_ok());
}

#[test]
fn floating_immediate_width_tracks_elements_instead_of_scalable_registers() {
    let mut cpu = Aarch64Cpu::new();
    for vl in [128, 384, 2048] {
        cpu.set_sve_vector_length(vl).unwrap();
        for (word, size, expected) in [
            (0x2579cf00u32, 2, "0x3e00"),
            (0x25b9cf00, 4, "0x3fc00000"),
            (0x25f9cf00, 8, "0x3ff8000000000000"),
            (0x0550d800, 2, "0xb000"),
            (0x0590d800, 4, "0xbe000000"),
            (0x05d0d800, 8, "0xbfc0000000000000"),
        ] {
            let decoded = cpu
                .disassemble_with_properties(&word.to_le_bytes(), Some(0))
                .unwrap();
            let immediate = &decoded["operands"].as_array().unwrap().last().unwrap()["imm"];
            assert_eq!(immediate["size"], size, "{word:08x} at VL{vl}");
            assert_eq!(immediate["value"], expected, "{word:08x} at VL{vl}");
        }
    }
}

#[test]
fn maximum_za_and_all_tile_views_alias_byte_rows() {
    let mut cpu = Aarch64Cpu::new();
    cpu.set_sme_vector_length(2048).unwrap();
    let za = cpu.register("za").unwrap();
    assert_eq!(za.bit_size(), 524288);
    assert_eq!(
        cpu.get_register(RegisterId(za.id()))
            .unwrap()
            .get_max_value()
            .bits(),
        524288
    );
    put(
        &mut cpu,
        "za",
        &((BigUint::from(1u32) << 524287) | BigUint::from(0x34u32)),
    );
    assert_eq!(get(&mut cpu, "za_row255"), BigUint::from(1u32) << 2047);
    assert_eq!(get(&mut cpu, "za0b"), get(&mut cpu, "za"));
    for (suffix, count) in [('h', 2u32), ('s', 4), ('d', 8), ('q', 16)] {
        for tile in 0..count {
            let name = format!("za{tile}{suffix}");
            let value = (BigUint::from(tile + 1) << 2048) | BigUint::from(tile + 1);
            put(&mut cpu, &name, &value);
            assert_eq!(get(&mut cpu, &name), value);
            assert_eq!(
                get(&mut cpu, &format!("za_row{tile}")),
                BigUint::from(tile + 1)
            );
            assert_eq!(
                get(&mut cpu, &format!("za_row{}", tile + count)),
                BigUint::from(tile + 1)
            );
        }
    }
}
