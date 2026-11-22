//! Differential adapter for ARM symbolic memory expression removal.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, MemoryAccess, NodeHandle, SymbolicRegistry, print_node,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt};
use serde::Serialize;

#[derive(Clone, Copy)]
enum Case {
    Single,
    Stale,
    Aligned,
    Array,
    AlignedInArray,
    ChangedOrigin,
}

impl Case {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "single-byte" => Self::Single,
            "stale-owner" => Self::Stale,
            "aligned-owner" => Self::Aligned,
            "array-owners" => Self::Array,
            "aligned-owner-in-array-mode" => Self::AlignedInArray,
            "changed-origin" => Self::ChangedOrigin,
            _ => return None,
        })
    }
}

type AstObservation = (u32, u64, bool, String);

#[derive(Serialize)]
#[serde(untagged)]
enum Lookup {
    Found(u64),
    Missing(String),
}

#[derive(Serialize)]
struct Row {
    step: &'static str,
    target: u64,
    lookup: Lookup,
    byte_ids: [Option<u64>; 2],
    byte_symbolized: bool,
    concrete: u64,
    read: AstObservation,
    retained: AstObservation,
    same_aligned_ast: bool,
}

fn numeric(value: &BigUint) -> Result<u64, String> {
    value
        .to_u64()
        .ok_or_else(|| "Expected a scalar value".into())
}

fn ast_observation(node: &NodeHandle) -> Result<AstObservation, String> {
    Ok((
        node.node_type() as u32,
        numeric(&node.evaluate())?,
        node.is_symbolized(),
        print_node(node)?,
    ))
}

fn observe<C: MemoryState>(mut cpu: C, case: Case, base: u64) -> Result<String, String> {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(
        Mode::AlignedMemory,
        matches!(case, Case::Aligned | Case::AlignedInArray),
    );
    modes
        .borrow_mut()
        .set_mode(Mode::MemoryArray, matches!(case, Case::Array));
    let mut engine = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
    let region = MemoryAccess::new(base, 2)?;
    let first = MemoryAccess::new(base, 1)?;
    let next = base.wrapping_add(1);
    cpu.write_concrete_memory_value(base, 2, &BigUint::from(0x2211u16))?;
    let _variable = engine.symbolize_memory(&mut cpu, &region, String::new())?;
    let retained = engine.memory_ast(&cpu, &region)?;
    let target = if matches!(case, Case::Aligned) {
        engine.expressions().into_values().find(|expr| {
            expr.comment() == "Aligned optimization"
                && expr.root().is_ok_and(|root| root.ptr_eq(&retained))
        })
    } else {
        engine.symbolic_memory_byte(base)
    }
    .ok_or("Missing target expression")?;
    let previous = engine
        .symbolic_memory_byte(next)
        .ok_or("Missing previous byte")?;
    cpu.write_concrete_memory_value(base, 2, &BigUint::from(0x4433u16))?;

    let mut rows = Vec::new();
    let mut sample = |step, engine: &mut SymbolicRegistry, cpu: &C, target: &ExpressionHandle| {
        let lookup = match engine.expression(target.id()) {
            Ok(expression) => Lookup::Found(expression.id()),
            Err(error) => Lookup::Missing(error),
        };
        let byte_ids =
            [base, next].map(|address| engine.symbolic_memory_byte(address).map(|expr| expr.id()));
        let current = engine.memory_ast(cpu, &region)?;
        rows.push(Row {
            step,
            target: target.id(),
            lookup,
            byte_ids,
            byte_symbolized: engine.is_memory_symbolized(&region),
            concrete: numeric(&cpu.read_concrete_memory_value(base, 2)?)?,
            read: ast_observation(&current)?,
            retained: ast_observation(&retained)?,
            same_aligned_ast: current.ptr_eq(&retained),
        });
        Ok::<_, String>(())
    };
    sample("before", &mut engine, &cpu, &target)?;

    if matches!(case, Case::ChangedOrigin) {
        target.set_origin_memory(&MemoryAccess::new(next, 1)?);
    }
    let replacement = if matches!(case, Case::Stale) {
        engine.symbolize_memory(&mut cpu, &first, String::new())?;
        let expr = engine
            .symbolic_memory_byte(base)
            .ok_or("Missing replacement byte")?;
        sample("replacement", &mut engine, &cpu, &expr)?;
        Some(expr)
    } else {
        None
    };
    if matches!(case, Case::AlignedInArray) {
        modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    }
    engine.remove_memory_expression(&target);
    if matches!(case, Case::AlignedInArray) {
        modes.borrow_mut().set_mode(Mode::MemoryArray, false);
    }
    sample("after", &mut engine, &cpu, &target)?;

    match case {
        Case::Single => {
            engine.symbolize_memory(&mut cpu, &first, String::new())?;
            sample("replacement", &mut engine, &cpu, &target)?;
            engine.remove_memory_expression(&target);
            sample("repeat", &mut engine, &cpu, &target)?;
        }
        Case::Stale => sample(
            "replacement_lookup",
            &mut engine,
            &cpu,
            &replacement.ok_or("Missing replacement byte")?,
        )?,
        Case::Aligned => sample("covered_byte_lookup", &mut engine, &cpu, &previous)?,
        Case::Array => {
            engine.remove_memory_expression(&previous);
            sample("after_previous", &mut engine, &cpu, &previous)?;
            engine.concretize_memory(&cpu, &first)?;
            sample("explicit_concretization", &mut engine, &cpu, &target)?;
        }
        Case::AlignedInArray => {}
        Case::ChangedOrigin => sample("erased_byte_lookup", &mut engine, &cpu, &previous)?,
    }
    serde_json::to_string(&rows).map_err(|err| err.to_string())
}

fn parameters(request: &str) -> Option<(String, Case, u64)> {
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (request,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != 3 {
            return None;
        }
        let arch = fields.get_item("arch").ok()??.extract().ok()?;
        let name: String = fields.get_item("fixture").ok()??.extract().ok()?;
        let case = Case::parse(&name)?;
        let address = fields.get_item("base").ok()??;
        let base = address.cast_exact::<PyInt>().ok()?.extract::<u64>().ok()?;
        if matches!(case, Case::Array | Case::AlignedInArray) && base >= u64::from(u32::MAX) {
            return None;
        }
        Some((arch, case, base))
    })
}

pub fn scenario(request: String) -> Result<String, String> {
    match parameters(&request) {
        Some((arch, case, base)) if arch == "arm32" => observe(Arm32Cpu::new(), case, base),
        Some((arch, case, base)) if arch == "aarch64" => observe(Aarch64Cpu::new(), case, base),
        _ => Ok("\"invalid request\"".into()),
    }
}
