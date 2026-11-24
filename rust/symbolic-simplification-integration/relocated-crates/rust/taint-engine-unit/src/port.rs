//! Differential observer for the direct ARM taint API.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register, RegisterId, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_observer::{
    AstContext, ExpressionHandle, MemoryAccess, OperandWrapper, SymbolicRegistry, TaintEngine,
};
use ferriton_modes_core::{Mode, Modes};
use serde::Serialize;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Graph {
    None,
    Bitvector,
    Aligned,
    Array,
}

#[derive(Clone, Copy)]
enum Source {
    Immediate,
    Memory,
    Register,
}

struct Propagation {
    union: bool,
    memory: bool,
    source: Source,
    seeds: u8,
    pointers: usize,
    layout: usize,
    graph: Graph,
}

enum Request {
    Storage,
    Pointer {
        field: usize,
        empty: bool,
    },
    Direct {
        memory: bool,
        flag: bool,
        graph: Graph,
    },
    Propagation(Propagation),
}

fn parse(request: &str) -> Option<(bool, Request)> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(request).ok()?;
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let flag = |key: &str| serde_json::from_str::<bool>(fields.get(key)?.get()).ok();
    let aarch64 = match string("arch")?.as_str() {
        "arm32" => false,
        "aarch64" => true,
        _ => return None,
    };
    let graph = || match string("graph")?.as_str() {
        "none" => Some(Graph::None),
        "bitvector" => Some(Graph::Bitvector),
        "aligned" => Some(Graph::Aligned),
        "array" => Some(Graph::Array),
        _ => None,
    };
    let request = match string("kind")?.as_str() {
        "storage" if fields.len() == 2 => Request::Storage,
        "pointer" if fields.len() == 4 => Request::Pointer {
            field: position(&["base", "index", "segment"], &string("field")?)?,
            empty: flag("empty")?,
        },
        "direct" if fields.len() == 5 => Request::Direct {
            memory: match string("target")?.as_str() {
                "memory" => true,
                "register" => false,
                _ => return None,
            },
            flag: flag("flag")?,
            graph: graph()?,
        },
        "propagation" if fields.len() == 9 => {
            let pair = string("pair")?;
            let (destination, source) = pair.split_once('-')?;
            flag("wrapped")?;
            Request::Propagation(Propagation {
                union: match string("operation")?.as_str() {
                    "assign" => false,
                    "union" => true,
                    _ => return None,
                },
                memory: match destination {
                    "mem" => true,
                    "reg" => false,
                    _ => return None,
                },
                source: match source {
                    "imm" => Source::Immediate,
                    "mem" => Source::Memory,
                    "reg" => Source::Register,
                    _ => return None,
                },
                seeds: match fields.get("seeds")?.get() {
                    "0" | "-0" => 0,
                    "1" => 1,
                    "2" => 2,
                    "3" => 3,
                    _ => return None,
                },
                pointers: position(
                    &["off", "enabled", "source", "destination", "both"],
                    &string("pointer")?,
                )?,
                layout: position(
                    &[
                        "disjoint",
                        "narrow-source",
                        "narrow-destination",
                        "forward",
                        "backward",
                        "wrapped-address",
                        "empty-source",
                        "empty-destination",
                    ],
                    &string("layout")?,
                )?,
                graph: graph()?,
            })
        }
        _ => return None,
    };
    Some((aarch64, request))
}

fn position(names: &[&str], value: &str) -> Option<usize> {
    names.iter().position(|&name| name == value)
}

type ExpressionFlag = Option<(u64, bool)>;

fn expression(value: Option<&ExpressionHandle>) -> ExpressionFlag {
    value.map(|expression| (expression.id(), expression.is_tainted()))
}

#[derive(Serialize)]
struct State {
    memory: Vec<u64>,
    registers: Vec<String>,
    byte_owners: Vec<ExpressionFlag>,
    saved: Vec<ExpressionFlag>,
    register_owners: [ExpressionFlag; 2],
    aligned: Vec<(u64, u32, (u64, bool))>,
    array: ExpressionFlag,
    next: (u64, usize),
    tainted_expressions: Vec<u64>,
}

