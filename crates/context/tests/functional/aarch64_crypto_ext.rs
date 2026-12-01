//! Cryptographic extension validation with published SM3 and SM4 known-answer vectors.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c
}
fn write(c: &mut ArmContext, name: &str, value: BigUint) {
    c.write_register(&c.register(name).unwrap(), &value, false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}
fn pack(words: &[u32]) -> BigUint {
    BigUint::from_bytes_le(
        &words
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect::<Vec<_>>(),
    )
}
fn words(c: &mut ArmContext, name: &str) -> Vec<u32> {
    let mut bytes = read(c, name).to_bytes_le();
    bytes.resize(16, 0);
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect()
}
fn execute(c: &mut ArmContext, word: u32) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i).unwrap(),
        ExecutionFault::NoFault,
        "{word:08x}"
    );
}

#[test]
fn sm4_key_schedule_and_full_encryption_match_the_standard_vector() {
    let mut c = context();
    let plain = [0x01234567u32, 0x89abcdef, 0xfedcba98, 0x76543210];
    let fk = [0xa3b1bac6u32, 0x56aa3350, 0x677d9197, 0xb27022dc];
    let mut key = plain.iter().zip(fk).map(|(a, b)| a ^ b).collect::<Vec<_>>();
    let mut keys = Vec::new();
    for group in 0..8 {
        let ck = (group * 4..group * 4 + 4)
            .map(|i| (0..4).fold(0u32, |v, j| (v << 8) | ((i * 4 + j) * 7 % 256)))
            .collect::<Vec<_>>();
        write(&mut c, "q1", pack(&key));
        write(&mut c, "q2", pack(&ck));
        execute(&mut c, 0xce62c820);
        key = words(&mut c, "q0");
        keys.extend_from_slice(&key);
    }
    assert_eq!(
        &keys[..4],
        &[0xf12186f9, 0x41662b61, 0x5a6ab19a, 0x7ba92077]
    );
    write(&mut c, "q0", pack(&plain));
    for roundkeys in keys.as_chunks::<4>().0 {
        write(&mut c, "q1", pack(roundkeys));
        execute(&mut c, 0xcec08420);
    }
    assert_eq!(
        words(&mut c, "q0"),
        [0x536e4246, 0x86b3e94f, 0xd206965e, 0x681edf34]
    );
}

#[test]
fn sm3_hash_of_abc_uses_ss1_and_all_four_round_variants() {
    let initial = [
        0x7380166fu32,
        0x4914b2b9,
        0x172442d7,
        0xda8a0600,
        0xa96f30bc,
        0x163138aa,
        0xe38dee4d,
        0xb0fb0e4e,
    ];
    let mut schedule = [0u32; 68];
    schedule[0] = 0x61626380;
    schedule[15] = 24;
    let p1 = |x: u32| x ^ x.rotate_left(15) ^ x.rotate_left(23);
    for j in 16..68 {
        schedule[j] = p1(schedule[j - 16] ^ schedule[j - 9] ^ schedule[j - 3].rotate_left(15))
            ^ schedule[j - 13].rotate_left(7)
            ^ schedule[j - 6];
    }
    let mut c = context();
    let mut abcd = [initial[3], initial[2], initial[1], initial[0]];
    let mut efgh = [initial[7], initial[6], initial[5], initial[4]];
    for j in 0..64 {
        write(&mut c, "q1", pack(&abcd));
        write(&mut c, "q2", pack(&efgh));
        let tj = if j < 16 { 0x79cc4519u32 } else { 0x7a879d8a };
        write(&mut c, "q3", pack(&[0, 0, 0, tj.rotate_left(j as u32)]));
        execute(&mut c, 0xce420c20);
        let ss1 = read(&mut c, "q0");
        write(&mut c, "q0", pack(&abcd));
        write(&mut c, "q1", ss1.clone());
        write(
            &mut c,
            "q2",
            pack(&[0, schedule[j] ^ schedule[j + 4], 0, 0]),
        );
        execute(&mut c, if j < 16 { 0xce429020 } else { 0xce429420 });
        abcd = words(&mut c, "q0").try_into().unwrap();
        write(&mut c, "q0", pack(&efgh));
        write(&mut c, "q1", ss1);
        write(&mut c, "q2", pack(&[0, schedule[j], 0, 0]));
        execute(&mut c, if j < 16 { 0xce429820 } else { 0xce429c20 });
        efgh = words(&mut c, "q0").try_into().unwrap();
    }
    let digest = abcd
        .into_iter()
        .rev()
        .chain(efgh.into_iter().rev())
        .zip(initial)
        .map(|(a, b)| format!("{:08x}", a ^ b))
        .collect::<String>();
    assert_eq!(
        digest,
        "66c7f0f462eeedd9d1f2d46bdc10e4e24167c4875cf2f7a2297da02b8f4ba8e0"
    );
}

