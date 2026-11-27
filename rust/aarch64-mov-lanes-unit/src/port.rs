//! Current-native MOV/ADD observations through the public ARM execution APIs.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::{
    BasicBlock, EffectSet, EffectValue, Instruction, NodeHandle, VariableHandle, print_node,
};
use num_bigint::BigUint;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::OnceLock};

const INVALID: &str = "\"invalid request\"";
const REGISTERS: [&str; 7] = ["q0", "q1", "x0", "x1", "x8", "x22", "pc"];

#[derive(Deserialize)]
struct Program {
    code: String,
    source: String,
    destination: String,
    samples: Vec<BTreeMap<String, String>>,
}

#[derive(Clone, Copy)]
struct Request {
    program: usize,
    entry: u64,
    symbolic: u64,
    taint: u64,
    sample: usize,
}

fn programs() -> Result<&'static Vec<Program>, String> {
    static PROGRAMS: OnceLock<Result<Vec<Program>, String>> = OnceLock::new();
    PROGRAMS
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../aarch64-mov-lanes-fixtures/programs.json"
            ))
            .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn parse(request: &str) -> Option<Request> {
    let value: Value = serde_json::from_str(request).ok()?;
    let object = value.as_object()?;
    if object.len() != 5 {
        return None;
    }
    let result = Request {
        program: usize::try_from(object.get("program")?.as_u64()?).ok()?,
        entry: object.get("entry")?.as_u64()?,
        symbolic: object.get("symbolic")?.as_u64()?,
        taint: object.get("taint")?.as_u64()?,
        sample: usize::try_from(object.get("sample")?.as_u64()?).ok()?,
    };
    (result.program < programs().ok()?.len()
        && result.entry < 6
        && result.symbolic < 4
        && result.taint < 4
        && result.sample < 5)
        .then_some(result)
}

fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}

