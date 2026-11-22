//! Differential observer for native ARM TaintEngine copy and assignment.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register, RegisterId, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_observer::{
    AstContext, ExpressionHandle, MemoryAccess, OperandWrapper, SymbolicExpression,
    SymbolicRegistry, TaintEngine,
};
use ferriton_modes_core::{Mode, Modes};
use serde::Serialize;
use serde_json::value::RawValue;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::{Rc, Weak},
};

const BASE: u64 = 0x1000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Copy,
    Assign,
    Cross,
    SelfAssign,
    SourceDestroyed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Graph {
    None,
    Bitvector,
    Aligned,
    Array,
}

struct Request {
    aarch64: bool,
    action: Action,
    graph: Graph,
    seed: u8,
    wrapping: bool,
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    Some(Request {
        aarch64: match string("arch")?.as_str() {
            "arm32" => false,
            "aarch64" => true,
            _ => return None,
        },
        action: match string("action")?.as_str() {
            "copy" => Action::Copy,
            "assign" => Action::Assign,
            "assign-cross" => Action::Cross,
            "self-assign" => Action::SelfAssign,
            "source-destroyed" => Action::SourceDestroyed,
            _ => return None,
        },
        graph: match string("graph")?.as_str() {
            "none" => Graph::None,
            "bitvector" => Graph::Bitvector,
            "aligned" => Graph::Aligned,
            "array" => Graph::Array,
            _ => return None,
        },
        // Python decodes integer -0 as int(0); floats and booleans remain invalid.
        seed: match fields.get("seed")?.get() {
            "0" | "-0" => 0,
            "1" => 1,
            "2" => 2,
            "3" => 3,
            _ => return None,
        },
        wrapping: serde_json::from_str(fields.get("wrapping")?.get()).ok()?,
    })
}

type ExpressionFlag = Option<(u64, bool)>;
type ExpressionWeak = Weak<RefCell<SymbolicExpression>>;

fn expression(value: Option<&ExpressionHandle>) -> ExpressionFlag {
    value.map(|value| (value.id(), value.is_tainted()))
}

#[derive(Serialize)]
struct GraphState {
    bytes: Vec<ExpressionFlag>,
    saved: ExpressionFlag,
    saved_is_current: bool,
    register: ExpressionFlag,
    array: ExpressionFlag,
    aligned: Vec<(u64, u32, (u64, bool))>,
    next: (u64, usize),
    physical: [u64; 2],
}

#[derive(Serialize)]
struct State {
    registers: Vec<u32>,
    memory: Vec<u64>,
    cpu_registers: Option<Vec<(u32, String, &'static str)>>,
    cpu_error: Option<String>,
}

#[derive(Serialize)]
struct Snapshot {
    step: &'static str,
    result: Option<State>,
    source: Option<State>,
    target: Option<State>,
    source_graph: GraphState,
    target_graph: GraphState,
}

// Preserve the exact native JSON field order, including nested snapshots.
#[derive(Serialize)]
#[serde(untagged)]
enum Row {
    Snapshot(Box<Snapshot>),
    Mode {
        step: &'static str,
        queries: [bool; 3],
    },
    Propagation {
        step: &'static str,
        r#return: bool,
    },
}

struct Owner<C> {
    cpu: C,
    parents: [Register; 4],
    alias: Register,
    modes: Rc<RefCell<Modes>>,
    symbolic: SymbolicRegistry,
    taint: Option<TaintEngine>,
    saved: Option<ExpressionHandle>,
    saved_weak: Option<ExpressionWeak>,
}

impl<C: RegisterState + MemoryState> Owner<C> {
    fn new(
        mut cpu: C,
        register: impl Fn(&C, &str) -> Result<Register, String>,
        aarch64: bool,
        graph: Graph,
        source: bool,
    ) -> Result<Self, String> {
        let prefix = if aarch64 { "x" } else { "r" };
        let parents = [
            register(&cpu, &format!("{prefix}0"))?,
            register(&cpu, &format!("{prefix}1"))?,
            register(&cpu, &format!("{prefix}2"))?,
            register(&cpu, &format!("{prefix}3"))?,
        ];
        let alias = register(&cpu, if aarch64 { "w0" } else { "r0" })?;
        let modes = AstContext::default_modes();
        for (mode, flag) in [
            (Mode::AlignedMemory, graph == Graph::Aligned),
            (Mode::MemoryArray, graph == Graph::Array),
            (Mode::TaintThroughPointers, !source),
        ] {
            modes.borrow_mut().set_mode(mode, flag);
        }
        let mut symbolic = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
        let taint = Some(TaintEngine::new(&symbolic));
        cpu.write_concrete_register_value(
            parents[0].get_id(),
            &if source { 0x11223344u64 } else { 0xaabbccdd }.into(),
        )?;
        cpu.write_concrete_memory_value(
            BASE,
            4,
            &if source { 0x44332211u64 } else { 0x88776655 }.into(),
        )?;
        if graph != Graph::None {
            symbolic.symbolize_register(&mut cpu, &parents[0], String::new())?;
            if let Some(expr) = symbolic.symbolic_register(&cpu, &parents[0])? {
                expr.set_tainted(!source);
            }
            symbolic.symbolize_memory(&mut cpu, &MemoryAccess::new(BASE, 4)?, String::new())?;
            for i in 0..4 {
                if let Some(expr) = symbolic.symbolic_memory_byte(BASE + i) {
                    expr.set_tainted(true);
                }
            }
        }
        let saved = symbolic.symbolic_memory_byte(BASE);
        let saved_weak = symbolic.observe_copy().bytes.remove(&BASE);
        Ok(Self {
            cpu,
            parents,
            alias,
            modes,
            symbolic,
            taint,
            saved,
            saved_weak,
        })
    }

