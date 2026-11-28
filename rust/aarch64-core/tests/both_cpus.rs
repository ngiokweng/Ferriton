use ferriton_aarch64_core::{Aarch64Cpu, Register as Aarch64Register};
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::{Arm32Cpu, Register as Arm32Register};
use num_bigint::BigUint;
use serde_json::{json, Value};

#[test]
fn both_plain_targets_replay_the_retained_cpu_corpora() {
    type Scenario = fn(String) -> Result<String, String>;
    let corpora: [(&str, usize, Scenario); 2] = [
        (
            include_str!("../../aarch64-unit/cases.jsonl"),
            201,
            ferriton_aarch64_core::scenario,
        ),
        (
            include_str!("../../arm32-unit/cases.jsonl"),
            802,
            ferriton_arm32_core::scenario,
        ),
    ];
    for (corpus, count, scenario) in corpora {
        assert_eq!(corpus.lines().count(), count);
        for (index, line) in corpus.lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            let actual: Value = serde_json::from_str(
                &scenario(case["args"][0].as_str().unwrap().to_owned()).unwrap(),
            )
            .unwrap();
            let expected: Value = serde_json::from_str(case["ok"].as_str().unwrap()).unwrap();
            assert_eq!(actual, expected, "corpus of {count}, case {index}");
        }
    }
}

