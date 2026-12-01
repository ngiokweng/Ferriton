//! CRC and AES known-answer programs, polynomial products and symbolic dependencies.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn process(ctx: &mut ArmContext, word: u32) {
    let mut instruction = Instruction::default();
    instruction.set_opcode(&word.to_le_bytes()).unwrap();
    instruction.set_address(0x4000);
    let instruction = Rc::new(RefCell::new(instruction));
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault
    );
}

fn write(ctx: &mut ArmContext, name: &str, value: impl Into<BigUint>) {
    let register = ctx.register(name).unwrap();
    ctx.write_register(&register, &value.into(), false).unwrap();
}

fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    let register = ctx.register(name).unwrap();
    ctx.read_register(&register, false).unwrap()
}

fn vector(hex: &str) -> BigUint {
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect::<Vec<_>>();
    BigUint::from_bytes_le(&bytes)
}

fn crc_reference(mut crc: u32, data: u64, bytes: u32, polynomial: u32) -> u32 {
    for byte in data.to_le_bytes().into_iter().take(bytes as usize) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { polynomial } else { 0 };
        }
    }
    crc
}

#[test]
fn crc32_variants_preserve_symbolic_data_and_seed_at_every_width() {
    for (word, bytes, castagnoli) in [
        (0x1ac24020, 1, false),
        (0x1ac24420, 2, false),
        (0x1ac24820, 4, false),
        (0x9ac24c20, 8, false),
        (0x1ac25020, 1, true),
        (0x1ac25420, 2, true),
        (0x1ac25820, 4, true),
        (0x9ac25c20, 8, true),
    ] {
        let mut ctx = context();
        let polynomial = if castagnoli { 0x82f63b78 } else { 0xedb88320 };
        let seed = 0x89abcdefu32;
        let data = 0xfedcba9876543210u64;
        write(&mut ctx, "x0", u64::MAX);
        write(&mut ctx, "w1", seed);
        write(&mut ctx, "x2", data);
        let r1 = ctx.register("w1").unwrap();
        let r2 = ctx.register(if bytes == 8 { "x2" } else { "w2" }).unwrap();
        let seed_variable = ctx.symbolize_register(&r1, "seed".into()).unwrap();
        let data_variable = ctx.symbolize_register(&r2, "data".into()).unwrap();
        ctx.set_register_taint(&r2, true).unwrap();
        process(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, "x0"),
            crc_reference(seed, data, bytes, polynomial).into()
        );
        let dst = ctx.register("w0").unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        ctx.set_concrete_variable_value(&seed_variable, 0x13579bdfu32.into())
            .unwrap();
        ctx.set_concrete_variable_value(&data_variable, 0x10203040u32.into())
            .unwrap();
        assert_eq!(
            result.evaluate(),
            crc_reference(0x13579bdf, 0x10203040, bytes, polynomial).into()
        );
    }
}

#[test]
fn crc32_and_crc32c_match_standard_check_strings() {
    for (word, expected) in [(0x1ac24020, 0xcbf43926u32), (0x1ac25020, 0xe3069283)] {
        let mut ctx = context();
        write(&mut ctx, "w1", u32::MAX);
        for byte in b"123456789" {
            write(&mut ctx, "w2", u32::from(*byte));
            process(&mut ctx, word);
            let crc = read(&mut ctx, "w0");
            write(&mut ctx, "w1", crc);
        }
        assert_eq!(
            read(&mut ctx, "w0") ^ BigUint::from(u32::MAX),
            expected.into()
        );
    }
}

#[test]
fn aes_round_and_mix_columns_match_fips197_intermediate_values() {
    let mut ctx = context();
    write(&mut ctx, "v0", vector("00112233445566778899aabbccddeeff"));
    write(&mut ctx, "v1", vector("000102030405060708090a0b0c0d0e0f"));
    process(&mut ctx, 0x4e284820); // AESE v0.16b, v1.16b
    let sub_shift = vector("6353e08c0960e104cd70b751bacad0e7");
    assert_eq!(read(&mut ctx, "v0"), sub_shift);
    write(&mut ctx, "v1", sub_shift.clone());
    process(&mut ctx, 0x4e286820); // AESMC v0.16b, v1.16b
    assert_eq!(
        read(&mut ctx, "v0"),
        vector("5f72641557f5bc92f7be3b291db9f91a")
    );
    let mixed = read(&mut ctx, "v0");
    write(&mut ctx, "v1", mixed);
    process(&mut ctx, 0x4e287820); // AESIMC v0.16b, v1.16b
    assert_eq!(read(&mut ctx, "v0"), sub_shift);
    write(&mut ctx, "v1", 0u32);
    process(&mut ctx, 0x4e285820); // AESD v0.16b, v1.16b
    assert_eq!(
        read(&mut ctx, "v0"),
        vector("00102030405060708090a0b0c0d0e0f0")
    );
}