    fn graph(&mut self) -> Result<GraphState, String> {
        let snapshot = self.symbolic.observe_copy();
        let current = snapshot.bytes.get(&BASE);
        let saved_is_current = match (&self.saved_weak, current) {
            (Some(saved), Some(current)) => saved.ptr_eq(current),
            (None, None) => true,
            _ => false,
        };
        let weak_flag = |weak: &ExpressionWeak| {
            weak.upgrade().map(|owner| {
                let owner = owner.borrow();
                (owner.id(), owner.is_tainted())
            })
        };
        Ok(GraphState {
            bytes: (0..4)
                .map(|i| expression(self.symbolic.symbolic_memory_byte(BASE + i).as_ref()))
                .collect(),
            saved: expression(self.saved.as_ref()),
            saved_is_current,
            register: expression(
                self.symbolic
                    .symbolic_register(&self.cpu, &self.parents[0])?
                    .as_ref(),
            ),
            array: snapshot.array.as_ref().and_then(weak_flag),
            aligned: snapshot
                .aligned
                .iter()
                .filter_map(|(&address, (size, weak))| {
                    weak_flag(weak).map(|flag| (address, *size, flag))
                })
                .collect(),
            next: snapshot.next,
            physical: [
                self.cpu
                    .read_concrete_register_value(self.parents[0].get_id())?
                    .try_into()
                    .map_err(|_| "Expected scalar register")?,
                self.cpu
                    .read_concrete_memory_value(BASE, 4)?
                    .try_into()
                    .map_err(|_| "Expected scalar memory")?,
            ],
        })
    }
}

fn state<S: RegisterState + MemoryState, T: RegisterState + MemoryState>(
    value: Option<&TaintEngine>,
    source_cpu: bool,
    source: &Owner<S>,
    target: &Owner<T>,
) -> Option<State> {
    let value = value?;
    // All fixture members come from these real metadata objects. Querying both
    // banks also observes copied foreign IDs when CPU enumeration fails.
    let registers = source
        .parents
        .iter()
        .chain(&target.parents)
        .filter(|register| value.is_register_tainted(register))
        .map(|reg| reg.get_parent().0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut memory: Vec<_> = value.tainted_memory().iter().copied().collect();
    memory.sort_unstable();
    let enumerated = if source_cpu {
        value.tainted_registers(&source.cpu)
    } else {
        value.tainted_registers(&target.cpu)
    };
    let (cpu_registers, cpu_error) = match enumerated {
        Ok(mut registers) => {
            registers.sort_unstable_by_key(Register::get_id);
            (
                Some(
                    registers
                        .iter()
                        .map(|reg| {
                            (
                                reg.get_id().0,
                                reg.get_name(),
                                if source_cpu { "source" } else { "target" },
                            )
                        })
                        .collect(),
                ),
                None,
            )
        }
        Err(error) => (None, Some(error)),
    };
    Some(State {
        registers,
        memory,
        cpu_registers,
        cpu_error,
    })
}

fn selected<'a>(
    action: Action,
    copied: &'a mut Option<TaintEngine>,
    source: &'a mut Option<TaintEngine>,
    target: &'a mut Option<TaintEngine>,
) -> Result<&'a mut TaintEngine, String> {
    let value = match action {
        Action::Copy | Action::SourceDestroyed => copied,
        Action::SelfAssign => source,
        Action::Assign | Action::Cross => target,
    };
    value
        .as_mut()
        .ok_or_else(|| "Missing fixture taint owner".into())
}

