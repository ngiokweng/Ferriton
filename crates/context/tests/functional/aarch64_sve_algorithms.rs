//! Cross-element SVE algorithms checked against independent scalar references.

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

fn permute(kind: u32, data: u64, mask: u64, bits: u32) -> u64 {
    let mut result = 0;
    let mut cursor = 0;
    for bit in 0..bits {
        if mask >> bit & 1 != 0 {
            if kind == 0 {
                result |= (data >> cursor & 1) << bit;
            } else {
                result |= (data >> bit & 1) << cursor;
            }
            cursor += 1;
        }
    }
    if kind == 2 {
        for bit in 0..bits {
            if mask >> bit & 1 == 0 {
                result |= (data >> bit & 1) << cursor;
                cursor += 1;
            }
        }
    }
    result
}

#[test]
fn bit_permutation_masks_remain_symbolic_at_each_element_width() {
    for (word, bits, kind) in [(0x4502b420, 8, 0), (0x4542b020, 16, 1), (0x45c2b820, 64, 2)] {
        let mut c = context(384);
        let lanes = (384 / bits) as usize;
        let mask = if bits == 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        let data = (0..lanes)
            .map(|i| (0xfedc_ba98_7654_3210u64.rotate_left(i as u32)) & mask)
            .collect::<Vec<_>>();
        let selectors = (0..lanes)
            .map(|i| {
                if i % 3 == 0 {
                    0
                } else if i % 3 == 1 {
                    mask
                } else {
                    0x5555_5555_5555_5555 & mask
                }
            })
            .collect::<Vec<_>>();
        write(&mut c, "z1", pack(bits, &data));
        write(&mut c, "z2", pack(bits, &selectors));
        let reg = c.register("z2").unwrap();
        let var = c.symbolize_register(&reg, "bit mask".into()).unwrap();
        c.set_register_taint(&reg, true).unwrap();
        execute(&mut c, word);
        let out = c.register("z0").unwrap();
        let result = c.register_ast(&out).unwrap();
        assert_eq!(
            result.evaluate(),
            pack(
                bits,
                &data
                    .iter()
                    .zip(&selectors)
                    .map(|(x, m)| permute(kind, *x, *m, bits))
                    .collect::<Vec<_>>()
            )
        );
        let changed = selectors.iter().map(|m| !m & mask).collect::<Vec<_>>();
        c.set_concrete_variable_value(&var, pack(bits, &changed))
            .unwrap();
        assert_eq!(
            result.evaluate(),
            pack(
                bits,
                &data
                    .iter()
                    .zip(&changed)
                    .map(|(x, m)| permute(kind, *x, *m, bits))
                    .collect::<Vec<_>>()
            )
        );
        assert!(c.is_register_tainted(&out).unwrap());
    }
}

#[test]
fn histogram_counts_use_prefix_masks_and_segment_boundaries() {
    let mut c = context(256);
    write(&mut c, "z1", pack(32, &[1, 2, 1, 3, 2, 1, 1, 2]));
    write(&mut c, "z2", pack(32, &[1, 1, 2, 3, 2, 1, 2, 2]));
    write(&mut c, "p0", 0x1101_0111u32.into());
    execute(&mut c, 0x45a2c020);
    assert_eq!(read(&mut c, "z0"), pack(32, &[1, 0, 2, 0, 2, 0, 2, 4]));
    let a = (0..32)
        .map(|i| if i < 16 { 1 } else { 2 })
        .collect::<Vec<u64>>();
    let b = (0..32)
        .map(|i| if !(8..24).contains(&i) { 1 } else { 2 })
        .collect::<Vec<u64>>();
    write(&mut c, "z1", pack(8, &a));
    write(&mut c, "z2", pack(8, &b));
    execute(&mut c, 0x4522a020);
    assert_eq!(read(&mut c, "z0"), pack(8, &[8; 32]));
}

