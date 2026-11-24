//! Differential observer of decorated operands in the binding-free ARM Context.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle, print_node};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const INVALID: &str = "\"invalid request\"";
const COUNTS: [u32; 13] = [0, 1, 7, 8, 31, 32, 33, 63, 64, 65, 255, 256, u32::MAX];
const DESTINATIONS: [u32; 4] = [8, 16, 32, 64];
const LANES: [i32; 6] = [-2, -1, 0, 1, 2, i32::MAX];

struct Request {
    arch: Architecture,
    family: String,
    a: usize,
    b: usize,
    c: usize,
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let text = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        value => serde_json::from_str::<usize>(value).ok(),
    };
    let arch = match text("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let (family, a, b, c) = (text("family")?, integer("a")?, integer("b")?, integer("c")?);
    let shape = match family.as_str() {
        "shift" => (11, 13, 4),
        "extend" => (8, 4, 26),
        "vector" => (15, 6, 2),
        "priority" => (3, 13, 2),
        "immediate" => (11, 4, 13),
        "callbacks" => (3, 8, 2),
        "decoded" | "decoded-witness" => (3, 1, 1),
        "boundary" => (8, 1, 1),
        "lea" => (4, 2, 2),
        "callback-witness" => (2, 3, 2),
        "mode-witness" => (3, 8, 2),
        _ => return None,
    };
    (a < shape.0 && b < shape.1 && c < shape.2).then_some(Request {
        arch,
        family,
        a,
        b,
        c,
    })
}

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_str_radix(10)).map_err(|e| e.to_string())
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);
impl Trace {
    fn row(&self, value: Value) {
        self.0.borrow_mut().push(value);
    }
    fn node(&self, ctx: &ArmContext, label: &str, node: &NodeHandle) -> Result<(), String> {
        self.row(json!([
            label,
            number(node.evaluate())?,
            node.bitvector_size(),
            node.is_symbolized()
        ]));
        let context = ctx.ast_context();
        for rep in 0..3 {
            context.borrow_mut().set_representation(rep)?;
            self.row(json!(["print", rep, print_node(node)?]));
        }
        context.borrow_mut().set_representation(0)?;
        Ok(())
    }
    fn attempt(
        &self,
        ctx: &ArmContext,
        label: &str,
        result: Result<NodeHandle, String>,
    ) -> Result<Option<NodeHandle>, String> {
        match result {
            Ok(node) => {
                self.node(ctx, label, &node)?;
                Ok(Some(node))
            }
            Err(error) => {
                self.row(json!([label, error]));
                Ok(None)
            }
        }
    }
}