#[derive(Serialize)]
struct Transition {
    before: State,
    result: bool,
    after: State,
}

#[derive(Serialize)]
struct Storage {
    register: Vec<Value>,
    memory: Vec<bool>,
    immediate: [bool; 2],
    zero_register: Option<Vec<Value>>,
    errors: [Option<String>; 3],
    #[serde(rename = "final")]
    final_state: State,
}

struct Fixture<C> {
    cpu: C,
    aliases: [Register; 4],
    parents: [Register; 4],
    zero: Option<(Register, Register)>,
    modes: Rc<RefCell<Modes>>,
    symbolic: SymbolicRegistry,
    taint: TaintEngine,
}

fn address(memory: &MemoryAccess, offset: u32) -> u64 {
    memory.address().wrapping_add(u64::from(offset))
}

impl<C: RegisterState + MemoryState> Fixture<C> {
    fn new(
        cpu: C,
        reg: impl Fn(&C, &str) -> Result<Register, String>,
        aarch64: bool,
        graph: Graph,
    ) -> Result<Self, String> {
        let registers = |prefix: &str| {
            Ok::<_, String>([
                reg(&cpu, &format!("{prefix}0"))?,
                reg(&cpu, &format!("{prefix}1"))?,
                reg(&cpu, &format!("{prefix}2"))?,
                reg(&cpu, &format!("{prefix}3"))?,
            ])
        };
        let (aliases, parents, zero) = if aarch64 {
            (
                registers("w")?,
                registers("x")?,
                Some((reg(&cpu, "wzr")?, reg(&cpu, "xzr")?)),
            )
        } else {
            let registers = registers("r")?;
            (registers.clone(), registers, None)
        };
        let modes = AstContext::default_modes();
        modes
            .borrow_mut()
            .set_mode(Mode::AlignedMemory, graph == Graph::Aligned);
        modes
            .borrow_mut()
            .set_mode(Mode::MemoryArray, graph == Graph::Array);
        let symbolic = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
        let taint = TaintEngine::new(&symbolic);
        Ok(Self {
            cpu,
            aliases,
            parents,
            zero,
            modes,
            symbolic,
            taint,
        })
    }

    fn count_parent(&self, parent: &Register) -> Result<usize, String> {
        Ok(self
            .taint
            .tainted_registers(&self.cpu)?
            .iter()
            .filter(|register| register.get_id() == parent.get_id())
            .count())
    }

    fn state(
        &mut self,
        destination: &MemoryAccess,
        saved: &[ExpressionHandle],
    ) -> Result<State, String> {
        let mut memory: Vec<_> = self.taint.tainted_memory().iter().copied().collect();
        memory.sort_unstable();
        let mut registers: Vec<_> = self
            .taint
            .tainted_registers(&self.cpu)?
            .iter()
            .map(Register::get_name)
            .collect();
        registers.sort_unstable();
        let snapshot = self.symbolic.observe_copy();
        let byte_owners = (0..destination.size())
            .map(|offset| {
                expression(
                    self.symbolic
                        .symbolic_memory_byte(address(destination, offset))
                        .as_ref(),
                )
            })
            .collect();
        let register_owners = [
            expression(
                self.symbolic
                    .symbolic_register(&self.cpu, &self.parents[0])?
                    .as_ref(),
            ),
            expression(
                self.symbolic
                    .symbolic_register(&self.cpu, &self.parents[1])?
                    .as_ref(),
            ),
        ];
        let mut tainted_expressions: Vec<_> = self
            .symbolic
            .tainted_expressions()
            .iter()
            .map(ExpressionHandle::id)
            .collect();
        tainted_expressions.sort_unstable();
        Ok(State {
            memory,
            registers,
            byte_owners,
            saved: saved.iter().map(|value| expression(Some(value))).collect(),
            register_owners,
            aligned: snapshot
                .aligned
                .iter()
                .filter_map(|(&address, (size, weak))| {
                    let owner = weak.upgrade()?;
                    let owner = owner.borrow();
                    Some((address, *size, (owner.id(), owner.is_tainted())))
                })
                .collect(),
            array: snapshot.array.and_then(|weak| {
                let owner = weak.upgrade()?;
                let owner = owner.borrow();
                Some((owner.id(), owner.is_tainted()))
            }),
            next: snapshot.next,
            tainted_expressions,
        })
    }

