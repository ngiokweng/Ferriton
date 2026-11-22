//! Differential adapter for ARM symbolic register expression removal.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{Register, RegisterId, RegisterSource, RegisterState};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, NodeHandle, SymbolicRegistry, print_node,
};
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
enum Case {
    Single,
    Replacement,
    Changed,
    Volatile,
    Repeat,
    Subregister,
    Foreign,
}

impl Case {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "single-register" => Self::Single,
            "replacement-owner" => Self::Replacement,
            "changed-origin" => Self::Changed,
            "unassigned-volatile" => Self::Volatile,
            "repeat-removal" => Self::Repeat,
            "subregister-view" => Self::Subregister,
            "foreign-engine-owner" => Self::Foreign,
            _ => return None,
        })
    }
}

fn number(value: &BigUint) -> Result<u64, String> {
    value
        .to_u64()
        .ok_or_else(|| "Expected a scalar value".into())
}

type Ast = (u32, u32, u64, bool, String);

#[derive(Serialize)]
struct Row {
    step: &'static str,
    target: u64,
    lookup: Value,
    current: Option<u64>,
    concrete: u64,
    ids: Vec<u64>,
    current_ast: Ast,
    retained_ast: Ast,
}

fn ast(node: &NodeHandle) -> Result<Ast, String> {
    Ok((
        node.node_type() as u32,
        node.bitvector_size(),
        number(&node.evaluate())?,
        node.is_symbolized(),
        print_node(node)?,
    ))
}

fn row<C: RegisterState>(
    engine: &mut SymbolicRegistry,
    cpu: &mut C,
    step: &'static str,
    target: &ExpressionHandle,
    register: &Register,
    concrete_register: &Register,
    retained: &NodeHandle,
) -> Result<Row, String> {
    let lookup = match engine.expression(target.id()) {
        Ok(expr) => json!(expr.id()),
        Err(error) => json!(error),
    };
    let current = engine
        .symbolic_register(cpu, register)?
        .map(|expr| expr.id());
    let mut ids = engine.expressions().into_keys().collect::<Vec<_>>();
    ids.sort_unstable();
    Ok(Row {
        step,
        target: target.id(),
        lookup,
        current,
        concrete: number(&cpu.read_concrete_register_value(concrete_register.get_id())?)?,
        ids,
        current_ast: ast(&engine.register_ast(cpu, register)?)?,
        retained_ast: ast(retained)?,
    })
}

fn remove(engine: &mut SymbolicRegistry, cpu: &impl RegisterState, expression: &ExpressionHandle) {
    if expression.is_register() {
        engine.remove_register_expression(cpu, expression);
    } else {
        let _ = engine.remove_volatile(expression);
    }
}

