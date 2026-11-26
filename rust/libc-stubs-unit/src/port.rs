//! Full ARM libc-stubs observations using the binding-free production module.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{
    Architecture, ArmContext,
    stubs::{StubImage, aarch64::libc},
};
use ferriton_ast_foundation_core::Instruction;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, fmt::Write, rc::Rc};

struct Request {
    op: String,
    index: usize,
    size: usize,
    name: String,
    base: u64,
    value: u32,
    data: Vec<u8>,
    symbolic: bool,
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    let mut input = text.bytes().peekable();
    let mut output = Vec::new();
    while let Some(first) = input.next() {
        if b" \t\r\n\x0b\x0c".contains(&first) {
            continue;
        }
        let a = char::from(first).to_digit(16)?;
        let b = char::from(input.next()?).to_digit(16)?;
        output.push((a * 16 + b) as u8);
    }
    Some(output)
}

fn hex(data: &[u8]) -> String {
    let mut text = String::with_capacity(data.len() * 2);
    for byte in data {
        // String's formatting writer cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(request).ok()?;
    if fields.len() != 8 {
        return None;
    }
    let string = |name| serde_json::from_str::<String>(fields.get(name)?.get()).ok();
    let number = |name| {
        let n = fields.get(name)?.get().parse::<i64>().ok()?;
        (0..=65536).contains(&n).then_some(n as usize)
    };
    let base = string("base")?;
    if base.is_empty() || !base.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let parsed = Request {
        op: string("op")?,
        index: number("index")?,
        size: number("size")?,
        name: string("name")?,
        base: base.parse().ok()?,
        value: number("value")? as u32,
        data: bytes(&string("input")?)?,
        symbolic: serde_json::from_str(fields.get("symbolic")?.get()).ok()?,
    };
    if parsed.data.len() > 128
        || !["catalog", "slice", "lookup", "patch", "run"].contains(&parsed.op.as_str())
    {
        return None;
    }
    if parsed.op == "run"
        && (![
            "strlen", "memcpy", "memset", "strcmp", "abs", "ffs", "atoi", "toupper",
        ]
        .contains(&parsed.name.as_str())
            || ![0x4000, 0x8000].contains(&parsed.base)
            || parsed.value > 127)
    {
        return None;
    }
    Some(parsed)
}

fn slice(data: &[u8], start: usize, size: usize) -> &[u8] {
    &data[start.min(data.len())..start.saturating_add(size).min(data.len())]
}

fn catalog(image: &StubImage) -> Vec<Value> {
    image
        .symbols
        .iter()
        .map(|(name, offset)| json!([name, offset.to_string()]))
        .collect()
}

fn run(arg: &Request, image: &StubImage) -> Result<String, String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.write_memory_area(arg.base, &image.code, false)?;
    let mut input = arg.data.clone();
    input.push(0);
    ctx.write_memory_area(0x20000, &input, false)?;
    ctx.write_memory_area(0x21000, &[0x55; 144], false)?;
    for (name, value) in [("sp", 0x30000u64), ("x30", 0x1000)] {
        let register = ctx.register(name)?;
        ctx.write_register(&register, &value.into(), false)?;
    }
    let args = match arg.name.as_str() {
        "memcpy" => [0x21000, 0x20000, arg.data.len() as u64],
        "memset" => [0x21000, u64::from(arg.value), arg.data.len() as u64],
        "abs" | "ffs" | "toupper" => [u64::from(arg.value), 0, 0],
        _ => [0x20000, 0x20000, arg.data.len() as u64],
    };
    for (index, value) in args.into_iter().enumerate() {
        let register = ctx.register(&format!("x{index}"))?;
        ctx.write_register(&register, &value.into(), false)?;
    }
    let result_register = ctx.register("x0")?;
    let _input = if arg.symbolic && ["abs", "ffs", "toupper"].contains(&arg.name.as_str()) {
        Some(ctx.symbolize_register(&result_register, "argument".into())?)
    } else {
        None
    };
    let pc_register = ctx.register("pc")?;
    let mut pc = image
        .symbol_address(arg.base, &arg.name)
        .ok_or("Missing fixture symbol")?;
    let (mut steps, mut fault) = (0, 0);
    while pc != 0x1000 && steps < 4096 {
        let instruction = Rc::new(RefCell::new(Instruction::at(
            pc,
            &ctx.read_memory_area(pc, 4, false)?,
        )?));
        fault = ctx.processing(&instruction)? as u32;
        steps += 1;
        pc = ctx
            .read_register(&pc_register, false)?
            .iter_u64_digits()
            .next()
            .unwrap_or(0);
        if fault != 0 {
            break;
        }
    }
    let root = ctx.register_ast(&result_register)?;
    Ok(format!(
        "{{\"result\":\"{}\",\"symbolic\":\"{}\",\"symbolized\":{},\"output\":\"{}\",\"pc\":\"{}\",\"steps\":{},\"fault\":{},\"paths\":{},\"image\":{}}}",
        ctx.read_register(&result_register, false)?,
        root.evaluate(),
        root.is_symbolized(),
        hex(&ctx.read_memory_area(0x21000, 144, false)?),
        pc,
        steps,
        fault,
        ctx.path_constraint_count()?,
        ctx.read_memory_area(arg.base, image.code.len(), false)? == image.code
    ))
}

/// Observe `request` through the complete production stub module; return native JSON or errors.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let output = match arg.op.as_str() {
        "catalog" => json!([
            libc::CODE.len(),
            libc::SYMBOLS
                .iter()
                .map(|&(name, offset)| json!([name, offset.to_string()]))
                .collect::<Vec<_>>()
        ]),
        "slice" => json!(hex(slice(libc::CODE, arg.index, arg.size))),
        "lookup" => json!(libc::symbol_address(arg.base, &arg.name).map(|value| value.to_string())),
        "patch" => {
            let mut image = StubImage::aarch64_libc();
            let original = image.clone();
            if let Some(byte) = image.code.get_mut(arg.index) {
                *byte = arg.value as u8;
            }
            image.symbols.insert(arg.name.clone(), arg.size as u64);
            json!([
                hex(slice(&image.code, arg.index, 8)),
                arg.size.to_string(),
                hex(slice(&original.code, arg.index, 8)),
                catalog(&image)
            ])
        }
        "run" => return run(&arg, &StubImage::aarch64_libc()),
        _ => return Ok("\"invalid request\"".into()),
    };
    Ok(output.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_matches_python_pair_and_whitespace_rules() {
        assert_eq!(bytes(" 00\tff\n7F "), Some(vec![0, 255, 127]));
        for invalid in ["a b", "0", "é0", "gg", "0 0"] {
            assert_eq!(bytes(invalid), None);
        }
    }

    #[test]
    fn bounded_slices_retain_empty_and_end_behavior() {
        assert_eq!(slice(&[1, 2, 3], 2, usize::MAX), &[3]);
        assert!(slice(&[1, 2, 3], 10, 5).is_empty());
        assert!(slice(&[1, 2, 3], 0, 0).is_empty());
    }
}
