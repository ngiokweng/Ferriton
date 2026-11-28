//! Direct Rust SDK caller, separate from JSON scenario parsing and Python bindings.

use ferriton_ast_foundation_core::{AstContext, NodeHandle, SymbolicRegistry};
use ferriton_numeric_core::BinaryOp;
use ferriton_solver_core::Z3Solver;
use ferriton_symbolic_variable_core::VariableKind;
use std::{hint::black_box, time::Instant};

fn main() -> Result<(), String> {
    let mut roots = Vec::<NodeHandle>::new();
    // Retain registries and contexts so this is a warmed consumer, not a fixture
    // repeatedly allocating an entire emulation Context for one simplify call.
    let mut registries = Vec::new();
    for width in [8, 65, 512] {
        let modes = AstContext::default_modes();
        let context = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, context.clone());
        let variable = registry.new_variable(VariableKind::Undefined, 0, width, "input".into())?;
        let input = AstContext::variable(&context, variable.clone())?;
        registry.set_concrete_variable_value(&variable, 42u8.into())?;
        let zero = AstContext::bitvector(&context, 0u8.into(), width)?;
        roots.push(AstContext::binary(&context, BinaryOp::Add, &input, &zero)?);
        registries.push(registry);
    }
    let solver = Z3Solver::default();
    for root in &roots {
        let simplified = solver.simplify(Some(root))?;
        if simplified.evaluate() != 42u8.into() || !simplified.is_symbolized() {
            return Err("Simplification changed the caller's value or symbolic owner".into());
        }
    }
    let mut samples = Vec::new();
    let mut calls = Vec::new();
    for _ in 0..5 {
        let begin = Instant::now();
        let mut count = 0u64;
        loop {
            for root in &roots {
                black_box(solver.simplify(Some(black_box(root)))?);
            }
            count += roots.len() as u64;
            if begin.elapsed().as_millis() >= 100 {
                break;
            }
        }
        samples.push(begin.elapsed().as_nanos() as f64 / count as f64);
        calls.push(count);
    }
    let mut ordered = samples.clone();
    ordered.sort_by(f64::total_cmp);
    println!(
        "{}",
        serde_json::json!({
            "passed": true,
            "workload": "warmed-symbolic-simplify-direct-rust-sdk",
            "widths": [8, 65, 512],
            "bridge_included": false,
            "samples_ns_per_call": samples,
            "calls_per_sample": calls,
            "median_ns_per_call": ordered[ordered.len() / 2],
        })
    );
    Ok(())
}