#[test]
fn aes_symbolic_key_remains_live_through_substitution_and_taint() {
    let mut ctx = context();
    write(&mut ctx, "v0", 0u32);
    write(&mut ctx, "v1", 0u32);
    let key = ctx.register("v1").unwrap();
    let variable = ctx.symbolize_register(&key, "key".into()).unwrap();
    ctx.set_register_taint(&key, true).unwrap();
    process(&mut ctx, 0x4e284820);
    assert_eq!(
        read(&mut ctx, "v0"),
        vector("63636363636363636363636363636363")
    );
    let dst = ctx.register("v0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert!(result.is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
    ctx.set_concrete_variable_value(&variable, vector("000102030405060708090a0b0c0d0e0f"))
        .unwrap();
    assert_eq!(
        result.evaluate(),
        vector("636b6776f201ab7b30d777c5fe7c6f2b")
    );
}

fn carryless_product(a: u64, b: u64) -> u128 {
    (0..64).fold(0u128, |result, bit| {
        result
            ^ if (b >> bit) & 1 != 0 {
                u128::from(a) << bit
            } else {
                0
            }
    })
}

#[test]
fn polynomial_multiply_selects_lanes_and_halves_without_integer_carries() {
    for (word, wide, high, byte_lanes) in [
        (0x6e229c20, false, false, true),
        (0x2e229c20, false, false, true),
        (0x0e22e020, true, false, true),
        (0x4e22e020, true, true, true),
        (0x0ee2e020, true, false, false),
        (0x4ee2e020, true, true, false),
    ] {
        let mut ctx = context();
        let a = 0x814223147f6e5d4cfedcba9876543210u128;
        let b = 0xf0e0d0c0b0a090800102030405060708u128;
        write(&mut ctx, "v1", a);
        write(&mut ctx, "v2", b);
        let source = ctx.register("v2").unwrap();
        let variable = ctx
            .symbolize_register(&source, "polynomial".into())
            .unwrap();
        ctx.set_register_taint(&source, true).unwrap();
        process(&mut ctx, word);
        let expected = if byte_lanes {
            let lanes = if word == 0x6e229c20 { 16 } else { 8 };
            (0..lanes).fold(0u128, |result, lane| {
                let offset = (if high { 64 } else { 0 }) + lane * 8;
                let product =
                    carryless_product(((a >> offset) & 255) as u64, ((b >> offset) & 255) as u64);
                result
                    | ((product & if wide { 65535 } else { 255 })
                        << (lane * if wide { 16 } else { 8 }))
            })
        } else {
            carryless_product(
                (a >> if high { 64 } else { 0 }) as u64,
                (b >> if high { 64 } else { 0 }) as u64,
            )
        };
        assert_eq!(read(&mut ctx, "v0"), expected.into());
        let dst = ctx.register("v0").unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        ctx.set_concrete_variable_value(&variable, 0u32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 0u32.into());
    }
}

fn words(value: [u32; 4]) -> BigUint {
    BigUint::from_bytes_le(
        &value
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
}

fn read_words(ctx: &mut ArmContext, register: &str) -> [u32; 4] {
    let mut bytes = read(ctx, register).to_bytes_le();
    bytes.resize(16, 0);
    std::array::from_fn(|index| {
        u32::from_le_bytes(bytes[index * 4..index * 4 + 4].try_into().unwrap())
    })
}

#[test]
fn sha1_instruction_program_hashes_abc_to_the_standard_digest() {
    let initial = [
        0x67452301u32,
        0xefcdab89,
        0x98badcfe,
        0x10325476,
        0xc3d2e1f0,
    ];
    let mut schedule = [0u32; 80];
    schedule[0] = 0x61626380;
    schedule[15] = 24;
    for index in 16..80 {
        schedule[index] = (schedule[index - 3]
            ^ schedule[index - 8]
            ^ schedule[index - 14]
            ^ schedule[index - 16])
            .rotate_left(1);
    }
    let mut ctx = context();
    write(&mut ctx, "q0", words(initial[..4].try_into().unwrap()));
    write(&mut ctx, "s1", initial[4]);
    for index in (0..80).step_by(4) {
        let (opcode, constant) = match index {
            0..20 => (0x5e020020, 0x5a827999),
            20..40 => (0x5e021020, 0x6ed9eba1),
            40..60 => (0x5e022020, 0x8f1bbcdc),
            _ => (0x5e021020, 0xca62c1d6),
        };
        let old_a = read_words(&mut ctx, "q0")[0];
        write(
            &mut ctx,
            "v2",
            words(std::array::from_fn(|lane| {
                schedule[index + lane].wrapping_add(constant)
            })),
        );
        process(&mut ctx, opcode);
        write(&mut ctx, "s3", old_a);
        process(&mut ctx, 0x5e280861); // SHA1H s1, s3
    }
    let mut digest = read_words(&mut ctx, "q0").to_vec();
    digest.push(read(&mut ctx, "s1").iter_u32_digits().next().unwrap_or(0));
    for (word, init) in digest.iter_mut().zip(initial) {
        *word = word.wrapping_add(init);
    }
    assert_eq!(
        digest,
        [0xa9993e36, 0x4706816a, 0xba3e2571, 0x7850c26c, 0x9cd0d89d]
    );
}

const SHA256_CONSTANTS: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[test]
fn sha256_instruction_program_hashes_abc_to_the_standard_digest() {
    let initial = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut schedule = [0u32; 64];
    schedule[0] = 0x61626380;
    schedule[15] = 24;
    for index in 16..64 {
        let x = schedule[index - 15];
        let y = schedule[index - 2];
        let sigma0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let sigma1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        schedule[index] = schedule[index - 16]
            .wrapping_add(sigma0)
            .wrapping_add(schedule[index - 7])
            .wrapping_add(sigma1);
    }
    let mut ctx = context();
    write(&mut ctx, "q0", words(initial[..4].try_into().unwrap()));
    write(&mut ctx, "q1", words(initial[4..].try_into().unwrap()));
    for index in (0..64).step_by(4) {
        let old = read(&mut ctx, "q0");
        write(&mut ctx, "q3", old);
        write(
            &mut ctx,
            "v2",
            words(std::array::from_fn(|lane| {
                schedule[index + lane].wrapping_add(SHA256_CONSTANTS[index + lane])
            })),
        );
        process(&mut ctx, 0x5e024020); // SHA256H q0, q1, v2.4s
        process(&mut ctx, 0x5e025061); // SHA256H2 q1, q3, v2.4s
    }
    let mut digest = read_words(&mut ctx, "q0").to_vec();
    digest.extend(read_words(&mut ctx, "q1"));
    for (word, init) in digest.iter_mut().zip(initial) {
        *word = word.wrapping_add(init);
    }
    assert_eq!(
        digest,
        [
            0xba7816bf, 0x8f01cfea, 0x414140de, 0x5dae2223, 0xb00361a3, 0x96177a9c, 0xb410ff61,
            0xf20015ad
        ]
    );
}

fn sha_schedule_reference(kind: u32, d: [u32; 4], n: [u32; 4], m: [u32; 4]) -> [u32; 4] {
    match kind {
        272 => [
            d[0] ^ d[2] ^ m[0],
            d[1] ^ d[3] ^ m[1],
            d[2] ^ n[0] ^ m[2],
            d[3] ^ n[1] ^ m[3],
        ],
        273 => {
            let t = [d[0] ^ n[1], d[1] ^ n[2], d[2] ^ n[3], d[3]];
            [
                t[0].rotate_left(1),
                t[1].rotate_left(1),
                t[2].rotate_left(1),
                t[3].rotate_left(1) ^ t[0].rotate_left(2),
            ]
        }
        276 => std::array::from_fn(|i| {
            let x = if i == 3 { n[0] } else { d[i + 1] };
            d[i].wrapping_add(x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3))
        }),
        _ => {
            let shuffle = [n[1], n[2], n[3], m[0]];
            let mut result = [0u32; 4];
            for index in 0..4 {
                let x = if index < 2 {
                    m[index + 2]
                } else {
                    result[index - 2]
                };
                result[index] = d[index]
                    .wrapping_add(shuffle[index])
                    .wrapping_add(x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10));
            }
            result
        }
    }
}