struct Fixture {
    ctx: ArmContext,
    base: Register,
    aux: Register,
    arch: Architecture,
    trace: Trace,
}
impl Fixture {
    fn new(arch: Architecture) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let arm = arch == Architecture::Arm32;
        let (base, aux) = (
            ctx.register(if arm { "r0" } else { "x0" })?,
            ctx.register(if arm { "r1" } else { "x1" })?,
        );
        ctx.write_register(
            &base,
            &BigUint::from(if arm {
                0x8123_4581
            } else {
                0x8123_4567_89ab_cd81u64
            }),
            false,
        )?;
        ctx.write_register(&aux, &3u32.into(), false)?;
        if arm {
            let carry = ctx.register("c")?;
            ctx.write_register(&carry, &1u32.into(), false)?;
        }
        Ok(Self {
            ctx,
            base,
            aux,
            arch,
            trace: Trace::default(),
        })
    }
    fn symbolic(&mut self, mode: usize) -> Result<(), String> {
        self.ctx
            .set_mode(Mode::SymbolizeIndexRotation, mode & 2 != 0);
        if mode & 1 != 0 {
            self.ctx
                .symbolize_register_without_callbacks(&self.base, "base".into())?;
            self.ctx
                .symbolize_register_without_callbacks(&self.aux, "count".into())?;
            if self.arch == Architecture::Arm32 {
                let carry = self.ctx.register("c")?;
                self.ctx
                    .symbolize_register_without_callbacks(&carry, "carry".into())?;
            }
        }
        Ok(())
    }
    fn update(&mut self, retained: Option<NodeHandle>, mode: usize) -> Result<(), String> {
        if let Some(retained) = retained.filter(|_| mode & 1 != 0) {
            for (id, value) in [(0, 0x1234_5678u32), (1, 257), (2, 0)] {
                if id == 2 && self.arch != Architecture::Arm32 {
                    continue;
                }
                let variable = self.ctx.symbolic_registry()?.variable(id)?;
                self.ctx
                    .set_concrete_register_variable(&variable, value.into())?;
            }
            self.ctx.concretize_register(&self.base)?;
            self.ctx.concretize_register(&self.aux)?;
            self.trace.node(&self.ctx, "retained", &retained)?;
        }
        Ok(())
    }
    fn shift(&mut self, kind: usize, count: usize, mode: usize) -> Result<(), String> {
        self.ctx
            .write_register(&self.aux, &COUNTS[count].into(), false)?;
        self.symbolic(mode)?;
        let mut reg = self.base.clone();
        let p = reg.properties_mut();
        p.set_shift_type(kind as u32)?;
        p.set_shift_immediate(COUNTS[count]);
        p.set_shift_register(self.aux.get_id().0);
        let result = self.ctx.register_ast(&reg);
        let retained = self.trace.attempt(&self.ctx, "node", result)?;
        self.update(retained, mode)
    }
    fn extend(&mut self, kind: usize, destination: usize, count: usize) -> Result<(), String> {
        let (mode, count) = (count / 13, count % 13);
        self.symbolic(mode)?;
        let mut reg = self.base.clone();
        let p = reg.properties_mut();
        p.set_extend_type(kind as u32 + 1)?;
        if let Err(error) = p.set_extended_size(DESTINATIONS[destination]) {
            self.trace.row(json!(["setup", error, p.get_extend_size()]));
            return Ok(());
        }
        p.set_shift_immediate(COUNTS[count]);
        let result = self.ctx.register_ast(&reg);
        let retained = self.trace.attempt(&self.ctx, "node", result)?;
        self.update(retained, mode)
    }
    fn vector(&mut self, arrangement: usize, lane: usize, symbolic: usize) -> Result<(), String> {
        let mut reg = if self.arch == Architecture::Arm32 {
            self.base.clone()
        } else {
            self.ctx.register("q0")?
        };
        let value = (BigUint::from(0x0123_4567_89ab_cdefu64) << 64)
            | BigUint::from(0xfedc_ba98_7654_3281u64);
        let mask = (BigUint::from(1u32) << reg.get_bit_size()) - 1u32;
        self.ctx.write_register(&reg, &(value & mask), false)?;
        if symbolic != 0 {
            self.ctx
                .symbolize_register_without_callbacks(&reg, "vector".into())?;
        }
        let p = reg.properties_mut();
        p.set_vas_type(arrangement as u32)?;
        p.set_vector_index(LANES[lane]);
        self.trace.row(json!([
            "properties",
            p.get_vas_size(),
            p.get_vector_index()
        ]));
        let result = self.ctx.register_ast(&reg);
        if let Some(node) = self
            .trace
            .attempt(&self.ctx, "node", result)?
            .filter(|_| symbolic != 0)
        {
            let variable = self.ctx.symbolic_registry()?.variable(0)?;
            self.ctx
                .set_concrete_register_variable(&variable, 0x1234_5678u32.into())?;
            self.ctx.concretize_register(&reg)?;
            self.trace.node(&self.ctx, "retained", &node)?;
        }
        Ok(())
    }
    fn priority(&mut self, choice: usize, count: usize, symbolic: usize) -> Result<(), String> {
        self.symbolic(symbolic)?;
        let mut reg = self.base.clone();
        let p = reg.properties_mut();
        p.set_vas_type(4)?;
        p.set_vector_index(0);
        if choice != 2 {
            p.set_shift_type(2)?;
            p.set_shift_immediate(COUNTS[count]);
        }
        if choice == 0 {
            p.set_extend_type(5)?;
            p.set_extended_size(self.base.get_bit_size())?;
        }
        let result = self.ctx.register_ast(&reg);
        let retained = self.trace.attempt(&self.ctx, "node", result)?;
        self.update(retained, symbolic)
    }
    fn immediate(&mut self, kind: usize, size: usize, count: usize) -> Result<(), String> {
        let mut imm = Immediate::new(0x81, 1 << size)?;
        let p = imm.properties_mut();
        p.set_shift_type(kind as u32)?;
        p.set_shift_immediate(COUNTS[count]);
        p.set_shift_register(self.aux.get_id().0);
        let result = self.ctx.immediate_ast(&imm);
        self.trace.attempt(&self.ctx, "node", result)?;
        Ok(())
    }
    fn callbacks(&mut self, kind: usize, action: usize, symbolic: usize) -> Result<(), String> {
        self.symbolic(symbolic)?;
        let mut reg = self.base.clone();
        let p = reg.properties_mut();
        p.set_shift_register(self.aux.get_id().0);
        p.set_shift_immediate(1);
        p.set_shift_type([7, 5, 2][kind])?;
        let (trace, base) = (self.trace.clone(), self.base.clone());
        self.ctx
            .on_register_read(CallbackId(0), move |owner, read| {
                trace.row(json!([
                    "read",
                    read.get_name(),
                    number(owner.read_register(read, false)?)?
                ]));
                let primary = read.get_id() == base.get_id();
                if action == 1 && !primary {
                    owner.write_register(&base, &0x1234_5678u32.into(), false)?;
                }
                if action == 4 && primary && !owner.is_register_symbolized(&base)? {
                    owner.symbolize_register_without_callbacks(&base, "hook".into())?;
                }
                if action == 5 && primary {
                    owner.concretize_register(&base)?;
                }
                if action == 6 && !primary && owner.is_register_symbolized(&base)? {
                    let variable = owner.symbolic_registry()?.variable(0)?;
                    owner.set_concrete_register_variable(&variable, 0x1234_5678u32.into())?;
                }
                if action == 7 && !primary {
                    owner.concretize_register(&base)?;
                }
                if (action == 2 && !primary) || (action == 3 && primary) {
                    return Err("operand read failure".into());
                }
                Ok(())
            });
        for label in ["node", "second"] {
            let result = self.ctx.register_ast(&reg);
            self.trace.attempt(&self.ctx, label, result)?;
        }
        self.physical()
    }
    fn physical(&mut self) -> Result<(), String> {
        self.trace.row(json!([
            "physical",
            number(self.ctx.read_register(&self.base, false)?)?,
            number(self.ctx.read_register(&self.aux, false)?)?
        ]));
        Ok(())
    }
    fn boundary(&mut self, which: usize) -> Result<(), String> {
        let result = if which < 3 {
            let mut reg = self.base.clone();
            let id = match which {
                0 => 0,
                1 => {
                    self.ctx
                        .register(if self.arch == Architecture::Arm32 {
                            "c"
                        } else {
                            "n"
                        })?
                        .get_id()
                        .0
                }
                _ => {
                    self.ctx
                        .register(if self.arch == Architecture::Arm32 {
                            "r1"
                        } else {
                            "w1"
                        })?
                        .get_id()
                        .0
                }
            };
            reg.properties_mut().set_shift_type(7)?;
            reg.properties_mut().set_shift_register(id);
            self.ctx.register_ast(&reg)
        } else if which == 3 {
            let mut imm = Immediate::new(0x81, 1)?;
            imm.properties_mut().set_shift_type(7)?;
            imm.properties_mut().set_shift_register(self.aux.get_id().0);
            self.ctx.immediate_ast(&imm)
        } else if which == 4 {
            self.ctx.register_ast(&Register::default())
        } else if which == 5 {
            let mut reg = self.base.clone();
            reg.properties_mut().set_extend_type(5)?;
            self.ctx.register_ast(&reg)
        } else {
            let mut imm = Immediate::new(0x81, 1)?;
            let p = imm.properties_mut();
            p.set_extend_type(5)?;
            p.set_extended_size(64)?;
            p.set_vas_type(4)?;
            p.set_vector_index(2);
            p.set_subtracted(true);
            if which == 7 {
                p.set_shift_type(2)?;
                p.set_shift_immediate(1);
            }
            self.ctx.immediate_ast(&imm)
        };
        self.trace.attempt(&self.ctx, "node", result)?;
        Ok(())
    }
    fn lea(&mut self, which: usize, symbolic: usize, entry: usize) -> Result<(), String> {
        self.symbolic(symbolic)?;
        let (mut base, mut index) = (self.base.clone(), self.aux.clone());
        let decorated = if which == 0 || which == 2 {
            &mut base
        } else {
            &mut index
        };
        let p = decorated.properties_mut();
        if which < 2 {
            p.set_shift_type(2)?;
            p.set_shift_immediate(1);
        } else {
            p.set_extend_type(5)?;
            p.set_extended_size(if which == 2 {
                self.base.get_bit_size()
            } else {
                8
            })?;
        }
        let mut mem = MemoryAccess::new(8192, 4)?;
        *mem.base_mut() = base;
        *mem.index_mut() = index;
        mem.scale_mut().set_value(4, self.base.get_size())?;
        mem.displacement_mut().set_value(8, self.base.get_size())?;
        mem.set_lea(Some(&AstContext::bitvector(
            &self.ctx.ast_context(),
            77u32.into(),
            self.base.get_bit_size(),
        )?));
        let result = if entry != 0 {
            self.ctx.init_lea_ast(&mut mem, false)
        } else {
            self.ctx.init_lea_ast_engine(&mut mem, false)
        };
        let node = mem.lea().ok_or("Missing retained LEA")?;
        self.trace
            .attempt(&self.ctx, "node", result.map(|()| node.clone()))?;
        self.trace.row(json!([
            "memory",
            mem.address(),
            number(node.evaluate())?,
            node.bitvector_size()
        ]));
        Ok(())
    }
    fn decoded(&mut self, index: usize, witness: bool) -> Result<(), String> {
        let arm = self.arch == Architecture::Arm32;
        if witness {
            let value = self.ctx.read_register(&self.base, false)?;
            self.ctx.write_register(&self.aux, &value, false)?;
            let third = self.ctx.register(if arm { "r2" } else { "x2" })?;
            self.ctx
                .write_register(&third, &0x8000_0003u32.into(), false)?;
            if !arm {
                let vector = self.ctx.register("q1")?;
                self.ctx.write_register(
                    &vector,
                    &((BigUint::from(1u32) << 96) | BigUint::from(0x89ab_cdefu32)),
                    false,
                )?;
            }
        }
        let arm_codes = [
            [0x71, 0x02, 0xa0, 0xe1],
            [0x61, 0x00, 0xa0, 0xe1],
            [0x82, 0x01, 0x81, 0xe0],
        ];
        let a64_codes = [
            [0x20, 0xc0, 0x22, 0x8b],
            [0x2a, 0x3c, 0x04, 0x0e],
            [0x20, 0x0c, 0x02, 0x8b],
        ];
        let decoded = if arm {
            Arm32Cpu::new().disassemble_with_properties(&arm_codes[index], Some(0))?
        } else {
            Aarch64Cpu::new().disassemble_with_properties(&a64_codes[index], Some(0))?
        };
        self.trace.row(json!(["decode", decoded["disassembly"]]));
        for op in decoded["operands"]
            .as_array()
            .ok_or("Missing decoded operands")?
        {
            if let Some(value) = op.get("reg") {
                let name = value["name"].as_str().ok_or("Missing register name")?;
                let mut reg = self.ctx.register(name)?;
                let p = reg.properties_mut();
                let field = |key: &str| value[key].as_u64().unwrap_or_default() as u32;
                p.set_shift_type(field("shift"))?;
                p.set_shift_immediate(field("shift_value"));
                p.set_shift_register(field("shift_register"));
                let extend = field("extend");
                p.set_extend_type(extend)?;
                if extend != 0 {
                    let bits = [0, 8, 16, 32, 64, 8, 16, 32, 64][extend as usize];
                    p.set_extended_size(field("extend_size") + bits)?;
                }
                p.set_vas_type(field("vas"))?;
                p.set_vector_index(value["vector_index"].as_i64().unwrap_or(-1) as i32);
                self.trace.row(json!([
                    "operand",
                    name,
                    p.get_shift_type(),
                    p.get_extend_type(),
                    p.get_vas_size(),
                    p.get_vector_index()
                ]));
                let result = self.ctx.register_ast(&reg);
                self.trace.attempt(&self.ctx, "node", result)?;
            } else if let Some(value) = op.get("imm") {
                let text = value["value"].as_str().ok_or("Missing decoded immediate")?;
                let integer = u64::from_str_radix(text.trim_start_matches("0x"), 16)
                    .map_err(|e| e.to_string())?;
                let imm = Immediate::new(
                    integer,
                    value["size"].as_u64().ok_or("Missing immediate size")? as u32,
                )?;
                let result = self.ctx.immediate_ast(&imm);
                self.trace.attempt(&self.ctx, "node", result)?;
            }
        }
        Ok(())
    }
    fn callback_witness(
        &mut self,
        kind: usize,
        action: usize,
        symbolic: usize,
    ) -> Result<(), String> {
        self.symbolic(symbolic)?;
        let mut reg = self.base.clone();
        reg.properties_mut()
            .set_shift_type(if kind != 0 { 5 } else { 7 })?;
        reg.properties_mut().set_shift_register(self.aux.get_id().0);
        let (trace, base) = (self.trace.clone(), self.base.clone());
        self.ctx
            .on_register_read(CallbackId(0), move |owner, read| {
                trace.row(json!([
                    "read",
                    read.get_name(),
                    number(owner.read_register(read, false)?)?
                ]));
                if read.get_id() == base.get_id() {
                    return Ok(());
                }
                if action < 2 {
                    owner.write_register(
                        read,
                        &(if kind != 0 { 0u32 } else { 5 }).into(),
                        false,
                    )?;
                }
                if action == 1 {
                    owner.symbolize_register_without_callbacks(read, "hook-count".into())?;
                }
                if action == 2 {
                    owner.concretize_register(read)?;
                }
                Ok(())
            });
        let result = self.ctx.register_ast(&reg);
        self.trace.attempt(&self.ctx, "node", result)?;
        self.physical()
    }
    fn run(&mut self, request: &Request) -> Result<(), String> {
        let (a, b, c) = (request.a, request.b, request.c);
        match request.family.as_str() {
            "shift" => self.shift(a, b, c),
            "extend" => self.extend(a, b, c),
            "vector" => self.vector(a, b, c),
            "priority" => self.priority(a, b, c),
            "immediate" => self.immediate(a, b, c),
            "callbacks" => self.callbacks(a, b, c),
            "boundary" => self.boundary(a),
            "lea" => self.lea(a, b, c),
            "decoded" | "decoded-witness" => self.decoded(a, request.family == "decoded-witness"),
            "callback-witness" => self.callback_witness(a, b, c),
            "mode-witness" => {
                self.ctx.set_mode(Mode::ConstantFolding, b & 1 != 0);
                self.ctx.set_mode(Mode::AstOptimizations, b & 2 != 0);
                self.ctx.set_mode(Mode::SymbolizeIndexRotation, b & 4 != 0);
                match a {
                    0 => self.shift(9, 2, c | if b & 4 != 0 { 2 } else { 0 }),
                    1 => self.extend(4, 3, c * 13 + 1),
                    _ => self.vector(4, 2, c),
                }
            }
            _ => Err("unknown fixture family".into()),
        }
    }
}

