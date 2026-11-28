//! Diagnostics only: compile the exact adapter functions against a fixed SDK snapshot.
#[path = "ast.rs"]
mod ast;
#[path = "libc.rs"]
mod libc;
use std::{hint::black_box, time::Instant};
use serde_json::{Value, json};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let name = args.get(1).ok_or("Specify libc or ast")?;
    let corpus = args.get(2).ok_or("Specify the unchanged cases.jsonl")?;
    let repeats = args.get(3).map(|n| n.parse::<usize>()).transpose().map_err(|e| e.to_string())?.unwrap_or(3);
    let call: fn(String) -> Result<String, String> = match name.as_str() { "libc" => libc::scenario, "ast" => ast::scenario, _ => return Err("Unknown workload".into()) };
    let cases: Vec<Value> = std::fs::read_to_string(corpus).map_err(|e| e.to_string())?.lines().map(serde_json::from_str).collect::<Result<_,_>>().map_err(|e| e.to_string())?;
    for (index, case) in cases.iter().enumerate() {
        let input = case["args"][0].as_str().ok_or("Missing request")?.to_owned();
        let actual = match call(input) { Ok(value) => json!({"ok":value}), Err(error) => json!({"error":error}) };
        let expected = if let Some(value) = case.get("ok") { json!({"ok":value}) } else { json!({"error":case["error"]}) };
        if actual != expected { return Err(format!("{name} case {index} differs: {actual} vs {expected}")); }
    }
    ferriton_profile::reset();
    let mut samples = Vec::new();
    for _ in 0..repeats {
        let start = Instant::now();
        for case in &cases {
            black_box(call(black_box(case["args"][0].as_str().ok_or("Missing request")?.to_owned()))?);
        }
        samples.push(start.elapsed().as_nanos() as u64);
    }
    println!("{}", json!({"passed":true,"workload":name,"cases":cases.len(),"repeats":repeats,"samples_ns":samples,"stages":ferriton_profile::rows(),"bridge_included":false}));
    Ok(())
}