#[test]
fn sha_schedule_updates_re_evaluate_symbolic_destination_and_propagate_taint() {
    for (kind, word) in [
        (272, 0x5e023020),
        (273, 0x5e281820),
        (276, 0x5e282820),
        (277, 0x5e026020),
    ] {
        let mut ctx = context();
        let d = [0x12345678, 0x9abcdef0, 0xfedcba98, 0x76543210];
        let n = [0x01234567, 0x89abcdef, 0xff00ff00, 0x00ff00ff];
        let m = [0x80000000, 0x40000000, 0x20000000, 0x10000000];
        write(&mut ctx, "v0", words(d));
        write(&mut ctx, "v1", words(n));
        write(&mut ctx, "v2", words(m));
        let destination = ctx.register("v0").unwrap();
        let variable = ctx
            .symbolize_register(&destination, "schedule".into())
            .unwrap();
        ctx.set_register_taint(&destination, true).unwrap();
        process(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, "v0"),
            words(sha_schedule_reference(kind, d, n, m))
        );
        let result = ctx.register_ast(&destination).unwrap();
        assert!(result.is_symbolized());
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&destination)
        );
        let replacement = [1, 2, 3, 4];
        ctx.set_concrete_variable_value(&variable, words(replacement))
            .unwrap();
        assert_eq!(
            result.evaluate(),
            words(sha_schedule_reference(kind, replacement, n, m))
        );
    }
}

