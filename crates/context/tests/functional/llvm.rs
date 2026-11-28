//! LLVM capability guards, scoped calls and native ARM producer/consumer witnesses.
#[cfg(feature = "llvm")]
use ferriton_arm_context_core::CallbackId;
use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::AstContext;
#[cfg(feature = "llvm")]
#[cfg(feature = "llvm")]
#[cfg(feature = "llvm")]
use std::{cell::Cell, rc::Rc};

#[test]
fn llvm_feature_and_lifecycle_guards_keep_native_precedence() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let literal = AstContext::bitvector(&owner.ast_context(), 42u8.into(), 8)?;
    let guard = "Context::checkLifting(): Lifting engine is undefined, you should define an architecture first.";
    assert_eq!(
        owner.lift_to_llvm(None, "f", false).err().as_deref(),
        Some(guard)
    );
    assert_eq!(
        owner.simplify_ast_via_llvm(None).err().as_deref(),
        Some(guard)
    );
    for architecture in [Architecture::Aarch64, Architecture::Arm32] {
        owner.set_architecture(architecture);
        #[cfg(feature = "llvm")]
        {
            assert!(
                owner
                    .lift_to_llvm(Some(&literal), "f", false)?
                    .contains("ret i8 42")
            );
            assert_eq!(
                owner
                    .simplify_ast_via_llvm(Some(&literal))?
                    .ok_or("missing literal")?
                    .evaluate(),
                42u8.into()
            );
        }
        #[cfg(not(feature = "llvm"))]
        {
            assert_eq!(
                owner.lift_to_llvm(None, "f", false).err().as_deref(),
                Some("Context::liftToLLVM(): Triton not built with LLVM")
            );
            assert_eq!(
                owner.simplify_ast_via_llvm(None).err().as_deref(),
                Some("Context::simplifyAstViaLLVM(): Triton not built with LLVM")
            );
        }
        assert!(
            owner
                .simplify_with_backends(Some(&literal), false, false)?
                .ok_or("missing callback result")?
                .ptr_eq(&literal)
        );
        owner.remove_engines();
        assert_eq!(
            owner.lift_to_llvm(None, "f", false).err().as_deref(),
            Some(guard)
        );
        owner.init_engines()?;
    }
    Ok(())
}

#[cfg(feature = "llvm")]
#[test]
fn scoped_llvm_calls_preserve_owners_and_skip_symbolic_callbacks() -> Result<(), String> {
    use ferriton_numeric_core::BinaryOp;
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    let variable = owner.new_symbolic_variable(8, "callback_input".into())?;
    let ast = owner.ast_context();
    let node = AstContext::variable(&ast, variable.clone())?;
    let zero = AstContext::bitvector(&ast, 0u8.into(), 8)?;
    let expanded = AstContext::binary(&ast, BinaryOp::Add, &node, &zero)?;
    let observed = Rc::new(Cell::new(0));
    let seen = observed.clone();
    owner.on_register_read(CallbackId(142), move |scope, _| {
        assert!(
            scope
                .lift_to_llvm(Some(&expanded), "scoped", true)?
                .contains("ret i8 %SymVar_0")
        );
        let result = scope
            .simplify_ast_via_llvm(Some(&expanded))?
            .ok_or("missing scoped output")?;
        assert!(result.ptr_eq(&node));
        let expression = scope.new_expression(Some(&expanded), String::new())?;
        assert!(
            scope
                .lift_expression_to_llvm(&expression, "expression", false)?
                .contains("add i8")
        );
        assert!(
            scope
                .simplify_with_backends(Some(&expanded), false, true)?
                .is_some()
        );
        seen.set(seen.get() + 1);
        Ok(())
    });
    let register = owner.register("x0")?;
    owner.read_register(&register, true)?;
    assert_eq!(observed.get(), 1);
    owner.set_concrete_variable_value(&variable, 73u8.into())?;
    assert_eq!(owner.symbolic_variables()?.len(), 1);
    Ok(())
}

#[test]
fn solver_dispatch_wins_when_both_backends_are_selected() -> Result<(), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    let literal = AstContext::bitvector(&owner.ast_context(), 9u8.into(), 8)?;
    let solver = owner.simplify_ast_via_solver(Some(&literal));
    let both = owner.simplify_with_backends(Some(&literal), true, true);
    match (solver, both) {
        (Ok(a), Ok(Some(b))) => assert_eq!(a.evaluate(), b.evaluate()),
        (Err(a), Err(b)) => assert_eq!(a, b),
        _ => return Err("backend precedence changed".into()),
    }
    Ok(())
}
