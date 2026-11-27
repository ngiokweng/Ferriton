//! Direct public-consumer transport for the complete low-level AST graph API.
#![forbid(unsafe_code)]

use ferriton_ast_foundation_core::{AstContext, NodeHandle, extract_parents};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    case: u32,
    value: u32,
    width: u32,
    other: u32,
}

fn observe(request: Request) -> Result<Value, String> {
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    let leaf = AstContext::bitvector(&context, BigUint::from(request.value), request.width)?;
    let rhs = AstContext::bitvector(&context, BigUint::from(request.other), request.width)?;
    let parent = AstContext::binary(&context, BinaryOp::Add, &leaf, &leaf)?;
    let second = AstContext::binary(&context, BinaryOp::Sub, &leaf, &rhs)?;
    let number = |node: &NodeHandle| node.evaluate().to_string().parse::<u64>().unwrap_or(0);
    Ok(match request.case {
        0 => {
            let mut values = vec![leaf.parents().len()];
            leaf.set_parent(&parent);
            for _ in 0..5 {
                leaf.remove_parent(&parent);
                values.push(leaf.parents().len());
            }
            leaf.set_parent(&parent);
            values.push(leaf.parents().len());
            json!(values)
        }
        1 => {
            leaf.remove_parent(&parent);
            leaf.remove_parent(&parent);
            leaf.remove_parent(&second);
            leaf.set_parents([&parent, &second, &parent]);
            let first = leaf.parents().len();
            leaf.remove_parent(&parent);
            let next = leaf.parents().len();
            leaf.remove_parent(&second);
            json!([first, next, leaf.parents().len()])
        }
        2 => {
            let root = AstContext::unary(&context, UnaryOp::Not, &parent)?;
            leaf.remove_parent(&second);
            let labels = |revert| {
                extract_parents(&leaf, revert)
                    .iter()
                    .map(|node| {
                        if node.ptr_eq(&leaf) {
                            0
                        } else if node.ptr_eq(&parent) {
                            1
                        } else {
                            2
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let result = json!([labels(false), labels(true)]);
            drop(root);
            result
        }
        3 => {
            leaf.set_bitvector_size(request.other);
            let mut values = vec![
                u64::from(leaf.bitvector_size()),
                number(&leaf),
                u64::from(parent.bitvector_size()),
            ];
            leaf.init(false)?;
            values.extend([u64::from(leaf.bitvector_size()), number(&leaf)]);
            json!(values)
        }
        4 => {
            let hash = parent.get_hash();
            parent.children_mut()[1] = Some(rhs.clone());
            let mut values = vec![
                json!(leaf.parents().len()),
                json!(rhs.parents().len()),
                json!(number(&parent)),
                json!(u8::from(hash == parent.get_hash())),
            ];
            parent.init(false)?;
            values.extend([json!(number(&parent)), json!(rhs.parents().len())]);
            parent.children_mut().resize(4, None);
            values.extend([
                json!(parent.children().len()),
                json!(u8::from(parent.children()[3].is_none())),
            ]);
            parent.children_mut().resize(2, None);
            parent.children_mut().swap(0, 1);
            parent.init(false)?;
            values.push(json!(number(&parent)));
            parent.children_mut().clear();
            values.push(json!(parent.children().len()));
            json!(values)
        }
        5 => {
            let mut collected = context.borrow_mut().collect(&leaf);
            let first = collected.ptr_eq(&leaf);
            let level = collected.level();
            for _ in 0..request.other {
                collected = AstContext::unary(&context, UnaryOp::Not, &collected)?;
            }
            let same = context.borrow_mut().collect(&collected);
            context.borrow_mut().garbage();
            json!([
                u32::from(first),
                level,
                u32::from(collected.ptr_eq(&same)),
                same.level()
            ])
        }
        6 => {
            let root = AstContext::binary(&context, BinaryOp::Add, &parent, &second)?;
            let order = extract_parents(&leaf, false);
            let pos = |node: &NodeHandle| order.iter().position(|candidate| candidate.ptr_eq(node));
            json!([
                order.len(),
                usize::from(pos(&leaf) < pos(&parent)),
                usize::from(pos(&leaf) < pos(&second)),
                usize::from(pos(&parent) < pos(&root)),
                usize::from(pos(&second) < pos(&root))
            ])
        }
        7 => {
            let first = {
                let temporary = AstContext::unary(&context, UnaryOp::Not, &leaf)?;
                let count = leaf.parents().len();
                drop(temporary);
                count
            };
            let mut values = vec![first, leaf.parents().len()];
            let replacement =
                AstContext::bitvector(&context, BigUint::from(request.other), request.width)?;
            parent.set_child(0, Some(&replacement))?;
            values.extend([leaf.parents().len(), replacement.parents().len()]);
            parent.set_child(1, Some(&replacement))?;
            values.extend([leaf.parents().len(), replacement.parents().len()]);
            json!(values)
        }
        8 => {
            parent.children_mut().clear();
            parent.children_mut().push(Some(leaf));
            let error = parent.init(false).err();
            parent.children_mut().push(Some(rhs));
            parent.init(false)?;
            json!([
                error,
                json!(number(&parent)),
                json!(parent.children().len())
            ])
        }
        _ => json!("invalid request"),
    })
}

/// Observe native-compatible graph operations; malformed JSON returns the transport sentinel.
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(request) = serde_json::from_str::<Request>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    if request.case > 8
        || !(1..=512).contains(&request.width)
        || (request.case == 5 && request.other > 10000)
    {
        return Ok("\"invalid request\"".into());
    }
    Ok(observe(request)?.to_string())
}

#[cfg(test)]
mod tests {
    use super::scenario;

    #[test]
    fn parent_multiplicity_and_raw_children_match_native() {
        assert_eq!(
            scenario(r#"{"case":0,"value":7,"width":8,"other":3}"#.into()).unwrap(),
            "[2,2,2,1,1,1,2]"
        );
        assert_eq!(
            scenario(r#"{"case":4,"value":7,"width":8,"other":3}"#.into()).unwrap(),
            "[2,1,14,1,10,2,4,1,10,0]"
        );
    }

    #[test]
    fn traversal_orders_chain_and_cached_width_is_independent() {
        assert_eq!(
            scenario(r#"{"case":2,"value":7,"width":8,"other":3}"#.into()).unwrap(),
            "[[0,1,2],[2,1,0]]"
        );
        assert_eq!(
            scenario(r#"{"case":3,"value":7,"width":8,"other":513}"#.into()).unwrap(),
            "[513,7,8,8,7]"
        );
    }
}
