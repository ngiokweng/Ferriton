//! Missing safe-binding operation required to match the native C++ context printer.

/// Select C++ Z3's default sharing/SMT-LIB2 policy without altering formulas.
#[expect(unsafe_code, reason = "z3 0.25 has no safe AST print-mode setter")]
pub(crate) fn native_printing(context: &z3::Context) {
    // SAFETY: the safe Context owns this live, thread-confined Z3 handle for the
    // whole call. Z3_set_ast_print_mode retains no pointer or borrowed data.
    unsafe {
        z3_sys::Z3_set_ast_print_mode(
            context.get_z3_context(),
            z3_sys::AstPrintMode::Smtlib2Compliant,
        )
    };
}