fn observe<C: RegisterState>(
    mut cpu: C,
    case: Case,
    parent: Register,
    other: Register,
    view: Register,
    initial: u64,
) -> Result<String, String> {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut engine = SymbolicRegistry::new(modes, context.clone());
    cpu.write_concrete_register_value(parent.get_id(), &BigUint::from(initial))?;
    cpu.write_concrete_register_value(other.get_id(), &BigUint::from(0x99u8))?;
    let target = if matches!(case, Case::Volatile) {
        let node = AstContext::bitvector(&context, BigUint::from(7u8), parent.get_bit_size())?;
        engine.new_expression(Some(&node), 2, "unassigned volatile".into())?
    } else {
        engine.symbolize_register(&mut cpu, &view, "register-removal".into())?;
        engine
            .symbolic_register(&cpu, &parent)?
            .ok_or("Missing symbolic register expression")?
    };
    let retained = engine.register_ast(&mut cpu, &view)?;
    let mut rows = vec![row(
        &mut engine,
        &mut cpu,
        "before",
        &target,
        &parent,
        &parent,
        &retained,
    )?];

    let replacement = if matches!(case, Case::Replacement) {
        let root = AstContext::bitvector(
            &context,
            BigUint::from(0xaabb_ccddu32),
            parent.get_bit_size(),
        )?;
        let expr = engine.new_expression(Some(&root), 2, "replacement".into())?;
        if let Some(value) = engine.assign_register_expression(&mut cpu, &expr, &parent)? {
            cpu.write_concrete_register_value(parent.get_id(), &value)?;
        }
        rows.push(row(
            &mut engine,
            &mut cpu,
            "replacement",
            &expr,
            &parent,
            &parent,
            &retained,
        )?);
        Some(expr)
    } else {
        None
    };
    if matches!(case, Case::Changed) {
        target.set_origin_register(&other);
    }
    let foreign_target = if matches!(case, Case::Foreign) {
        let modes = AstContext::default_modes();
        let mut foreign = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes));
        foreign.symbolize_register(&mut cpu, &other, "foreign-owner".into())?;
        Some(
            foreign
                .symbolic_register(&cpu, &other)?
                .ok_or("Missing foreign expression")?,
        )
    } else {
        None
    };
    let removal_target = foreign_target.as_ref().unwrap_or(&target).clone();
    remove(&mut engine, &cpu, &removal_target);
    let register = if matches!(case, Case::Single | Case::Subregister) {
        &view
    } else {
        &parent
    };
    rows.push(row(
        &mut engine,
        &mut cpu,
        "after",
        &removal_target,
        register,
        &parent,
        &retained,
    )?);
    if let Some(expr) = replacement {
        rows.push(row(
            &mut engine,
            &mut cpu,
            "replacement_lookup",
            &expr,
            &parent,
            &parent,
            &retained,
        )?);
    }
    if matches!(case, Case::Changed) {
        rows.push(row(
            &mut engine,
            &mut cpu,
            "other_register",
            &target,
            &other,
            &parent,
            &retained,
        )?);
    }
    if let Some(expr) = foreign_target {
        rows.push(row(
            &mut engine,
            &mut cpu,
            "foreign_origin",
            &expr,
            &other,
            &parent,
            &retained,
        )?);
    }
    if matches!(case, Case::Repeat) {
        remove(&mut engine, &cpu, &target);
        rows.push(row(
            &mut engine,
            &mut cpu,
            "repeat",
            &target,
            &parent,
            &parent,
            &retained,
        )?);
    }
    serde_json::to_string(&rows).map_err(|error| error.to_string())
}

fn register(cpu: &impl RegisterSource, id: RegisterId) -> Result<Register, String> {
    Register::from_cpu(cpu, id)
}

fn parameters(request: &str) -> Option<(String, Case)> {
    let Value::Object(fields) = serde_json::from_str(request).ok()? else {
        return None;
    };
    if fields.len() != 2 {
        return None;
    }
    let arch = fields.get("arch")?.as_str()?.to_owned();
    let case = Case::parse(fields.get("fixture")?.as_str()?)?;
    (arch != "arm32" || !matches!(case, Case::Subregister)).then_some((arch, case))
}

pub fn scenario(request: String) -> Result<String, String> {
    let Some((arch, case)) = parameters(&request) else {
        return Ok("\"invalid request\"".into());
    };
    if arch == "arm32" {
        let cpu = Arm32Cpu::new();
        let parent = register(&cpu, RegisterId(cpu.register("r0")?.id()))?;
        let other = register(&cpu, RegisterId(cpu.register("r1")?.id()))?;
        return observe(
            cpu,
            case,
            parent.clone(),
            other,
            parent.clone(),
            0x1122_3344,
        );
    }
    if arch == "aarch64" {
        let cpu = Aarch64Cpu::new();
        let parent = register(&cpu, RegisterId(cpu.register("x0")?.id()))?;
        let other = register(&cpu, RegisterId(cpu.register("x1")?.id()))?;
        let view = if matches!(case, Case::Subregister) {
            register(&cpu, RegisterId(cpu.register("w0")?.id()))?
        } else {
            parent.clone()
        };
        return observe(cpu, case, parent, other, view, 0x1122_3344_5566_7788);
    }
    Ok("\"invalid request\"".into())
}
