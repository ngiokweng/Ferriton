use ferriton_modes_core::{Mode, Modes};
use ferriton_numeric_core::{BinaryOp, BitVector};
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use serde_json::json;

mod support;

fn bv(value: u64, width: u32) -> BitVector {
    BitVector::new(value.into(), width).unwrap()
}

#[test]
fn numeric_core_retains_native_width_errors_and_fixed_512_arithmetic() {
    assert_eq!(
        bv(255, 8).binary(BinaryOp::Add, &bv(1, 8)).unwrap(),
        bv(0, 8)
    );
    for (numerator, expected) in [(128, 1), (127, 255)] {
        assert_eq!(
            bv(numerator, 8).binary(BinaryOp::Sdiv, &bv(0, 8)).unwrap(),
            bv(expected, 8)
        );
    }
    let largest = BitVector::new((BigUint::from(1u32) << 511usize) - 1u32, 512).unwrap();
    assert_eq!(
        bv(2, 512).binary(BinaryOp::Smod, &largest).unwrap(),
        bv(0, 512)
    );
    let unmasked = bv(1, 1).binary(BinaryOp::Or, &bv(128, 8)).unwrap();
    assert_eq!(
        (unmasked.width(), unmasked.value()),
        (1, &BigUint::from(129u32))
    );
    assert_eq!(
        bv(1, 1).binary(BinaryOp::And, &bv(128, 8)).unwrap_err(),
        "TypeError: BvandNode::init(): Must take two nodes of same size."
    );
    assert!(BitVector::new(0u32.into(), 0).is_err());
    assert!(BitVector::new(0u32.into(), 513).is_err());
}

#[test]
fn mode_core_keeps_all_subsets_and_copy_independence() {
    for subset in 0u16..4096 {
        let mut value = Modes::new();
        assert!(value.is_mode_enabled(Mode::PcTrackingSymbolic));
        for (index, mode) in Mode::ALL.into_iter().enumerate() {
            value.set_mode(mode, subset & (1 << index) != 0);
        }
        let copy = value.clone();
        value.clear_modes();
        for (index, mode) in Mode::ALL.into_iter().enumerate() {
            assert!(!value.is_mode_enabled(mode));
            assert_eq!(copy.is_mode_enabled(mode), subset & (1 << index) != 0);
        }
    }
}

#[test]
fn variable_core_keeps_native_copy_text_and_constructor_errors() {
    let mut value = SymbolicVariable::new(
        VariableKind::Memory,
        u64::MAX,
        usize::MAX,
        512,
        "符號\0🙂".into(),
    )
    .unwrap();
    value.set_comment("before\0after".into());
    let copy = value.clone();
    value.set_alias(String::new());
    value.set_comment("changed".into());
    assert_eq!(copy.to_string(), "符號\0🙂:512");
    assert_eq!(copy.get_comment(), "before\0after");
    assert_eq!(value.get_name(), format!("SymVar_{}", usize::MAX));
    assert!(!copy.is_less_than(&value) && !value.is_less_than(&copy));
    for (width, error) in [
        (
            0,
            "SymbolicVariable::SymbolicVariable(): Size cannot be zero.",
        ),
        (
            513,
            "SymbolicVariable::SymbolicVariable(): Size cannot be greater than triton::bitsize::max_supported.",
        ),
    ] {
        assert_eq!(
            SymbolicVariable::new(VariableKind::Undefined, 0, 0, width, String::new()).unwrap_err(),
            error
        );
    }
}

#[test]
fn test_consumer_routes_to_all_three_public_targets() {
    assert_eq!(
        support::replay(
            &json!({"unit":"numeric", "ops":[{"op":"bvadd","width":8,"a":"255","b":"1"}]})
        ),
        json!([{"value":"0","width":8}])
    );
    let modes = support::replay(&json!({"unit":"modes", "ops":[{"op":"clear"}]}));
    assert_eq!(modes[0]["state"], json!(vec![false; 12]));
    let vars = support::replay(&json!({"unit":"symbolic-variable", "ops":[{"op":"snapshot"}]}));
    assert_eq!(vars[0]["state"]["name"], "SymVar_0");
}