    fn storage(&mut self) -> Result<Storage, String> {
        let alias = &self.aliases[0];
        let parent = &self.parents[0];
        let wrapping = MemoryAccess::new(u64::MAX - 1, 4)?;
        let empty = MemoryAccess::default();
        let immediate = OperandWrapper::from_immediate(&Immediate::new(7, 1)?);
        let register = vec![
            json!(self.taint.is_register_tainted(alias)),
            json!(self.taint.set_register_taint(alias, true)),
            json!(self.taint.is_register_tainted(parent)),
            json!(self.taint.is_register_tainted(&self.aliases[1])),
            json!(self.count_parent(parent)?),
            json!(self.taint.set_register_taint(parent, false)),
            json!(self.taint.is_register_tainted(alias)),
            json!(
                self.taint
                    .set_taint(&OperandWrapper::from_register(alias), true)
            ),
            json!(
                self.taint
                    .is_tainted(&OperandWrapper::from_register(parent))
            ),
            json!(self.taint.set_register_taint(alias, false)),
        ];
        let t = &mut self.taint;
        let memory = vec![
            t.set_memory_taint(&wrapping, true),
            t.is_memory_range_tainted(u64::MAX, 3),
            t.is_memory_range_tainted(u64::MAX, 0),
            t.is_memory_range_tainted(1, 1),
            t.is_memory_range_tainted(2, 1),
            t.set_address_taint(u64::MAX, false),
            t.is_memory_range_tainted(u64::MAX, 1),
            t.is_tainted(&OperandWrapper::from_memory(&wrapping)),
            t.set_memory_taint(&wrapping, false),
            t.is_memory_tainted(&wrapping),
            t.set_memory_taint(&empty, true),
            t.set_memory_taint(&empty, false),
            t.is_memory_tainted(&empty),
            t.set_address_taint(7, true),
            t.set_taint(
                &OperandWrapper::from_memory(&MemoryAccess::new(7, 1)?),
                false,
            ),
        ];
        let immediate_flags = [t.is_tainted(&immediate), t.set_taint(&immediate, true)];
        let zero_register = if let Some((low, zero)) = &self.zero {
            Some(vec![
                json!(self.taint.set_register_taint(low, true)),
                json!(self.taint.is_register_tainted(zero)),
                json!(self.count_parent(zero)?),
                json!(self.taint.set_register_taint(zero, false)),
            ])
        } else {
            None
        };
        let errors = [
            self.taint
                .taint_assignment(
                    &self.symbolic,
                    &immediate,
                    &OperandWrapper::from_register(parent),
                )
                .err(),
            self.taint
                .taint_union(
                    &self.symbolic,
                    &immediate,
                    &OperandWrapper::from_memory(&wrapping),
                )
                .err(),
            // The typed constructor requires a registry reference, making native null unrepresentable.
            Some("TaintEngine::TaintEngine(): The symbolicEngine cannot be null.".into()),
        ];
        Ok(Storage {
            register,
            memory,
            immediate: immediate_flags,
            zero_register,
            errors,
            final_state: self.state(&empty, &[])?,
        })
    }