fn snapshot<S: RegisterState + MemoryState, T: RegisterState + MemoryState>(
    step: &'static str,
    action: Action,
    copied: &Option<TaintEngine>,
    source: &mut Owner<S>,
    target: &mut Owner<T>,
) -> Result<Row, String> {
    let cpu_source = !matches!(action, Action::Assign | Action::Cross);
    let result = if step == "before" {
        None
    } else {
        let result = match action {
            Action::Copy | Action::SourceDestroyed => copied.as_ref(),
            Action::SelfAssign => source.taint.as_ref(),
            Action::Assign | Action::Cross => target.taint.as_ref(),
        };
        state(result, cpu_source, source, target)
    };
    Ok(Row::Snapshot(Box::new(Snapshot {
        step,
        result,
        source: state(source.taint.as_ref(), true, source, target),
        target: state(target.taint.as_ref(), false, source, target),
        source_graph: source.graph()?,
        target_graph: target.graph()?,
    })))
}

fn required(value: &mut Option<TaintEngine>) -> Result<&mut TaintEngine, String> {
    value
        .as_mut()
        .ok_or_else(|| "Missing fixture taint owner".into())
}

fn observe<S: RegisterState + MemoryState, T: RegisterState + MemoryState>(
    request: Request,
    mut source: Owner<S>,
    mut target: Owner<T>,
) -> Result<String, String> {
    let action = request.action;
    let address = if request.wrapping { u64::MAX } else { BASE };
    for i in 0..2 {
        if request.seed & (1 << i) != 0 {
            let reg = if i == 0 {
                &source.alias
            } else {
                &source.parents[i]
            };
            required(&mut source.taint)?.set_register_taint(reg, true);
            required(&mut source.taint)?
                .set_address_taint(address.wrapping_add(2 * i as u64), true);
        }
    }
    required(&mut target.taint)?.set_register_taint(&target.parents[2], true);
    for address in [BASE + 1, 0x4000] {
        required(&mut target.taint)?.set_address_taint(address, true);
    }
    let mut copied = None;
    let mut rows = vec![snapshot(
        "before",
        action,
        &copied,
        &mut source,
        &mut target,
    )?];
    match action {
        Action::Copy | Action::SourceDestroyed => {
            copied = Some(required(&mut source.taint)?.clone())
        }
        Action::SelfAssign => {
            let saved = required(&mut source.taint)?.clone();
            required(&mut source.taint)?.assign_from(&saved);
        }
        Action::Assign | Action::Cross => {
            required(&mut target.taint)?.assign_from(required(&mut source.taint)?)
        }
    }
    if action == Action::SourceDestroyed {
        source.taint = None;
    }
    rows.push(snapshot(
        "after_copy",
        action,
        &copied,
        &mut source,
        &mut target,
    )?);
    let result = selected(action, &mut copied, &mut source.taint, &mut target.taint)?;
    result.set_register_taint(&source.alias, true);
    let mut pointer = MemoryAccess::new(0x9000, 1)?;
    *pointer.base_mut() = source.alias.clone();
    let first = result.is_memory_tainted(&pointer);
    source
        .modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    let second = result.is_memory_tainted(&pointer);
    source
        .modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, false);
    target
        .modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    rows.push(Row::Mode {
        step: "mode_alias",
        queries: [first, second, result.is_memory_tainted(&pointer)],
    });
    result.set_address_taint(address, false);
    result.set_address_taint(0x5000, true);
    if action != Action::SelfAssign
        && let Some(taint) = &mut source.taint
    {
        taint.set_register_taint(&source.parents[3], true);
        taint.set_address_taint(0x6000, true);
    }
    rows.push(snapshot(
        "independent_sets",
        action,
        &copied,
        &mut source,
        &mut target,
    )?);
    let destination = OperandWrapper::from_memory(&MemoryAccess::new(BASE, 4)?);
    let immediate = OperandWrapper::from_immediate(&Immediate::new(7, 1)?);
    let flag = selected(action, &mut copied, &mut source.taint, &mut target.taint)?.taint_union(
        &source.symbolic,
        &destination,
        &immediate,
    )?;
    rows.push(Row::Propagation {
        step: "propagate_source_registry",
        r#return: flag,
    });
    rows.push(snapshot(
        "after_propagation",
        action,
        &copied,
        &mut source,
        &mut target,
    )?);
    if request.graph != Graph::None {
        source
            .symbolic
            .symbolize_memory_area(&mut source.cpu, BASE, 1)?;
        if let Some(expr) = source.symbolic.symbolic_memory_byte(BASE) {
            expr.set_tainted(true);
        }
        rows.push(snapshot(
            "replaced_source_owner",
            action,
            &copied,
            &mut source,
            &mut target,
        )?);
        let flag = selected(action, &mut copied, &mut source.taint, &mut target.taint)?
            .taint_union(&source.symbolic, &destination, &immediate)?;
        rows.push(Row::Propagation {
            step: "propagate_replaced_registry",
            r#return: flag,
        });
        rows.push(snapshot(
            "after_replacement_propagation",
            action,
            &copied,
            &mut source,
            &mut target,
        )?);
    }
    serde_json::to_string(&rows).map_err(|error| error.to_string())
}