fn sha_round_reference(kind: u32, d: [u32; 4], n: [u32; 4], m: [u32; 4]) -> [u32; 4] {
    if matches!(kind, 268 | 270 | 271) {
        let mut x = d;
        let mut e = n[0];
        for word in m {
            let f = match kind {
                268 => (x[1] & x[2]) ^ (!x[1] & x[3]),
                270 => (x[1] & x[2]) ^ (x[1] & x[3]) ^ (x[2] & x[3]),
                _ => x[1] ^ x[2] ^ x[3],
            };
            let next = x[0]
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(word);
            e = x[3];
            x = [next, x[0], x[1].rotate_left(30), x[2]];
        }
        x
    } else {
        let (mut x, mut y) = if kind == 275 { (d, n) } else { (n, d) };
        for word in m {
            let sigma0 = x[0].rotate_right(2) ^ x[0].rotate_right(13) ^ x[0].rotate_right(22);
            let sigma1 = y[0].rotate_right(6) ^ y[0].rotate_right(11) ^ y[0].rotate_right(25);
            let choose = (y[0] & y[1]) ^ (!y[0] & y[2]);
            let majority = (x[0] & x[1]) ^ (x[0] & x[2]) ^ (x[1] & x[2]);
            let t = y[3]
                .wrapping_add(sigma1)
                .wrapping_add(choose)
                .wrapping_add(word);
            let next_x = t.wrapping_add(sigma0).wrapping_add(majority);
            let next_y = t.wrapping_add(x[3]);
            x = [next_x, x[0], x[1], x[2]];
            y = [next_y, y[0], y[1], y[2]];
        }
        if kind == 275 { x } else { y }
    }
}

#[test]
fn sha_rounds_keep_symbolic_schedule_dependencies_and_taint() {
    for (kind, word) in [
        (268, 0x5e020020),
        (270, 0x5e022020),
        (271, 0x5e021020),
        (274, 0x5e025020),
        (275, 0x5e024020),
    ] {
        let mut ctx = context();
        let d = [0x12345678, 0x9abcdef0, 0xfedcba98, 0x76543210];
        let n = [0x01234567, 0x89abcdef, 0xff00ff00, 0x00ff00ff];
        let m = [1, 2, 3, 4];
        write(&mut ctx, "v0", words(d));
        write(&mut ctx, "v1", words(n));
        write(&mut ctx, "v2", words(m));
        let schedule = ctx.register("v2").unwrap();
        let variable = ctx.symbolize_register(&schedule, "rounds".into()).unwrap();
        ctx.set_register_taint(&schedule, true).unwrap();
        process(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, "v0"),
            words(sha_round_reference(kind, d, n, m))
        );
        let dst = ctx.register("v0").unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        let replacement = [0x40000000, 0x80000000, 0xffff0000, 0x0000ffff];
        ctx.set_concrete_variable_value(&variable, words(replacement))
            .unwrap();
        assert_eq!(
            result.evaluate(),
            words(sha_round_reference(kind, d, n, replacement))
        );
    }
    let mut ctx = context();
    write(&mut ctx, "v0", u128::MAX);
    write(&mut ctx, "s1", 0x12345678u32);
    let source = ctx.register("s1").unwrap();
    let variable = ctx.symbolize_register(&source, "rotate".into()).unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    process(&mut ctx, 0x5e280820);
    assert_eq!(read(&mut ctx, "v0"), 0x12345678u32.rotate_right(2).into());
    let dst = ctx.register("s0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
    ctx.set_concrete_variable_value(&variable, 0x80000001u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0x80000001u32.rotate_right(2).into());
}
