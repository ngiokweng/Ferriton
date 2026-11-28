use ferriton_architecture_values_core::RegisterId;
use ferriton_concrete_cpu_core::{ConcreteCpu, DecodedOperand};
use num_bigint::BigUint;

#[test]
fn register_aliases_and_failed_writes_preserve_cpu_state() {
    let mut cpu = ConcreteCpu::new(64).unwrap();
    let x0 = cpu.register_id("x0").unwrap();
    let w0 = cpu.register_id("w0").unwrap();
    cpu.write_register(x0, &BigUint::from(0xfeed_face_dead_beefu64))
        .unwrap();
    cpu.write_register(w0, &BigUint::from(0x1234u32)).unwrap();
    assert_eq!(
        cpu.read_register(x0).unwrap(),
        BigUint::from(0xfeed_face_0000_1234u64)
    );
    assert!(
        cpu.write_register(w0, &(BigUint::from(1u32) << 32))
            .is_err()
    );
    assert_eq!(
        cpu.read_register(x0).unwrap(),
        BigUint::from(0xfeed_face_0000_1234u64)
    );
    assert_eq!(
        cpu.register(RegisterId(u32::MAX)).unwrap_err(),
        "AArch64Cpu::getRegister(): Invalid register for this architecture."
    );
}

#[test]
fn memory_wraps_and_rejects_invalid_writes_without_mutation() {
    let mut cpu = ConcreteCpu::new(32).unwrap();
    cpu.write_memory(u64::MAX, &[0xaa, 0xbb]);
    assert_eq!(cpu.read_memory(u64::MAX, 2).unwrap(), [0xaa, 0xbb]);
    assert_eq!(
        cpu.read_memory_value(u64::MAX, 2).unwrap(),
        BigUint::from(0xbbaau32)
    );
    let before = cpu.read_memory(u64::MAX, 2).unwrap();
    assert!(
        cpu.write_memory_value(u64::MAX, 2, &(BigUint::from(1u32) << 16))
            .is_err()
    );
    assert_eq!(cpu.read_memory(u64::MAX, 2).unwrap(), before);
    assert!(cpu.read_memory_value(0, 3).is_err());
}

#[test]
fn exclusive_tag_size_errors_do_not_change_tags() {
    let mut cpu = ConcreteCpu::new(64).unwrap();
    assert_eq!(cpu.is_exclusive(0, 1), Ok(false));
    assert!(cpu.set_exclusive(0, 3, true).is_err());
    assert_eq!(cpu.is_exclusive(0, 1), Ok(false));
    assert!(cpu.is_exclusive(0, 0).is_err());
    cpu.set_exclusive(u64::MAX, 2, true).unwrap();
    assert_eq!(cpu.is_exclusive(u64::MAX, 2), Ok(true));
    cpu.clear();
    assert_eq!(cpu.is_exclusive(u64::MAX, 2), Ok(true));
}

#[test]
fn arm32_status_alias_thumb_mode_and_it_state_are_preserved() {
    let mut cpu = ConcreteCpu::new(32).unwrap();
    let n = cpu.register_id("n").unwrap();
    let apsr = cpu.register_id("apsr").unwrap();
    cpu.write_register(n, &BigUint::from(1u32)).unwrap();
    assert_eq!(
        cpu.read_register(apsr).unwrap(),
        BigUint::from(0x8000_0000u32)
    );

    cpu.set_thumb(true);
    assert!(cpu.is_thumb());
    cpu.decode(&[0x0c, 0xbf], 0x1000).unwrap();
    assert!(cpu.decode(&[0x08, 0xbf], 0x1002).is_err());
    cpu.clear();
    assert!(cpu.is_thumb());
    assert!(cpu.decode(&[0x08, 0xbf], 0x1004).is_err());
}

#[test]
fn typed_decode_keeps_vector_lane_and_memory_metadata() {
    let mut cpu = ConcreteCpu::new(64).unwrap();
    let decoded = cpu.decode(&[0xfc, 0x11, 0x32, 0x4f], 0x2000).unwrap();
    assert_eq!(decoded.address, "0x2000");
    assert_eq!(decoded.size, 4);
    assert_eq!(decoded.disassembly, "fmla v28.8h, v15.8h, v2.h[3]");
    let DecodedOperand::Register { reg } = &decoded.operands[2] else {
        panic!("expected lane-indexed vector register");
    };
    assert_eq!(reg.vector_index, 3);

    let load = cpu.decode(&[0x00, 0x00, 0x40, 0xf9], 0x2004).unwrap();
    let DecodedOperand::Memory { mem } = &load.operands[1] else {
        panic!("expected memory operand");
    };
    assert_eq!(mem.pc_relative.as_deref(), Some("0x0"));
}
