//! Public native-compatible vector slot editing and effect comparator observations.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Immediate;
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    case: u32,
    position: usize,
    end: usize,
    base: u64,
}

fn observe(request: Request) -> Result<Value, String> {
    let mut block = BasicBlock::new();
    for index in 0..3 {
        let mut instruction = Instruction::default();
        instruction.set_address(request.base.wrapping_add(index * 16));
        instruction.set_size(index as u32);
        instruction.set_thumb(index % 2 == 0);
        block.instructions_mut().push(instruction);
    }
    let mut source = Instruction::default();
    source.set_address(request.base.wrapping_add(100));
    source.set_size(17);
    let mut known_thumb = 3;
    match request.case {
        0 => {
            block.replace_instruction(request.position, &source);
        }
        1 => {
            block.insert_instruction(request.position, &source);
        }
        2 => {
            block.erase_instructions(request.position..request.end);
        }
        3 => {
            block.resize_instructions(request.end);
            known_thumb = block.size();
        }
        4 => {
            let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
            let first = AstContext::bitvector(&context, request.base.into(), 64)?;
            let second = AstContext::bitvector(&context, request.base.into(), 64)?;
            let third = AstContext::bitvector(&context, request.base.into(), 64)?;
            let immediate = Immediate::new(request.position as u64, 8)?;
            for node in [
                Some(&second),
                Some(&first),
                Some(&third),
                None,
                Some(&first),
            ] {
                source.immediates_mut().insert(&immediate, node);
            }
            let entries = source.immediates().entries_by_address();
            let identities = entries
                .iter()
                .map(|entry| entry.node().map(|node| node.identity()))
                .collect::<Vec<_>>();
            let ordered = identities.windows(2).all(|pair| pair[0] < pair[1]);
            return Ok(json!([
                entries.len(),
                usize::from(ordered),
                usize::from(identities[0].is_none())
            ]));
        }
        _ => return Ok(json!("invalid request")),
    }
    Ok(json!(
        block
            .instructions()
            .iter()
            .enumerate()
            .map(|(index, instruction)| {
                json!([
                    instruction.address(),
                    json!(instruction.size()),
                    json!((index < known_thumb).then(|| instruction.is_thumb()))
                ])
            })
            .collect::<Vec<_>>()
    ))
}

/// Observe initialized native vector slots; reject malformed or unsafe transport inputs.
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(request) = serde_json::from_str::<Request>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    if request.case > 4
        || request.position > 3
        || request.end > 6
        || (request.case == 0 && request.position == 3)
        || (request.case == 2 && !(request.position <= request.end && request.end <= 3))
    {
        return Ok("\"invalid request\"".into());
    }
    Ok(observe(request)?.to_string())
}

#[cfg(test)]
mod tests {
    use super::scenario;

    #[test]
    fn insertion_and_assignment_keep_destination_flags() {
        assert_eq!(
            scenario(r#"{"case":1,"position":1,"end":0,"base":0}"#.into()).unwrap(),
            "[[0,0,true],[100,17,false],[16,1,true],[32,2,null]]"
        );
        assert_eq!(
            scenario(r#"{"case":0,"position":2,"end":0,"base":0}"#.into()).unwrap(),
            "[[0,0,true],[16,1,false],[100,17,true]]"
        );
    }

    #[test]
    fn erasure_and_resize_match_default_and_slot_semantics() {
        assert_eq!(
            scenario(r#"{"case":2,"position":0,"end":2,"base":0}"#.into()).unwrap(),
            "[[32,2,true]]"
        );
        assert_eq!(
            scenario(r#"{"case":3,"position":0,"end":4,"base":0}"#.into()).unwrap(),
            "[[0,0,true],[16,1,false],[32,2,true],[0,0,false]]"
        );
    }
}