/// Return ordered core observations or the adapter's stable invalid-request response.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let result = (|| {
        let mut fixture = Fixture::new(request.arch)?;
        fixture.run(&request)?;
        serde_json::to_string(&*fixture.trace.0.borrow()).map_err(|e| e.to_string())
    })();
    Ok(result.unwrap_or_else(|error| json!({"error": error}).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_json_tokens_preserve_python_integer_and_last_key_rules() {
        let valid = r#"{"arch":"arm32","family":"shift","a":999,"\u0061":-0,"b":0,"c":0}"#;
        assert!(parse(valid).is_some());
        for token in ["false", "0.0", "0e0", "null", "-1", "18446744073709551616"] {
            let request = format!(r#"{{"arch":"arm32","family":"shift","a":{token},"b":0,"c":0}}"#);
            assert!(parse(&request).is_none());
        }
    }

    #[test]
    fn observer_reports_reachable_rrx_register_error_without_panicking() -> Result<(), String> {
        let request = r#"{"arch":"arm32","family":"shift","a":10,"b":0,"c":0}"#;
        let result: Value =
            serde_json::from_str(&scenario(request.into())?).map_err(|e| e.to_string())?;
        assert_eq!(
            result,
            json!([[
                "node",
                "SymbolicEngine::getShiftAst(): ID_SHIFT_RRX_REG is an invalid shift operand."
            ]])
        );
        Ok(())
    }
}
