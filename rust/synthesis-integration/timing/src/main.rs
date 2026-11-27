//! Observe live result milliseconds independently from deterministic semantic recordings.
#![forbid(unsafe_code)]

use ferriton_ast_foundation_core::{AstContext, SymbolicRegistry};
use ferriton_numeric_core::UnaryOp;
use ferriton_symbolic_variable_core::VariableKind;
use ferriton_synthesis_core::{Synthesizer, oracle_tables};
use std::{sync::Arc, time::Instant};

/// Check a public quantified caller's reported time against its enclosing clock interval.
fn main() -> Result<(), String> {
    let tables = oracle_tables();
    let other = std::thread::spawn(oracle_tables)
        .join()
        .map_err(|_| "Oracle-sharing observer thread failed")?;
    assert!(Arc::ptr_eq(&tables, &other));
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let variable = registry.new_variable(VariableKind::Undefined, 0, 64, "x".into())?;
    let x = AstContext::variable(&ast, variable)?;
    let input = AstContext::unary(
        &ast,
        UnaryOp::Neg,
        &AstContext::unary(&ast, UnaryOp::Not, &x)?,
    )?;
    let mut observed = Vec::new();
    for _ in 0..9 {
        let start = Instant::now();
        let result = Synthesizer::new(&mut registry).synthesize_with(&input, true, false, false)?;
        let outer = start.elapsed().as_micros();
        assert!(result.successful());
        assert!(result.time() as u128 * 1000 <= outer);
        observed.push((result.time(), outer));
    }
    assert!(observed.iter().any(|(ms, _)| *ms > 0));
    println!("{{\"process_global_tables_shared\":true,\"samples\":[");
    for (index, (ms, outer)) in observed.iter().enumerate() {
        println!(
            "{}{{\"reported_ms\":{ms},\"enclosing_us\":{outer}}}",
            if index == 0 { "" } else { "," }
        );
    }
    println!("]}}");
    Ok(())
}
