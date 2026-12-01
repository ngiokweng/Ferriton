//! JavaScript conversion boundaries, signed zero and symbolic FPCR controls.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c
}
fn write(c: &mut ArmContext, name: &str, value: u64) {
    c.write_register(&c.register(name).unwrap(), &value.into(), false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}
fn execute(c: &mut ArmContext) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0x1e7e0020u32.to_le_bytes()).unwrap(),
    ));
    assert_eq!(c.processing(&i).unwrap(), ExecutionFault::NoFault);
}

#[test]
fn javascript_conversion_wraps_instead_of_saturating_and_sets_exactness() {
    let mut values = vec![
        0.,
        -0.,
        1.,
        -1.,
        1.75,
        -1.75,
        2147483647.,
        2147483647.75,
        -2147483648.,
        -2147483648.75,
        2147483648.,
        -2147483649.,
        4294967297.,
        -4294967297.,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::from_bits(0x7ff0000000000001),
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MAX,
    ];
    // Cover all exponents with independent host modulo arithmetic, including shifts past 64 bits.
    for exponent in (0..2047u64).step_by(17) {
        for sign in [0, 1u64 << 63] {
            values.push(f64::from_bits(sign | (exponent << 52) | 0x0008123456789abc));
        }
    }
    let mut c = context();
    for value in values {
        write(&mut c, "x0", u64::MAX);
        write(&mut c, "d1", value.to_bits());
        write(&mut c, "fpsr", 2);
        for name in ["n", "z", "c", "v"] {
            write(&mut c, name, 1);
        }
        execute(&mut c);
        let integer = if value.is_finite() {
            (value.trunc() % 4294967296.) as i64 as u32
        } else {
            0
        };
        let invalid = !value.is_finite()
            || value.trunc() < i32::MIN as f64
            || value.trunc() > i32::MAX as f64;
        let fractional = !invalid && value.trunc() != value;
        let z = !invalid && !fractional && !(value == 0. && value.is_sign_negative());
        assert_eq!(
            read(&mut c, "x0"),
            integer.into(),
            "input={:016x}",
            value.to_bits()
        );
        assert_eq!(
            read(&mut c, "fpsr"),
            (2u32
                | if invalid {
                    1
                } else if fractional {
                    16
                } else {
                    0
                })
            .into()
        );
        assert_eq!(read(&mut c, "z"), u32::from(z).into());
        for name in ["n", "c", "v"] {
            assert_eq!(read(&mut c, name), 0u32.into());
        }
    }
}

#[test]
fn javascript_conversion_retains_source_and_exception_symbolic_dependencies() {
    let mut c = context();
    write(&mut c, "d1", 4294967297f64.to_bits());
    let src = c.register("d1").unwrap();
    let variable = c
        .symbolize_register(&src, "JavaScript input".into())
        .unwrap();
    c.set_register_taint(&src, true).unwrap();
    for name in ["n", "z", "c", "v"] {
        c.set_register_taint(&c.register(name).unwrap(), true)
            .unwrap();
    }
    execute(&mut c);
    let result = c.register_ast(&c.register("x0").unwrap()).unwrap();
    let flags = c.register_ast(&c.register("fpsr").unwrap()).unwrap();
    let z = c.register_ast(&c.register("z").unwrap()).unwrap();
    assert_eq!(result.evaluate(), 1u32.into());
    assert_eq!(flags.evaluate(), 1u32.into());
    c.set_concrete_variable_value(&variable, 7f64.to_bits().into())
        .unwrap();
    assert_eq!(result.evaluate(), 7u32.into());
    assert_eq!(flags.evaluate(), 0u32.into());
    assert_eq!(z.evaluate(), 1u32.into());
    c.set_concrete_variable_value(&variable, (-7.75f64).to_bits().into())
        .unwrap();
    assert_eq!(result.evaluate(), (-7i32 as u32).into());
    assert_eq!(flags.evaluate(), 16u32.into());
    assert_eq!(z.evaluate(), 0u32.into());
    assert!(c.is_register_tainted(&c.register("x0").unwrap()).unwrap());
    assert!(c.is_register_tainted(&c.register("z").unwrap()).unwrap());
    for name in ["n", "c", "v"] {
        assert!(!c.is_register_tainted(&c.register(name).unwrap()).unwrap());
    }
}

#[test]
fn javascript_input_flush_controls_keep_distinct_exception_and_zero_rules() {
    for sign in [0, 1u64 << 63] {
        for (control, expected) in [
            (0, 16),
            (1 << 24, 128),
            (1, 0),
            (3, 0),
            ((1 << 24) | 2, 16),
            ((1 << 24) | 3, 0),
            ((1 << 24) | 1, 128),
        ] {
            let mut c = context();
            write(&mut c, "d1", sign | 1);
            write(&mut c, "fpcr", control);
            execute(&mut c);
            assert_eq!(read(&mut c, "x0"), 0u32.into());
            assert_eq!(
                read(&mut c, "fpsr"),
                BigUint::from(expected as u32),
                "FPCR={control:08x}"
            );
            assert_eq!(read(&mut c, "z"), 0u32.into());
        }
    }
    let mut c = context();
    write(&mut c, "d1", 1);
    let control = c.register("fpcr").unwrap();
    let variable = c
        .symbolize_register(&control, "JavaScript flush control".into())
        .unwrap();
    c.set_register_taint(&control, true).unwrap();
    execute(&mut c);
    let flags = c.register_ast(&c.register("fpsr").unwrap()).unwrap();
    assert_eq!(flags.evaluate(), 16u32.into());
    c.set_concrete_variable_value(&variable, (1u32 << 24).into())
        .unwrap();
    assert_eq!(flags.evaluate(), 128u32.into());
    c.set_concrete_variable_value(&variable, 1u32.into())
        .unwrap();
    assert_eq!(flags.evaluate(), 0u32.into());
}