fn aarch64(graph: Graph, source: bool) -> Result<Owner<Aarch64Cpu>, String> {
    Owner::new(
        Aarch64Cpu::new(),
        |cpu, name| Register::from_cpu(cpu, RegisterId(cpu.register(name)?.id())),
        true,
        graph,
        source,
    )
}

fn arm32(graph: Graph, source: bool) -> Result<Owner<Arm32Cpu>, String> {
    Owner::new(
        Arm32Cpu::new(),
        |cpu, name| Register::from_cpu(cpu, RegisterId(cpu.register(name)?.id())),
        false,
        graph,
        source,
    )
}

pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let graph = request.graph;
    let result = match (request.aarch64, request.action == Action::Cross) {
        (true, false) => observe(request, aarch64(graph, true)?, aarch64(graph, false)?),
        (true, true) => observe(request, aarch64(graph, true)?, arm32(graph, false)?),
        (false, false) => observe(request, arm32(graph, true)?, arm32(graph, false)?),
        (false, true) => observe(request, arm32(graph, true)?, aarch64(graph, false)?),
    };
    result.or_else(|error| {
        serde_json::to_string(&NativeError {
            native_error: error,
        })
        .map_err(|error| error.to_string())
    })
}

#[derive(Serialize)]
struct NativeError {
    native_error: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_preserves_integer_negative_zero_and_rejects_other_numeric_types() {
        let input =
            r#"{"arch":"arm32","action":"copy","graph":"none","seed":TOKEN,"wrapping":false}"#;
        assert_eq!(
            parse(&input.replace("TOKEN", "-0")).map(|r| r.seed),
            Some(0)
        );
        for token in ["0.0", "-0.0", "true", "4", "-1", "null"] {
            assert!(parse(&input.replace("TOKEN", token)).is_none());
        }
    }

    #[test]
    fn cross_architecture_assignment_preserves_receiving_cpu_error() {
        let output = scenario(r#"{"arch":"aarch64","action":"assign-cross","graph":"array","seed":3,"wrapping":true}"#.into()).unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_str(&output).unwrap();
        assert_eq!(
            rows[1]["result"]["cpu_error"],
            "Arm32Cpu::getRegister(): Invalid register for this architecture."
        );
        assert_eq!(rows[2]["queries"], serde_json::json!([false, true, false]));
        assert_eq!(rows[8]["source_graph"]["bytes"][0][1], false);
        assert_eq!(rows[8]["target_graph"]["bytes"][0][1], true);
    }
}
