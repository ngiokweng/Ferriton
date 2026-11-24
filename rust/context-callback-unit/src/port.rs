//! Differential observer for the ARM Context concrete callback contract.
#![forbid(unsafe_code)]

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicRegistry};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};

use CallbackKind::{MemoryRead as MR, MemoryWrite as MW, RegisterRead as RR, RegisterWrite as RW};

const BASE: u64 = 0x1000;
const INVALID: &str = "\"invalid request\"";

enum Scenario {
    Ordering(CallbackKind, bool),
    Reentry(CallbackKind, CallbackKind, bool),
    Error(CallbackKind, u32),
    Memory(u32, bool),
    Register(bool),
    Lifecycle(u32),
    AreaError(u32, bool),
    MemorySync(u32, bool, bool),
}

fn parse(request: &str) -> Option<(Architecture, Scenario)> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        value => serde_json::from_str::<u32>(value).ok(),
    };
    let arch = match string("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let (a, b, c) = (integer("a")?, integer("b")?, integer("c")?);
    let kind = |index: u32| [MR, RR, MW, RW].get(index as usize).copied();
    let scenario = match string("family")?.as_str() {
        "ordering" if b <= 1 && c == 0 => Scenario::Ordering(kind(a)?, b != 0),
        "reentry" if c <= 1 && (a != b || c == 0) => Scenario::Reentry(kind(a)?, kind(b)?, c != 0),
        "error" if b < 4 && c == 0 => Scenario::Error(kind(a)?, b),
        // Both native overloads map to the same Rust slice.
        "memory" if matches!(a, 1 | 2 | 4 | 8 | 10 | 16 | 32 | 64) && b <= 1 && c <= 1 => {
            Scenario::Memory(a, b != 0)
        }
        "register" if a <= 1 && b == 0 && c == 0 => Scenario::Register(a != 0),
        "lifecycle" if a < 5 && b == 0 && c == 0 => Scenario::Lifecycle(a),
        "area-error" if a < 3 && b <= 1 && c == 0 => Scenario::AreaError(a, b != 0),
        "memory-sync" if a < 3 && b <= 1 && (c == 0 || a == 2 && c == 1) => {
            Scenario::MemorySync(a, b != 0, c != 0)
        }
        _ => return None,
    };
    Some((arch, scenario))
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);

impl Trace {
    fn row(&self, row: Value) {
        self.0.borrow_mut().push(row);
    }

    fn attempt(&self, label: &str, result: Result<Value, String>) {
        self.row(json!([label, result.unwrap_or_else(Value::String)]));
    }
}

fn number(value: &BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_str_radix(10)).map_err(|error| error.to_string())
}

fn reg_name(arch: Architecture, second: bool) -> &'static str {
    match (arch, second) {
        (Architecture::Arm32, false) => "r0",
        (Architecture::Arm32, true) => "r1",
        (Architecture::Aarch64, false) => "w0",
        (Architecture::Aarch64, true) => "x1",
    }
}

// The same four operations run from the fixture and from the scoped callback.
macro_rules! operate {
    ($ctx:expr, $arch:expr, $kind:expr, $offset:expr, $enabled:expr) => {{
        let offset = $offset;
        let reg = reg_name($arch, offset != 0);
        let address = BASE + u64::from(offset);
        let value = 19u8 + offset;
        match $kind {
            MR => $ctx.read_byte(address, $enabled).map(|byte| json!(byte)),
            RR => number(&$ctx.read_register(&$ctx.register(reg)?, $enabled)?),
            MW => $ctx.write_byte(address, value, $enabled).map(|()| json!(0)),
            RW => $ctx
                .write_register(&$ctx.register(reg)?, &BigUint::from(value), $enabled)
                .map(|()| json!(0)),
            CallbackKind::SymbolicSimplification => Err("Invalid concrete fixture kind".into()),
        }
    }};
}