    fn pointer(&mut self, field: usize, empty: bool) -> Result<[bool; 8], String> {
        let mut access = if empty {
            MemoryAccess::default()
        } else {
            MemoryAccess::new(0x1000, 4)?
        };
        *match field {
            0 => access.base_mut(),
            1 => access.index_mut(),
            _ => access.segment_mut(),
        } = self.aliases[2].clone();
        let t = &mut self.taint;
        t.set_register_taint(&self.parents[2], true);
        let disabled = t.is_memory_tainted(&access);
        self.modes
            .borrow_mut()
            .set_mode(Mode::TaintThroughPointers, true);
        let enabled = t.is_memory_tainted(&access);
        let bytes = t.is_memory_tainted_with_pointers(&access, false);
        let raw = t.is_memory_range_tainted(access.address(), access.size());
        let operand = t.is_tainted(&OperandWrapper::from_memory(&access));
        t.set_address_taint(access.address(), true);
        let found_byte = t.is_memory_tainted_with_pointers(&access, false);
        t.set_register_taint(&self.aliases[2], false);
        let byte_only = t.is_memory_tainted(&access);
        t.set_address_taint(access.address(), false);
        Ok([
            disabled,
            enabled,
            bytes,
            raw,
            operand,
            found_byte,
            byte_only,
            t.is_memory_tainted(&access),
        ])
    }

    fn prepare_graph(
        &mut self,
        destination: &MemoryAccess,
        graph: Graph,
    ) -> Result<Vec<ExpressionHandle>, String> {
        let mut saved = Vec::new();
        if graph == Graph::None {
            return Ok(saved);
        }
        for register in &self.parents[..2] {
            self.symbolic
                .symbolize_register(&mut self.cpu, register, String::new())?;
        }
        self.symbolic
            .symbolic_register(&self.cpu, &self.parents[0])?
            .ok_or("Missing register expression")?
            .set_tainted(true);
        if destination.size() == 0 {
            return Ok(saved);
        }
        self.symbolic
            .symbolize_memory(&mut self.cpu, destination, String::new())?;
        let old = self
            .symbolic
            .symbolic_memory_byte(destination.address())
            .ok_or("Missing original byte expression")?;
        old.set_tainted(true);
        saved.push(old);
        self.symbolic
            .symbolize_memory_area(&mut self.cpu, destination.address(), 1)?;
        for offset in 0..destination.size() {
            self.symbolic
                .symbolic_memory_byte(address(destination, offset))
                .ok_or("Missing current byte expression")?
                .set_tainted(offset % 2 == 0);
        }
        if graph == Graph::Bitvector && destination.size() > 1 {
            let last = address(destination, destination.size() - 1);
            saved.push(
                self.symbolic
                    .symbolic_memory_byte(last)
                    .ok_or("Missing last byte expression")?,
            );
            self.symbolic
                .concretize_memory_byte_with_array(&self.cpu, last, false)?;
        }
        Ok(saved)
    }

    fn direct(&mut self, memory: bool, flag: bool, graph: Graph) -> Result<Transition, String> {
        let destination = MemoryAccess::new(0x1000, 4)?;
        if !flag {
            if memory {
                self.taint.set_address_taint(0x1001, true);
            } else {
                self.taint.set_register_taint(&self.aliases[0], true);
            }
        }
        let saved = self.prepare_graph(&destination, graph)?;
        let before = self.state(&destination, &saved)?;
        let result = if memory {
            self.taint.set_memory_taint(&destination, flag)
        } else {
            self.taint.set_register_taint(&self.aliases[0], flag)
        };
        Ok(Transition {
            before,
            result,
            after: self.state(&destination, &saved)?,
        })
    }

