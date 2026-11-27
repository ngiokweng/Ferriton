//! Observe the binding-free CPU decoders with the pinned Capstone implementation.
#![forbid(unsafe_code)]

use serde_json::{Value, json};

/// Decode independent buffers on fresh CPUs and return native-shaped fields and errors.
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(value) = serde_json::from_str::<Value>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let Some(arch @ ("aarch64" | "arm32" | "thumb")) = value["arch"].as_str() else {
        return Ok("\"invalid request\"".into());
    };
    let Some(buffers) = value["buffers"].as_array() else {
        return Ok("\"invalid request\"".into());
    };
    let mut results = Vec::with_capacity(buffers.len());
    for buffer in buffers {
        let mut operation = buffer.clone();
        operation["op"] = json!("decode");
        let mut operations = Vec::with_capacity(2);
        if arch == "thumb" {
            operations.push(json!({"op": "thumb", "value": true}));
        }
        operations.push(operation);
        let encoded = json!({"ops": operations}).to_string();
        let output = if arch == "aarch64" {
            ferriton_aarch64_core::scenario(encoded)?
        } else {
            ferriton_arm32_core::scenario(encoded)?
        };
        let rows: Vec<Value> = serde_json::from_str(&output).map_err(|e| e.to_string())?;
        results.push(rows.last().cloned().ok_or("missing decoder result")?);
    }
    serde_json::to_string(&results).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_buffers_reach_native_errors_and_valid_decode() {
        let output = scenario(
            json!({"arch":"aarch64", "buffers":[
                {"code":""}, {"code":"00"}, {"code":"1f2003d5", "address":"0xfffffffffffffff0"},
                {"code":"1f2003d500112233"}
            ]})
            .to_string(),
        )
        .unwrap();
        let rows: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(
            rows[0]["error"],
            "AArch64Cpu::disassembly(): Opcode and opcodeSize must be definied."
        );
        assert!(rows[1]["error"].is_string());
        assert_eq!(rows[2]["disassembly"], "nop");
        assert_eq!(rows[2]["address"], "0xfffffffffffffff0");
        assert_eq!(rows[3]["code"], "1f2003d5");
        assert_eq!(rows[3]["size"], 4);
    }

    #[test]
    fn thumb_and_invalid_requests_keep_their_contract() {
        assert_eq!(scenario("null".into()).unwrap(), "\"invalid request\"");
        assert_eq!(scenario("{}".into()).unwrap(), "\"invalid request\"");
        let output =
            scenario(json!({"arch":"thumb", "buffers":[{"code":"00bf"}]}).to_string()).unwrap();
        let rows: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(rows[0]["disassembly"], "nop");
        assert_eq!(rows[0]["thumb"], true);
        let header = include_str!("../../vendor/capstone-sys/capstone/include/capstone/capstone.h");
        assert!(header.contains("#define CS_VERSION_EXTRA 7"));
    }
}