#[test]
fn sha512_schedule_and_sha3_preserve_symbolic_high_lanes() {
    let mut c = context();
    let input: BigUint =
        (BigUint::from(0x123456789abcdef0u64) << 64) | BigUint::from(0xfedcba9876543210u64);
    write(&mut c, "q0", input.clone());
    write(&mut c, "q1", input.clone());
    write(&mut c, "q2", input.clone());
    write(&mut c, "q3", input.clone());
    let src = c.register("q1").unwrap();
    let variable = c.symbolize_register(&src, "schedule".into()).unwrap();
    c.set_register_taint(&src, true).unwrap();
    execute(&mut c, 0xcec08020);
    let dst = c.register("q0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    let sigma = |x: u64| x.rotate_right(1) ^ x.rotate_right(8) ^ (x >> 7);
    let expected = BigUint::from(0xfedcba9876543210u64.wrapping_add(sigma(0x123456789abcdef0)))
        | (BigUint::from(0x123456789abcdef0u64.wrapping_add(sigma(0xfedcba9876543210))) << 64);
    assert_eq!(result.evaluate(), expected);
    c.set_concrete_variable_value(&variable, 0u32.into())
        .unwrap();
    let expected = BigUint::from(0xfedcba9876543210u64.wrapping_add(sigma(0x123456789abcdef0)))
        | (BigUint::from(0x123456789abcdef0u64) << 64);
    assert_eq!(result.evaluate(), expected);
    assert!(c.taint_engine().unwrap().is_register_tainted(&dst));
    write(&mut c, "q1", input.clone());
    execute(&mut c, 0xce020c20);
    assert_eq!(read(&mut c, "q0"), input);
    execute(&mut c, 0xce220c20);
    assert_eq!(read(&mut c, "q0"), input);
    execute(&mut c, 0xce824420);
    assert_eq!(read(&mut c, "q0"), 0u32.into());
    execute(&mut c, 0xce628c20);
    let lo = 0xfedcba9876543210u64;
    let hi = 0x123456789abcdef0u64;
    assert_eq!(
        read(&mut c, "q0"),
        BigUint::from(lo ^ lo.rotate_left(1)) | (BigUint::from(hi ^ hi.rotate_left(1)) << 64)
    );
}

#[test]
fn sm4_symbolic_substitution_recomputes_and_carries_taint() {
    let mut c = context();
    write(
        &mut c,
        "q0",
        pack(&[0x01234567, 0x89abcdef, 0xfedcba98, 0x76543210]),
    );
    write(
        &mut c,
        "q1",
        pack(&[0xf12186f9, 0x41662b61, 0x5a6ab19a, 0x7ba92077]),
    );
    let source = c.register("q0").unwrap();
    let variable = c.symbolize_register(&source, "plaintext".into()).unwrap();
    c.set_register_taint(&source, true).unwrap();
    execute(&mut c, 0xcec08420);
    let result = c.register_ast(&source).unwrap();
    assert_eq!(
        result.evaluate(),
        pack(&[0x27fad345, 0xa18b4cb2, 0x11c1e22a, 0xcc13e2ee])
    );
    c.set_concrete_variable_value(&variable, 0u32.into())
        .unwrap();
    let mut concrete = context();
    write(
        &mut concrete,
        "q1",
        pack(&[0xf12186f9, 0x41662b61, 0x5a6ab19a, 0x7ba92077]),
    );
    execute(&mut concrete, 0xcec08420);
    assert_eq!(result.evaluate(), read(&mut concrete, "q0"));
    assert!(result.is_symbolized());
    assert!(c.taint_engine().unwrap().is_register_tainted(&source));
}
