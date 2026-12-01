//! Exhaustive VFPExpandImm encodings and scalable merging behavior.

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
            .unwrap_or_else(|e| { panic!("{word:08x} {}: {e}", i.borrow().disassembly()) }),
        ExecutionFault::NoFault
    );
}
fn expanded(bits: u32, imm: u32) -> u64 {
    let (fraction, bias) = match bits {
        16 => (10, 15i32),
        32 => (23, 127),
        _ => (52, 1023),
    };
    let exponent = if imm & 0x40 == 0 { 1 } else { -3 } + ((imm >> 4) & 3) as i32;
    (((imm >> 7) as u64) << (bits - 1))
        | (((bias + exponent) as u64) << fraction)
        | (((imm & 15) as u64) << (fraction - 4))
}

#[test]
fn every_floating_immediate_duplicates_exactly_without_fpcr_or_destination_taint() {
    for (bits, size) in [(16, 0x400000), (32, 0x800000), (64, 0xc00000)] {
        let mut c = context(384);
        write(&mut c, "fpsr", 0x81u32.into());
        for name in ["fpcr", "z0"] {
            let r = c.register(name).unwrap();
            c.symbolize_register(&r, format!("unused {name}")).unwrap();
            c.set_register_taint(&r, true).unwrap();
        }
        for imm in 0..256 {
            execute(&mut c, 0x2539c000 | size | (imm << 5));
            assert_eq!(
                read(&mut c, "z0"),
                pack(bits, &vec![expanded(bits, imm); (384 / bits) as usize])
            );
            let dst = c.register("z0").unwrap();
            assert!(!c.register_ast(&dst).unwrap().is_symbolized());
            assert!(!c.is_register_tainted(&dst).unwrap());
        }
        assert_eq!(read(&mut c, "fpsr"), 0x81u32.into());
    }
}

#[test]
fn floating_copy_merges_symbolic_predicates_and_prior_lane_values() {
    for (bits, size) in [(16, 0x400000), (32, 0x800000), (64, 0xc00000)] {
        let mut c = context(384);
        let lanes = 384 / bits;
        let old = (0..lanes).map(|i| 0x42 + i as u64).collect::<Vec<_>>();
        write(&mut c, "z0", pack(bits, &old));
        let old_register = c.register("z0").unwrap();
        let old_variable = c
            .symbolize_register(&old_register, "old floating lanes".into())
            .unwrap();
        let mask = (0..lanes)
            .filter(|i| i % 2 == 0)
            .fold(BigUint::from(0u32), |v, i| {
                v | (BigUint::from(1u32) << (i * (bits / 8)))
            });
        write(&mut c, "p0", mask);
        let predicate = c.register("p0").unwrap();
        let variable = c
            .symbolize_register(&predicate, "floating copy mask".into())
            .unwrap();
        c.set_register_taint(&predicate, true).unwrap();
        execute(&mut c, 0x0510c000 | size | (0xc0 << 5));
        let result = c.register_ast(&old_register).unwrap();
        assert_eq!(
            result.evaluate(),
            pack(
                bits,
                &old.iter()
                    .enumerate()
                    .map(|(i, v)| if i % 2 == 0 { expanded(bits, 0xc0) } else { *v })
                    .collect::<Vec<_>>()
            )
        );
        c.set_concrete_variable_value(&variable, (BigUint::from(1u32) << 48) - 1u32)
            .unwrap();
        assert_eq!(
            result.evaluate(),
            pack(bits, &vec![expanded(bits, 0xc0); lanes as usize])
        );
        c.set_concrete_variable_value(&variable, 0u32.into())
            .unwrap();
        c.set_concrete_variable_value(&old_variable, pack(bits, &vec![0x75; lanes as usize]))
            .unwrap();
        assert_eq!(result.evaluate(), pack(bits, &vec![0x75; lanes as usize]));
        assert!(c.is_register_tainted(&old_register).unwrap());
    }
}
