//! Real guest calls through the production ARM Context and unchanged libc image.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, stubs::aarch64::libc};
use ferriton_ast_foundation_core::Instruction;
use serde_json::{Value, json};
use std::{cell::RefCell, fmt::Write, rc::Rc};

enum Argument {
    Concrete(u64),
    Previous(usize),
}
struct Call {
    name: String,
    args: Vec<Argument>,
    symbolic: bool,
}
struct Request {
    base: u64,
    memory: Vec<(u64, Vec<u8>)>,
    calls: Vec<Call>,
    observe: Vec<(u64, usize)>,
}

fn decimal(text: &str) -> Option<u64> {
    (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    if text.len() > 4096 || !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let digit = |byte| match byte {
                b'0'..=b'9' => Some(byte - b'0'),
                b'a'..=b'f' => Some(byte - b'a' + 10),
                _ => None,
            };
            Some(digit(pair[0])? * 16 + digit(pair[1])?)
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn pair(value: &Value) -> Option<&[Value]> {
    let pair = value.as_array()?;
    (pair.len() == 2).then_some(pair.as_slice())
}

fn address(value: &Value) -> Option<u64> {
    let value = value.as_u64()?;
    (0x20000..0x40000).contains(&value).then_some(value)
}

fn parse(request: &str) -> Option<Request> {
    let fields: Value = serde_json::from_str(request).ok()?;
    let fields = fields.as_object()?;
    if fields.len() != 4 {
        return None;
    }
    let base = fields.get("base")?.as_u64()?;
    if ![0x4000, 0x8000].contains(&base) {
        return None;
    }
    let memory = fields.get("memory")?.as_array()?;
    let observe = fields.get("observe")?.as_array()?;
    let calls = fields.get("calls")?.as_array()?;
    if memory.len() > 16 || observe.len() > 16 || !(1..=16).contains(&calls.len()) {
        return None;
    }
    let memory = memory
        .iter()
        .map(|value| {
            let pair = pair(value)?;
            Some((address(&pair[0])?, bytes(pair[1].as_str()?)?))
        })
        .collect::<Option<Vec<_>>>()?;
    let observe = observe
        .iter()
        .map(|value| {
            let pair = pair(value)?;
            let size = pair[1].as_u64()?;
            (size <= 2048).then_some((address(&pair[0])?, size as usize))
        })
        .collect::<Option<Vec<_>>>()?;
    let calls = calls
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let fields = value.as_object()?;
            if fields.len() != 3 {
                return None;
            }
            let name = fields.get("name")?.as_str()?.to_owned();
            libc::symbol_address(base, &name)?;
            let symbolic = fields.get("symbolic")?.as_bool()?;
            let args = fields.get("args")?.as_array()?;
            if args.len() > 8 {
                return None;
            }
            let args = args
                .iter()
                .map(|value| {
                    let text = value.as_str()?;
                    if let Some(previous) = text.strip_prefix('@') {
                        let previous = decimal(previous)?;
                        (previous < index as u64).then_some(Argument::Previous(previous as usize))
                    } else {
                        Some(Argument::Concrete(decimal(text)?))
                    }
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Call {
                name,
                args,
                symbolic,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Request {
        base,
        memory,
        calls,
        observe,
    })
}

fn register_value(ctx: &mut ArmContext, name: &str) -> Result<u64, String> {
    let register = ctx.register(name)?;
    Ok(ctx
        .read_register(&register, false)?
        .iter_u64_digits()
        .next()
        .unwrap_or(0))
}

/// Execute bounded guest sequences and return the exact native observations.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.write_memory_area(arg.base, libc::CODE, false)?;
    for (address, data) in arg.memory {
        ctx.write_memory_area(address, &data, false)?;
    }
    let mut results = Vec::new();
    let mut returns = Vec::new();
    let mut kept = Vec::new();
    for call in arg.calls {
        for (name, value) in [("sp", 0x38000u64), ("x30", 0x1000)] {
            let register = ctx.register(name)?;
            ctx.write_register(&register, &value.into(), false)?;
        }
        for (index, argument) in call.args.into_iter().enumerate() {
            let value = match argument {
                Argument::Concrete(value) => value,
                Argument::Previous(index) => returns[index],
            };
            let register = ctx.register(&format!("x{index}"))?;
            ctx.write_register(&register, &value.into(), false)?;
            ctx.concretize_register(&register)?;
        }
        let result_register = ctx.register("x0")?;
        if call.symbolic {
            kept.push(ctx.symbolize_register(&result_register, "argument".into())?);
        }
        let mut pc = libc::symbol_address(arg.base, &call.name).ok_or("Missing fixture symbol")?;
        let (mut steps, mut fault, mut reason) = (0, 0u32, "budget");
        while steps < 8192 {
            if pc == 0x1000 {
                reason = "return";
                break;
            }
            if !(arg.base..arg.base + libc::CODE.len() as u64).contains(&pc) {
                reason = "outside-image";
                break;
            }
            let instruction = Rc::new(RefCell::new(Instruction::at(
                pc,
                &ctx.read_memory_area(pc, 4, false)?,
            )?));
            fault = ctx.processing(&instruction)? as u32;
            steps += 1;
            pc = register_value(&mut ctx, "pc")?;
            if fault != 0 {
                reason = "fault";
                break;
            }
        }
        let root = ctx.register_ast(&result_register)?;
        returns.push(register_value(&mut ctx, "x0")?);
        let registers = (0..31)
            .map(|index| {
                register_value(&mut ctx, &format!("x{index}")).map(|value| value.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        results.push(json!({"name": call.name, "registers": registers, "sp": register_value(&mut ctx, "sp")?.to_string(), "pc": pc.to_string(), "steps": steps, "fault": fault, "reason": reason, "root": [root.evaluate().to_string(), root.bitvector_size(), root.is_symbolized()], "paths": ctx.path_constraint_count()?}));
        if reason != "return" {
            break;
        }
    }
    let actual = ctx.read_memory_area(arg.base, libc::CODE.len(), false)?;
    let changed = actual
        .iter()
        .zip(libc::CODE)
        .enumerate()
        .filter_map(|(index, (actual, original))| {
            (actual != original).then_some(json!([index, actual]))
        })
        .collect::<Vec<_>>();
    let memory = arg
        .observe
        .into_iter()
        .map(|(address, size)| {
            Ok(json!([
                address,
                hex(&ctx.read_memory_area(address, size, false)?)
            ]))
        })
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(json!({"calls": results, "memory": memory, "image_changes": changed}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_references_require_an_earlier_call() {
        let request = |value| {
            format!(
                r#"{{"base":16384,"memory":[],"observe":[],"calls":[{{"name":"free","args":["{value}"],"symbolic":false}}]}}"#
            )
        };
        assert!(parse(&request("@0")).is_none());
        assert!(parse(&request("18446744073709551616")).is_none());
        assert!(parse(&request("18446744073709551615")).is_some());
    }

    #[test]
    fn real_pointer_call_executes_the_embedded_image() -> Result<(), String> {
        let result: Value = serde_json::from_str(&scenario(r#"{"base":16384,"memory":[[131072,"4665727269746f6e00"]],"observe":[[131072,9]],"calls":[{"name":"strlen","args":["131072"],"symbolic":false}]}"#.into())?).map_err(|error| error.to_string())?;
        assert_eq!(result["calls"][0]["reason"], "return");
        assert_eq!(result["calls"][0]["registers"][0], "8");
        assert_eq!(result["memory"][0][1], "4665727269746f6e00");
        Ok(())
    }
}