struct Fixture {
    ctx: ArmContext,
    arch: Architecture,
    trace: Trace,
}

impl Fixture {
    fn add(
        &mut self,
        kind: CallbackKind,
        token: u64,
        label: &'static str,
        hook: impl Fn(&mut CallbackContext<'_>, u64) -> Result<(), String> + 'static,
    ) {
        let trace = self.trace.clone();
        let id = CallbackId(token);
        match kind {
            MR => self.ctx.on_memory_read(id, move |owner, mem| {
                trace.row(json!([label, kind as u32, mem.address(), mem.size(), 0]));
                hook(owner, mem.address())
            }),
            RR => self.ctx.on_register_read(id, move |owner, reg| {
                trace.row(json!([label, kind as u32, reg.get_name(), 0]));
                hook(owner, 0)
            }),
            MW => self.ctx.on_memory_write(id, move |owner, mem, value| {
                trace.row(json!([
                    label,
                    kind as u32,
                    mem.address(),
                    mem.size(),
                    number(value)?
                ]));
                hook(owner, mem.address())
            }),
            RW => self.ctx.on_register_write(id, move |owner, reg, value| {
                trace.row(json!([label, kind as u32, reg.get_name(), number(value)?]));
                hook(owner, 0)
            }),
            // This frozen fixture's parser selects only its four concrete kinds.
            CallbackKind::SymbolicSimplification => {}
        }
    }

    fn report(&mut self, kind: CallbackKind, token: u64, label: &'static str) {
        self.add(kind, token, label, |_, _| Ok(()));
    }

    fn reg(&self, second: bool) -> Result<Register, String> {
        self.ctx.register(reg_name(self.arch, second))
    }

    fn call(&mut self, label: &str, kind: CallbackKind, enabled: bool) -> Result<(), String> {
        let value = operate!(self.ctx, self.arch, kind, 0u8, enabled)?;
        self.trace.row(json!([label, value]));
        Ok(())
    }

    fn ordering(&mut self, kind: CallbackKind, duplicate: bool) -> Result<(), String> {
        self.report(kind, 0, "a");
        if duplicate {
            self.report(kind, 0, "duplicate");
        }
        self.report(kind, 1, "b");
        self.call("disabled", kind, false)?;
        self.call("first", kind, true)?;
        self.ctx.remove_callback(kind, CallbackId(0))?;
        self.call("removed", kind, true)?;
        self.trace.attempt(
            "missing",
            self.ctx
                .remove_callback(kind, CallbackId(2))
                .map(|()| json!(0)),
        );
        self.ctx.clear_callbacks();
        self.call("cleared", kind, true)
    }

    fn reentry(
        &mut self,
        outer: CallbackKind,
        inner: CallbackKind,
        back: bool,
    ) -> Result<(), String> {
        self.ctx.write_byte(BASE + 1, 7, false)?;
        let second = self.reg(true)?;
        self.ctx
            .write_register(&second, &BigUint::from(11u8), false)?;
        let (trace, arch) = (self.trace.clone(), self.arch);
        self.add(outer, 0, "outer-hook", move |owner, _| {
            let value = operate!(owner, arch, inner, 1u8, true)?;
            trace.row(json!(["nested", value]));
            Ok(())
        });
        if outer != inner {
            let trace = self.trace.clone();
            self.add(inner, 1, "inner-hook", move |owner, _| {
                if back {
                    let value = operate!(owner, arch, outer, 1u8, true)?;
                    trace.row(json!(["back", value]));
                }
                Ok(())
            });
        }
        self.report(outer, 2, "after-hook");
        self.call("outer", outer, true)?;
        let first = self.reg(false)?;
        self.trace.row(json!([
            "state",
            self.ctx.read_byte(BASE, false)?,
            self.ctx.read_byte(BASE + 1, false)?,
            number(&self.ctx.read_register(&first, false)?)?,
            number(&self.ctx.read_register(&second, false)?)?
        ]));
        Ok(())
    }

    fn error(&mut self, kind: CallbackKind, recovery: u32) -> Result<(), String> {
        self.report(kind, 0, "before-hook");
        self.add(kind, 1, "throwing-hook", |_, _| Err("fixture error".into()));
        self.report(kind, 2, "skipped-hook");
        let trace = self.trace.clone();
        trace.attempt(
            "failure",
            (|| operate!(self.ctx, self.arch, kind, 0u8, true))(),
        );
        let reg = self.reg(false)?;
        trace.row(json!([
            "uncommitted",
            self.ctx.read_byte(BASE, false)?,
            number(&self.ctx.read_register(&reg, false)?)?
        ]));
        self.ctx.remove_callback(kind, CallbackId(1))?;
        match recovery {
            1 => self.ctx.clear_callbacks(),
            2 => self.ctx.reset(),
            3 => self.ctx.set_architecture(self.arch),
            _ => (),
        }
        let other = if kind == RR { MR } else { RR };
        self.report(kind, 3, "replacement");
        self.report(other, 4, "other-kind");
        self.call("retry", kind, true)?;
        self.call("other", other, true)?;
        trace.row(json!([
            "state",
            self.ctx.read_byte(BASE, false)?,
            number(&self.ctx.read_register(&reg, false)?)?
        ]));
        Ok(())
    }

    fn memory(&mut self, size: u32, wrapping: bool) -> Result<(), String> {
        let base = if wrapping { u64::MAX } else { BASE };
        let memory = MemoryAccess::new(base, size)?;
        let value = (BigUint::from(1u8) << (8 * size - 1)) | BigUint::from(0x25u8);
        let trace = self.trace.clone();
        self.add(MW, 0, "write", move |owner, at| {
            trace.row(json!(["prior", owner.read_byte(at, false)?]));
            Ok(())
        });
        self.report(MR, 1, "read");
        self.ctx.write_memory(&memory, &value, true)?;
        self.trace.row(json!([
            "scalar",
            number(&self.ctx.read_memory(&memory, true)?)?
        ]));
        self.ctx.clear_memory(&memory)?;
        self.trace
            .row(json!(["undefined", self.ctx.is_memory_defined(&memory)?]));
        self.ctx
            .write_memory_area(base, &[0x12, 0x34, 0x56], true)?;
        let [a, b, c] = self
            .ctx
            .read_memory_area(base, 3, true)?
            .try_into()
            .map_err(|_| "fixture expected three bytes")?;
        self.trace.row(json!(["area", a, b, c]));
        self.ctx.write_memory_area(base, &[], true)?;
        self.trace.row(json!([
            "empty",
            self.ctx.read_memory_area(base, 0, true)?.len()
        ]));
        if size < 64 {
            self.trace.attempt(
                "too-big",
                self.ctx
                    .write_memory(&memory, &(BigUint::from(1u8) << (8 * size)), true)
                    .map(|()| json!(0)),
            );
        }
        Ok(())
    }

    fn register_write(&mut self, invalid: bool) -> Result<(), String> {
        let (reg, second) = (self.reg(false)?, self.reg(true)?);
        let parent = self.ctx.register(if self.arch == Architecture::Arm32 {
            "r0"
        } else {
            "x0"
        })?;
        self.ctx.write_register(&reg, &BigUint::from(7u8), false)?;
        let variable = self
            .ctx
            .symbolize_register_without_callbacks(&reg, String::new())?;
        let saved = self
            .ctx
            .symbolic_register(&parent)?
            .ok_or("fixture expected symbolic register")?;
        let trace = self.trace.clone();
        let (alias, parent_for_write, other) = (reg.clone(), parent.clone(), second.clone());
        self.add(RW, 0, "write", move |owner, _| {
            trace.row(json!([
                "prior",
                number(&owner.read_register(&alias, false)?)?,
                owner.is_register_symbolized(&parent_for_write)?
            ]));
            owner.write_register(&other, &BigUint::from(31u8), true)
        });
        let alias = reg.clone();
        self.add(RR, 1, "read", move |owner, _| {
            owner.write_register(&alias, &BigUint::from(23u8), false)
        });
        let value = if invalid {
            BigUint::from(1u8) << reg.get_bit_size()
        } else {
            BigUint::from(19u8)
        };
        self.trace.attempt(
            "set",
            self.ctx
                .write_register(&reg, &value, true)
                .map(|()| json!(0)),
        );
        self.trace.row(json!([
            "committed",
            number(&self.ctx.read_register(&reg, false)?)?,
            number(&self.ctx.read_register(&second, false)?)?,
            self.ctx.is_register_symbolized(&parent)?
        ]));
        self.trace.row(json!([
            "observed",
            number(&self.ctx.read_register(&reg, true)?)?
        ]));
        self.trace.row(json!([
            "retained",
            number(
                &self
                    .ctx
                    .symbolic_registry()?
                    .concrete_variable_value(&variable)?
            )?,
            number(&saved.root()?.evaluate())?,
            self.ctx.is_register_symbolized(&parent)?
        ]));
        Ok(())
    }

    fn lifecycle(&mut self, transition: u32) -> Result<(), String> {
        self.report(MR, 0, "read");
        self.trace.attempt(
            "unconfigured",
            self.ctx.read_byte(BASE, true).map(|v| json!(v)),
        );
        self.ctx.reset();
        self.ctx.set_architecture(self.arch);
        self.call("installed", MR, true)?;
        self.ctx.set_mode(Mode::AlignedMemory, true);
        self.ctx.set_thumb(true);
        let old_ast = self.ctx.ast_context();
        old_ast.borrow_mut().set_representation(1)?;
        let retained = AstContext::bitvector(&old_ast, BigUint::from(7u8), 8)?;
        let memory = MemoryAccess::new(BASE, 1)?;
        self.ctx.write_byte(BASE, 42, false)?;
        // Native symbolization reads the operand with callbacks. Reproduce that
        // access for fixture setup before seeding the callback-free registry.
        self.ctx.read_memory(&memory, true)?;
        self.ctx
            .symbolize_memory_without_callbacks(&memory, "retained".into())?;
        self.ctx.set_memory_taint(&memory, true)?;
        match transition {
            0 => self.ctx.clear_architecture()?,
            1 => self.ctx.reset(),
            2 => self.ctx.set_architecture(self.arch),
            3 => self
                .ctx
                .set_architecture(if self.arch == Architecture::Arm32 {
                    Architecture::Aarch64
                } else {
                    Architecture::Arm32
                }),
            _ => self.trace.attempt(
                "invalid-arch",
                self.ctx.set_architecture_id(0).map(|()| json!(0)),
            ),
        }
        let ast = self.ctx.ast_context();
        self.trace.row(json!([
            "state",
            self.ctx.gpr_bit_size()?,
            Rc::ptr_eq(&ast, &old_ast),
            self.ctx.is_mode_enabled(Mode::AlignedMemory),
            self.ctx.is_mode_enabled(Mode::PcTrackingSymbolic),
            self.ctx.symbolic_registry()?.is_memory_symbolized(&memory),
            self.ctx.taint_engine()?.is_memory_tainted(&memory),
            self.ctx.is_memory_defined(&memory)?,
            number(&retained.evaluate())?,
            ast.borrow().representation() == 1,
            self.ctx.is_thumb()
        ]));
        self.call("after", MR, true)
    }

    fn seed_memory(&mut self, base: u64, graph: u32) -> Result<(), String> {
        self.ctx.set_mode(Mode::AlignedMemory, graph == 1);
        self.ctx.set_mode(Mode::MemoryArray, graph == 2);
        self.ctx.write_memory_area(base, &[7, 8, 9], false)?;
        for offset in 0..3 {
            self.ctx.symbolize_memory_without_callbacks(
                &MemoryAccess::new(base.wrapping_add(offset), 1)?,
                String::new(),
            )?;
        }
        Ok(())
    }

    fn snapshot(&mut self, label: &str, base: u64) -> Result<(), String> {
        let [a, b, c] = self
            .ctx
            .read_memory_area(base, 3, false)?
            .try_into()
            .map_err(|_| "fixture expected three bytes")?;
        let [s0, s1, s2] = symbols(self.ctx.symbolic_registry()?, base);
        self.trace.row(json!([label, a, b, c, s0, s1, s2]));
        Ok(())
    }

    fn area_failure(&mut self, graph: u32, wrapping: bool) -> Result<(), String> {
        let base = if wrapping { u64::MAX } else { BASE };
        self.seed_memory(base, graph)?;
        self.add(MW, 0, "write", move |_, at| {
            if at == base.wrapping_add(1) {
                Err("fixture area error".into())
            } else {
                Ok(())
            }
        });
        self.trace.attempt(
            "failure",
            self.ctx
                .write_memory_area(base, &[0x12, 0x34, 0x56], true)
                .map(|()| json!(0)),
        );
        self.snapshot("partial", base)?;
        self.ctx
            .write_memory_area(base, &[0x65, 0x43, 0x21], false)?;
        self.snapshot("success", base)
    }

    fn memory_sync(&mut self, graph: u32, callbacks: bool, throws: bool) -> Result<(), String> {
        self.seed_memory(BASE, graph)?;
        self.report(MW, 0, "write");
        let trace = self.trace.clone();
        self.add(MR, 1, "sync-read", move |owner, at| {
            let [a, b, c] = owner
                .read_memory_area(BASE, 3, false)?
                .try_into()
                .map_err(|_| "fixture expected three bytes")?;
            let [s0, s1, s2] = symbols(owner.symbolic_registry()?, BASE);
            trace.row(json!(["during", a, b, c, s0, s1, s2]));
            if throws && at == BASE + 1 {
                return Err("fixture sync error".into());
            }
            owner.write_raw_byte(at, 0x40 + (at - BASE) as u8)
        });
        self.trace.attempt(
            "write-result",
            self.ctx
                .write_memory_area(BASE, &[0x12, 0x34, 0x56], callbacks)
                .map(|()| json!(0)),
        );
        self.snapshot("state", BASE)
    }
}

fn symbols(registry: &SymbolicRegistry, base: u64) -> [bool; 3] {
    [0, 1, 2].map(|offset| registry.is_memory_range_symbolized(base.wrapping_add(offset), 1))
}

pub fn scenario(request: String) -> Result<String, String> {
    let Some((arch, scenario)) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture {
        ctx: ArmContext::new(),
        arch,
        trace: Trace::default(),
    };
    if !matches!(scenario, Scenario::Lifecycle(_)) {
        fixture.ctx.set_architecture(arch);
    }
    let result = match scenario {
        Scenario::Ordering(kind, duplicate) => fixture.ordering(kind, duplicate),
        Scenario::Reentry(outer, inner, back) => fixture.reentry(outer, inner, back),
        Scenario::Error(kind, recovery) => fixture.error(kind, recovery),
        Scenario::Memory(size, wrapping) => fixture.memory(size, wrapping),
        Scenario::Register(invalid) => fixture.register_write(invalid),
        Scenario::Lifecycle(transition) => fixture.lifecycle(transition),
        Scenario::AreaError(graph, wrapping) => fixture.area_failure(graph, wrapping),
        Scenario::MemorySync(graph, callbacks, throws) => {
            fixture.memory_sync(graph, callbacks, throws)
        }
    };
    match result {
        Ok(()) => {
            serde_json::to_string(&*fixture.trace.0.borrow()).map_err(|error| error.to_string())
        }
        Err(error) => Ok(json!({"error": error}).to_string()),
    }
}