fn effects<T: EffectValue>(
    values: &EffectSet<T>,
    key: impl Fn(&T) -> (String, u32),
) -> Result<Value, String> {
    values
        .groups()
        .flat_map(|g| g.members())
        .map(|entry| {
            let (key, width) = key(entry.value());
            Ok(json!([key, width, entry.node().map(node).transpose()?]))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Value::Array)
}

fn instruction(value: &Instruction) -> Result<Value, String> {
    let expressions = value
        .expressions()
        .iter()
        .map(|e| {
            Ok(json!([
                e.id(),
                e.kind(),
                e.comment(),
                e.is_tainted(),
                node(&e.root()?)?
            ]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({
        "address":value.address().to_string(), "size":value.size(), "type":value.instruction_type(),
        "text":value.to_string(), "tainted":value.is_tainted(), "symbolized":value.is_symbolized(),
        "update_flags":value.is_update_flag(), "writeback":value.is_write_back(),
        "reads":effects(value.reads(), |r| (r.get_id().0.to_string(),r.get_bit_size()))?,
        "writes":effects(value.writes(), |r| (r.get_id().0.to_string(),r.get_bit_size()))?,
        "immediates":effects(value.immediates(), |i| (i.get_value().to_string(),i.get_bit_size()))?,
        "loads":[], "stores":[], "expressions":expressions
    }))
}

fn number(sample: &BTreeMap<String, String>, name: &str) -> Result<BigUint, String> {
    sample
        .get(name)
        .ok_or_else(|| format!("Missing sample register {name}"))?
        .parse()
        .map_err(|e: num_bigint::ParseBigIntError| e.to_string())
}

fn execute(request: Request) -> Result<Value, String> {
    let program = &programs()?[request.program];
    let sample = &program.samples[request.sample];
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    for name in REGISTERS {
        context.write_register(&context.register(name)?, &number(sample, name)?, false)?;
    }
    let source = context.register(&program.source)?;
    let destination = context.register(&program.destination)?;
    let mut variables: Vec<(String, VariableHandle)> = Vec::new();
    for (bit, register, name, alias) in [
        (1, &source, &program.source, "source"),
        (2, &destination, &program.destination, "destination"),
    ] {
        if request.symbolic & bit != 0 && !variables.iter().any(|(key, _)| key == name) {
            variables.push((
                name.clone(),
                context.symbolize_register(register, alias.into())?,
            ));
        }
        if request.taint & bit != 0 {
            context.set_register_taint(register, true)?;
        }
    }
    let previous = context.register_ast(&destination)?;
    let code = program
        .code
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let text = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
            u8::from_str_radix(text, 16).map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut value = Instruction::new(&code)?;
    value.set_address(0x1000);
    let mut block = BasicBlock::from_instructions(&[value.clone()]);
    if matches!(request.entry, 2 | 3 | 5) {
        context.disassemble_block(&mut block, 0x1000)?;
        value = block.instructions()[0].clone();
    }
    let shared = Rc::new(RefCell::new(value));
    let block = Rc::new(RefCell::new(block));
    let faults = Rc::new(RefCell::new(Vec::<u32>::new()));
    let result = if matches!(request.entry, 4 | 5) {
        let (block, faults) = (block.clone(), faults.clone());
        context.on_register_read(CallbackId(100), move |owner, _| {
            let fault = if request.entry == 4 {
                owner.processing_block(&mut block.borrow_mut(), 0x1000)?
            } else {
                owner.build_semantics_block(&mut block.borrow_mut())?
            };
            faults.borrow_mut().push(fault as u32);
            Ok(())
        });
        let result = context
            .read_register(&context.register("x20")?, true)
            .map(|_| ());
        context.remove_callback(CallbackKind::RegisterRead, CallbackId(100))?;
        result
    } else {
        let result = match request.entry {
            0 => context.processing(&shared),
            1 => context.processing_block(&mut block.borrow_mut(), 0x1000),
            2 => context.build_semantics(&shared),
            _ => context.build_semantics_block(&mut block.borrow_mut()),
        };
        result.map(|fault| faults.borrow_mut().push(fault as u32))
    };
    let output = context.register_ast(&destination)?;
    let mut registers = serde_json::Map::new();
    for name in REGISTERS {
        let register = context.register(name)?;
        registers.insert(
            name.into(),
            json!([
                context.read_register(&register, false)?.to_string(),
                context.taint_engine()?.is_register_tainted(&register),
                node(&context.register_ast(&register)?)?
            ]),
        );
    }
    let observation = if matches!(request.entry, 1 | 3 | 4 | 5) {
        instruction(&block.borrow().instructions()[0])?
    } else {
        instruction(&shared.borrow())?
    };
    let previous_node = node(&previous)?;
    let mut reassignments = Vec::new();
    if !variables.is_empty() {
        for sample in program.samples.iter().take(3) {
            for (name, variable) in &variables {
                context.set_concrete_register_variable(variable, number(sample, name)?)?;
            }
            reassignments.push(
                json!({"source":sample[&program.source],"destination":sample[&program.destination],
                "previous":previous.evaluate().to_string(),"result":node(&output)?}),
            );
        }
    }
    Ok(
        json!({"error":result.err(), "faults":*faults.borrow(), "registers":registers,
        "instruction":observation,"previous":previous_node,"reassignments":reassignments}),
    )
}

/// Execute validated regression inputs, returning observations or the original invalid sentinel.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    serde_json::to_string(&execute(request)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_observe_a_live_vector_and_reassigned_dependencies() {
        let output =
            scenario(r#"{"program":7,"entry":0,"symbolic":3,"taint":2,"sample":4}"#.into())
                .unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(output["faults"], json!([0]));
        assert_eq!(
            output["registers"]["q1"][0],
            (0x11223344ffffffffffffffffffffffffu128).to_string()
        );
        assert_eq!(output["registers"]["q1"][1], true);
        assert_eq!(output["reassignments"].as_array().unwrap().len(), 3);
        assert_ne!(
            output["reassignments"][0]["result"][1],
            output["reassignments"][1]["result"][1]
        );
    }
}