#[test]
fn matches_search_inactive_source_lanes_and_update_predicate_flags() {
    let mut c = context(256);
    let mut a = [0u64; 32];
    a[0] = 7;
    a[1] = 9;
    a[16] = 9;
    a[31] = 7;
    let mut b = [0u64; 32];
    b[15] = 7;
    b[30] = 9;
    write(&mut c, "z1", pack(8, &a));
    write(&mut c, "z2", pack(8, &b));
    write(&mut c, "p1", 0x8001_0003u32.into());
    execute(&mut c, 0x45228420);
    assert_eq!(read(&mut c, "p0"), 0x0001_0001u32.into());
    assert_eq!(read(&mut c, "n"), 1u32.into());
    assert_eq!(read(&mut c, "z"), 0u32.into());
    assert_eq!(read(&mut c, "c"), 1u32.into());
    assert_eq!(read(&mut c, "v"), 0u32.into());
    write(
        &mut c,
        "z1",
        pack(16, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]),
    );
    write(&mut c, "z2", pack(16, &[1; 16]));
    write(&mut c, "p1", 0x5555_5555u32.into());
    execute(&mut c, 0x45628430);
    assert_eq!(read(&mut c, "p0"), 0x5555_5554u32.into());
    assert_eq!(read(&mut c, "n"), 0u32.into());
    assert_eq!(read(&mut c, "c"), 0u32.into());
}

#[test]
fn carry_operations_publish_sum_and_carry_as_adjacent_lanes() {
    for (word, top, subtract, bits) in [
        (0x4502d020, false, false, 32),
        (0x4542d420, true, false, 64),
        (0x4582d020, false, true, 32),
        (0x45c2d420, true, true, 64),
    ] {
        let mut c = context(256);
        let max = if bits == 32 {
            u32::MAX as u64
        } else {
            u64::MAX
        };
        let n = (256 / bits) as usize;
        let mut old = vec![0; n];
        let mut a = vec![0; n];
        let mut b = vec![0; n];
        let mut expected = Vec::new();
        for pair in 0..n / 2 {
            let left = if pair % 2 == 0 { max } else { 0 };
            let right = pair as u64 + 1;
            let carry = (pair % 2) as u64;
            old[pair * 2] = left;
            a[pair * 2 + usize::from(top)] = right;
            b[pair * 2 + 1] = 0xaaaa_aaaa_aaaa_aaaau64 & max | carry;
            let rhs = if subtract { !right & max } else { right };
            let sum = left as u128 + rhs as u128 + carry as u128;
            expected.extend([sum as u64 & max, (sum >> bits) as u64]);
        }
        write(&mut c, "z0", pack(bits, &old));
        write(&mut c, "z1", pack(bits, &a));
        write(&mut c, "z2", pack(bits, &b));
        execute(&mut c, word);
        assert_eq!(read(&mut c, "z0"), pack(bits, &expected), "{word:08x}");
        assert_eq!(read(&mut c, "nzcv"), 0u32.into());
    }
}

#[test]
fn complex_integer_rotations_and_cross_element_xors() {
    let mut c = context(128);
    write(
        &mut c,
        "z0",
        pack(
            8,
            &[100, 100, 128, 127, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
        ),
    );
    write(&mut c, "z2", pack(8, &[100; 16]));
    execute(&mut c, 0x4500d840);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            8,
            &[
                0, 200, 28, 227, 157, 102, 159, 104, 161, 106, 163, 108, 165, 110, 167, 112
            ]
        )
    );
    write(&mut c, "z0", pack(16, &[32767, 32768, 1, 2, 3, 4, 5, 6]));
    write(&mut c, "z2", pack(16, &[1; 8]));
    execute(&mut c, 0x4541dc40);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[32767, 32768, 2, 1, 4, 3, 6, 5])
    );
    write(&mut c, "z0", pack(32, &[1; 4]));
    write(
        &mut c,
        "z1",
        pack(8, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]),
    );
    write(
        &mut c,
        "z2",
        pack(8, &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]),
    );
    execute(&mut c, 0x44821020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0xfffffff5, 0xffffffe5, 0xffffffd5, 0xffffffc5])
    );
    write(&mut c, "z0", pack(8, &[0xaa; 16]));
    write(&mut c, "z1", pack(8, &[1; 16]));
    write(&mut c, "z2", pack(8, &[2; 16]));
    execute(&mut c, 0x45029020);
    assert_eq!(
        read(&mut c, "z0"),
        pack(
            8,
            &[
                3, 0xaa, 3, 0xaa, 3, 0xaa, 3, 0xaa, 3, 0xaa, 3, 0xaa, 3, 0xaa, 3, 0xaa
            ]
        )
    );
}