#[test]
fn signed_mov_text_and_immediate_values_are_host_independent() {
    let cpu = Aarch64Cpu::new();
    for (word, register, text, value) in [
        (
            0x52b0_0000u32,
            "w0",
            "#-0xffffffff80000000",
            0xffff_ffff_8000_0000u64,
        ),
        (
            0x52b0_000b,
            "w11",
            "#-0xffffffff80000000",
            0xffff_ffff_8000_0000,
        ),
        (
            0x52b0_001e,
            "w30",
            "#-0xffffffff80000000",
            0xffff_ffff_8000_0000,
        ),
        (
            0xb261_83e0,
            "x0",
            "#-0xffffffff80000000",
            0xffff_ffff_8000_0000,
        ),
        (0x52b0_0020, "w0", "#-0x7fff0000", 0xffff_ffff_8001_0000),
        (0x52af_ffe0, "w0", "#0x7fff0000", 0x7fff_0000),
    ] {
        let code = word.to_le_bytes();
        let decoded = cpu.disassemble(&code, Some(0x1000)).unwrap();
        let expected = format!("mov {register}, {text}");
        assert_eq!(decoded["disassembly"], expected);
        assert_eq!(
            decoded["operands"][1]["imm"]["value"],
            format!("0x{value:x}")
        );
        let mut header = None;
        cpu.disassemble_updates(&code, 0x1000, |update| {
            if let ferriton_architecture_values_core::InstructionUpdate::Header(value) = update {
                header = Some(value.disassembly);
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(header.as_deref(), Some(expected.as_str()));
    }
}

#[test]
fn public_register_types_preserve_architecture_specific_storage_and_errors() {
    let mut a64 = Aarch64Cpu::new();
    let mut arm = Arm32Cpu::new();
    let x0: Aarch64Register = a64.register("x0").unwrap();
    let w0 = a64.register("w0").unwrap();
    let r0: Arm32Register = arm.register("r0").unwrap();
    assert_eq!((x0.bit_size(), r0.bit_size()), (64, 32));
    assert_eq!(a64.all_registers().len(), 997);
    assert_eq!(arm.all_registers().len(), 21);
    a64.set_concrete_register_value(x0, &BigUint::from(0xfeed_face_dead_beefu64))
        .unwrap();
    a64.set_concrete_register_value(w0, &BigUint::from(0x1234u32))
        .unwrap();
    arm.set_concrete_register_value(r0, &BigUint::from(7u32))
        .unwrap();
    assert_eq!(
        a64.get_concrete_register_value(x0),
        BigUint::from(0xfeed_face_0000_1234u64)
    );
    let flag = arm.register("n").unwrap();
    let apsr = arm.register("apsr").unwrap();
    assert!(!flag.overlaps(apsr));
    arm.set_concrete_register_value(flag, &BigUint::from(1u32))
        .unwrap();
    assert_eq!(
        arm.get_concrete_register_value(apsr),
        BigUint::from(1u32 << 31)
    );
    assert_eq!(
        arm.set_concrete_register_value(r0, &(BigUint::from(1u32) << 32)),
        Err("Register:Arm32Cpu::setConcreteRegisterValue(): You cannot set this concrete value (too big) to this register.".into())
    );
    assert_eq!(arm.get_concrete_register_value(r0), BigUint::from(7u32));
    assert_eq!(
        a64.register("r0").unwrap_err(),
        "Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture."
    );
    assert_eq!(
        arm.register("x0").unwrap_err(),
        "Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture."
    );
}

#[test]
fn both_cpus_keep_independent_wrapping_memory_and_exclusive_tags() {
    let mut a64 = Aarch64Cpu::new();
    let mut arm = Arm32Cpu::new();
    a64.set_concrete_memory_area_value(u64::MAX, &[0xaa, 0xbb]);
    arm.set_concrete_memory_area_value(u64::MAX, &[0x11, 0x22]);
    assert_eq!(
        a64.get_concrete_memory_value(u64::MAX, 2).unwrap(),
        BigUint::from(0xbbaau32)
    );
    assert_eq!(
        arm.get_concrete_memory_value(u64::MAX, 2).unwrap(),
        BigUint::from(0x2211u32)
    );
    let before = arm.get_concrete_memory_area_value(u64::MAX, 2);
    assert!(arm
        .set_concrete_memory_value(u64::MAX, 2, &BigUint::from(0x10000u32))
        .is_err());
    assert_eq!(arm.get_concrete_memory_area_value(u64::MAX, 2), before);
    for size in [0, 3, 65] {
        assert!(a64.get_concrete_memory_value(0, size).is_err());
        assert!(arm.get_concrete_memory_value(0, size).is_err());
    }
    a64.set_memory_exclusive_tag(u64::MAX, 2, true);
    arm.set_memory_exclusive_tag(0, 1, true);
    arm.set_thumb(true);
    a64.clear();
    arm.clear();
    assert!(!a64.is_concrete_memory_value_defined(u64::MAX, 2));
    assert!(!arm.is_concrete_memory_value_defined(u64::MAX, 2));
    assert!(a64.is_memory_exclusive(0, 1));
    assert!(arm.is_memory_exclusive(0, 1));
    assert!(arm.is_thumb());
    assert!(!a64.is_thumb());
    arm.set_memory_exclusive_tag(0, 1, false);
    assert!(!arm.is_memory_exclusive(0, 1));
    assert!(a64.is_memory_exclusive(0, 1));
}

#[test]
fn callback_free_bulk_memory_keeps_sparse_membership_overwrites_and_wrapping() {
    let mut cpu = Aarch64Cpu::new();
    let image: Vec<u8> = (0..79_935).map(|i| (i % 251) as u8).collect();
    cpu.write_concrete_memory_area(0x4000, &image);
    assert_eq!(cpu.read_concrete_memory_area(0x4000, image.len()), image);
    assert_eq!(cpu.concrete_memory().len(), image.len());
    assert_eq!(cpu.read_concrete_memory_area(0x3ffe, 5), [0, 0, 0, 1, 2]);
    assert!(!cpu.is_concrete_memory_defined(0x3ffe, 5));
    cpu.write_concrete_memory_area(0x4001, &[0, 0xfe]);
    assert_eq!(cpu.read_concrete_memory_area(0x4000, 4), [0, 0, 0xfe, 3]);
    assert_eq!(cpu.concrete_memory().len(), image.len());
    assert!(cpu.is_concrete_memory_defined(0x4001, 1));
    assert!(cpu.read_concrete_memory_area(u64::MAX, 0).is_empty());

    let mut wrapped = Aarch64Cpu::new();
    wrapped.write_concrete_memory_area(u64::MAX - 1, &[1, 2, 0, 4]);
    assert_eq!(
        wrapped.read_concrete_memory_area(u64::MAX - 2, 6),
        [0, 1, 2, 0, 4, 0]
    );
    assert_eq!(
        wrapped
            .concrete_memory()
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [0, 1, u64::MAX - 1, u64::MAX]
    );
    assert!(wrapped.is_concrete_memory_defined(u64::MAX - 1, 4));
    wrapped.write_concrete_memory_area(u64::MAX, &[9, 8]);
    assert_eq!(
        wrapped.read_concrete_memory_area(u64::MAX - 1, 4),
        [1, 9, 8, 4]
    );
}

#[test]
fn interleaved_decoders_keep_thumb_it_and_architecture_state_separate() {
    let a64 = Aarch64Cpu::new();
    let mut arm = Arm32Cpu::new();
    arm.set_thumb(true);
    arm.disassemble(&[0x0c, 0xbf], Some(0x1000)).unwrap();
    assert!(arm.disassemble(&[0x08, 0xbf], Some(0x1002)).is_err());
    assert_eq!(
        a64.disassemble(&[0x1f, 0x20, 0x03, 0xd5], Some(0x2000))
            .unwrap()["disassembly"],
        "nop"
    );
    arm.clear();
    let first = arm.disassemble(&[0x00, 0x20], Some(0x1004)).unwrap();
    let vector = a64
        .disassemble(&[0x20, 0x40, 0x40, 0x4c], Some(0x2004))
        .unwrap();
    assert_eq!(vector["operands"][0]["reg"]["name"], "v0.16B");
    let second = arm.disassemble(&[0x01, 0x20], Some(0x1006)).unwrap();
    assert_eq!(
        (first["condition"].clone(), second["condition"].clone()),
        (json!(2), json!(12))
    );
    assert_eq!(first["update_flags"], false);
    assert_eq!(second["update_flags"], false);
    assert_eq!(
        arm.disassemble(&[0x00, 0x20], Some(0x1008)).unwrap()["update_flags"],
        true
    );
    arm.set_thumb(false);
    assert_eq!(
        arm.disassemble(&[0x01, 0x00, 0x80, 0xe2], Some(0x100c))
            .unwrap()["disassembly"],
        "add r0, r0, #1"
    );
}

#[test]
fn plain_arm32_target_replays_native_fields_missing_from_python() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../arm32-unit/native-cases.json")).unwrap();
    assert_eq!(cases.len(), 8);
    for case in cases {
        let mut cpu = Arm32Cpu::new();
        cpu.set_thumb(case["thumb"].as_bool().unwrap());
        let address = u64::from_str_radix(
            case["address"].as_str().unwrap().trim_start_matches("0x"),
            16,
        )
        .unwrap();
        let instruction = cpu
            .disassemble_with_properties(
                &hex::decode(case["code"].as_str().unwrap()).unwrap(),
                Some(address),
            )
            .unwrap();
        let operands: Vec<Value> = instruction["operands"].as_array().unwrap().iter().map(|operand| {
            if let Some(memory) = operand.get("mem") {
                json!({"mem": {"pc_relative": memory["pc_relative"], "index_subtracted": memory["index"]["subtracted"]}})
            } else if let Some(register) = operand.get("reg") {
                json!({"reg": {"subtracted": register["subtracted"]}})
            } else {
                json!({"imm": {"subtracted": operand["imm"]["subtracted"]}})
            }
        }).collect();
        assert_eq!(json!({"operands": operands}), case["expected"], "{case}");
    }
}