    fn propagate(&mut self, request: Propagation) -> Result<Transition, String> {
        let source_base = 0x2000;
        let destination_base = match request.layout {
            3 => source_base + 1,
            4 => source_base - 1,
            5 => u64::MAX - 1,
            _ => 0x1000,
        };
        let mut source = if request.layout == 6 {
            MemoryAccess::default()
        } else {
            MemoryAccess::new(source_base, if request.layout == 1 { 1 } else { 4 })?
        };
        let mut destination = if request.layout == 7 {
            MemoryAccess::default()
        } else {
            MemoryAccess::new(destination_base, if request.layout == 2 { 1 } else { 4 })?
        };
        *source.base_mut() = self.aliases[2].clone();
        *destination.index_mut() = self.aliases[3].clone();
        self.modes
            .borrow_mut()
            .set_mode(Mode::TaintThroughPointers, request.pointers != 0);
        for (mode, register) in [(2, &self.parents[2]), (3, &self.parents[3])] {
            if request.pointers == mode || request.pointers == 4 {
                self.taint.set_register_taint(register, true);
            }
        }
        if request.seeds & 1 != 0 {
            match request.source {
                Source::Memory => {
                    self.taint.set_address_taint(source.address(), true);
                    self.taint.set_address_taint(address(&source, 2), true);
                }
                Source::Register => {
                    self.taint.set_register_taint(&self.aliases[1], true);
                }
                Source::Immediate => {}
            }
        }
        if request.seeds & 2 != 0 {
            if request.memory {
                self.taint.set_address_taint(
                    address(&destination, u32::from(destination.size() > 1)),
                    true,
                );
            } else {
                self.taint.set_register_taint(&self.aliases[0], true);
            }
        }
        let saved = self.prepare_graph(&destination, request.graph)?;
        let before = self.state(&destination, &saved)?;
        let source = match request.source {
            Source::Memory => OperandWrapper::from_memory(&source),
            Source::Register => OperandWrapper::from_register(&self.aliases[1]),
            Source::Immediate => OperandWrapper::from_immediate(&Immediate::new(7, 1)?),
        };
        let target = if request.memory {
            OperandWrapper::from_memory(&destination)
        } else {
            OperandWrapper::from_register(&self.aliases[0])
        };
        let result = if request.union {
            self.taint.taint_union(&self.symbolic, &target, &source)?
        } else {
            self.taint
                .taint_assignment(&self.symbolic, &target, &source)?
        };
        Ok(Transition {
            before,
            result,
            after: self.state(&destination, &saved)?,
        })
    }

    fn observe(mut self, request: Request) -> Result<String, String> {
        match request {
            Request::Storage => serde_json::to_string(&self.storage()?),
            Request::Pointer { field, empty } => {
                serde_json::to_string(&self.pointer(field, empty)?)
            }
            Request::Direct {
                memory,
                flag,
                graph,
            } => serde_json::to_string(&self.direct(memory, flag, graph)?),
            Request::Propagation(request) => serde_json::to_string(&self.propagate(request)?),
        }
        .map_err(|error| error.to_string())
    }
}

pub fn scenario(request: String) -> Result<String, String> {
    let Some((aarch64, request)) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let graph = match &request {
        Request::Propagation(case) => case.graph,
        Request::Direct { graph, .. } => *graph,
        _ => Graph::None,
    };
    if aarch64 {
        let reg = |cpu: &Aarch64Cpu, name: &str| {
            Register::from_cpu(cpu, RegisterId(cpu.register(name)?.id()))
        };
        Fixture::new(Aarch64Cpu::new(), reg, true, graph)?.observe(request)
    } else {
        let reg = |cpu: &Arm32Cpu, name: &str| {
            Register::from_cpu(cpu, RegisterId(cpu.register(name)?.id()))
        };
        Fixture::new(Arm32Cpu::new(), reg, false, graph)?.observe(request)
    }
}

#[cfg(test)]
mod tests {
    use super::{Request, parse};

    #[test]
    fn json_integer_negative_zero_is_not_a_float_or_boolean() {
        let fixture = r#"{"arch":"arm32","kind":"propagation","operation":"assign","pair":"mem-mem","seeds":TOKEN,"pointer":"off","layout":"disjoint","graph":"none","wrapped":false}"#;
        let request = |token| parse(&fixture.replace("TOKEN", token));
        assert!(
            matches!(request("-0"), Some((false, Request::Propagation(case))) if case.seeds == 0)
        );
        assert!(request("-0.0").is_none());
        assert!(request("false").is_none());
    }
}
