//! Public prepared-form errors must retain native diagnostics and partial read effects.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, InstructionHandle};
use ferriton_ast_foundation_core::{Instruction, OperandWrapper};
use std::{cell::RefCell, rc::Rc};

fn prepared(context: &mut ArmContext, bytes: &[u8]) -> InstructionHandle {
    let mut value = Instruction::new(bytes).unwrap();
    value.set_address(0x4000);
    context.disassemble(&mut value).unwrap();
    Rc::new(RefCell::new(value))
}

#[test]
fn zero_lsb_bfi_reports_native_ast_error_after_both_register_reads() {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let instruction = prepared(&mut context, &0x331f0020u32.to_le_bytes());
    instruction.borrow_mut().set_instruction_type(469);
    instruction.borrow_mut().operands_mut()[2] =
        OperandWrapper::from_immediate(&Immediate::new(0, 4).unwrap());
    assert_eq!(
        context.build_semantics(&instruction).unwrap_err(),
        "ExtractNode::init(): The size of the extraction is higher than the child expression."
    );
    let instruction = instruction.borrow();
    assert_eq!(instruction.reads().len(), 2);
    assert!(instruction.expressions().is_empty());
    assert!(instruction.writes().is_empty());
}

#[test]
fn prepared_field_boundaries_preserve_unsigned_wrap_and_native_error_staging() {
    for (lsb, width, diagnostic, reads) in [
        (
            0,
            33,
            "AArch64Semantics::bfi_s(): Invalid lsb and width.",
            0,
        ),
        (
            0,
            0,
            "ExtractNode::init(): The size of the extraction is higher than the child expression.",
            2,
        ),
        (
            u32::MAX,
            1,
            "ExtractNode::init(): The size of the extraction is higher than the child expression.",
            2,
        ),
    ] {
        let mut context = ArmContext::new();
        context.set_architecture(Architecture::Aarch64);
        let instruction = prepared(&mut context, &0x331f0020u32.to_le_bytes());
        instruction.borrow_mut().set_instruction_type(469);
        for (index, value) in [(2, lsb), (3, width)] {
            instruction.borrow_mut().operands_mut()[index] =
                OperandWrapper::from_immediate(&Immediate::new(value.into(), 4).unwrap());
        }
        assert_eq!(
            context.build_semantics(&instruction).unwrap_err(),
            diagnostic
        );
        assert_eq!(instruction.borrow().reads().len(), reads);
        assert!(instruction.borrow().expressions().is_empty());
    }
}

#[test]
fn malformed_modified_immediate_runs_common_ir_before_its_specific_diagnostic() {
    for (thumb, bytes) in [(false, vec![1, 0, 129, 226]), (true, vec![1, 241, 1, 0])] {
        let mut context = ArmContext::new();
        context.set_architecture(Architecture::Arm32);
        context.set_thumb(thumb);
        let instruction = prepared(&mut context, &bytes);
        context.build_semantics(&instruction).unwrap();
        assert!(!instruction.borrow().expressions().is_empty());
        instruction
            .borrow_mut()
            .operands_mut()
            .push(OperandWrapper::from_register(
                &context.register("r2").unwrap(),
            ));
        assert_eq!(
            context.build_semantics(&instruction).unwrap_err(),
            "Arm32Semantics::add_s(): Invalid operand type."
        );
        let instruction = instruction.borrow();
        assert!(instruction.expressions().is_empty());
        assert!(instruction.reads().is_empty());
        assert!(instruction.writes().is_empty());
    }
}

#[test]
fn invalid_rev16_width_retains_the_immediate_read_before_failure() {
    for (thumb, bytes) in [(false, vec![177, 15, 191, 230]), (true, vec![72, 186])] {
        let mut context = ArmContext::new();
        context.set_architecture(Architecture::Arm32);
        context.set_thumb(thumb);
        let instruction = prepared(&mut context, &bytes);
        instruction.borrow_mut().set_instruction_type(111);
        instruction.borrow_mut().operands_mut()[1] =
            OperandWrapper::from_immediate(&Immediate::new(42, 1).unwrap());
        assert_eq!(
            context.build_semantics(&instruction).unwrap_err(),
            "Arm32Semantic::rev16_s(): Invalid operand size."
        );
        let instruction = instruction.borrow();
        assert_eq!(instruction.immediates().len(), 1);
        assert!(instruction.expressions().is_empty());
        assert!(instruction.writes().is_empty());
    }
}
