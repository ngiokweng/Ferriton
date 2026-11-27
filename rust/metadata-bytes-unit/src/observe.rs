//! Typed calls to production metadata APIs; expected results come from native C++.
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, PathConstraint, SymbolicExpression, duplicate,
    lift_to_python_bytes, lift_to_smt_bytes, print_node_bytes,
};
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

fn snapshot(
    variables: BTreeMap<usize, ferriton_ast_foundation_core::VariableHandle>,
    expressions: std::collections::HashMap<u64, ferriton_ast_foundation_core::ExpressionHandle>,
    event: u8,
) -> Vec<u8> {
    let mut output = vec![event, b'\n'];
    for (id, variable) in variables {
        let variable = variable.borrow();
        output.extend_from_slice(
            format!(
                "v:{id}:{}:{}:{}:",
                variable.get_type() as u32,
                variable.get_origin(),
                variable.alias_bytes().len()
            )
            .as_bytes(),
        );
        output.extend_from_slice(variable.alias_bytes());
        output.push(b'\n');
    }
    let entries = expressions.into_iter().collect::<BTreeMap<_, _>>();
    for (id, expression) in entries {
        let comment = expression.comment_bytes();
        output.extend_from_slice(format!("e:{id}:{}:", comment.len()).as_bytes());
        output.extend_from_slice(&comment);
        output.push(b'\n');
    }
    output.extend_from_slice(b".\n");
    output
}

pub(super) fn observe(
    bytes: Vec<u8>,
    mode: u32,
    family: u32,
) -> Result<BTreeMap<String, String>, String> {
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    context.borrow_mut().set_representation(mode)?;
    let mut result = BTreeMap::new();
    let mut put = |key: &str, bytes: &[u8]| {
        result.insert(key.into(), super::hex(bytes));
    };
    match family {
        0 => {
            let node = AstContext::string_bytes(&context, bytes);
            put("payload", &node.string_bytes()?);
            put("text", &print_node_bytes(&node)?);
            put("hash", node.get_hash().to_string().as_bytes());
            put("copy", &print_node_bytes(&duplicate(&node, false)?)?);
        }
        1 => {
            let mut variable =
                SymbolicVariable::new(VariableKind::Undefined, 0, 0, 8, String::new())?;
            variable.set_alias_bytes(bytes.clone());
            variable.set_comment_bytes(bytes);
            put("alias", variable.alias_bytes());
            put("comment", variable.comment_bytes());
            put("variable", &variable.render_bytes());
            let node = AstContext::variable(&context, Rc::new(RefCell::new(variable)))?;
            put("node", &print_node_bytes(&node)?);
            put(
                "declaration",
                &print_node_bytes(&AstContext::declare(&context, &node)?)?,
            );
            let equal = AstContext::equal(&context, &node, &node)?;
            put(
                "forall",
                &print_node_bytes(&AstContext::forall(
                    &context,
                    std::slice::from_ref(&node),
                    &equal,
                )?)?,
            );
        }
        2 => {
            let node = AstContext::bitvector(&context, 42u32.into(), 8)?;
            let expression = SymbolicExpression::new(Some(node), 0, 2, String::new());
            expression.set_comment_bytes(bytes.clone());
            expression.set_disassembly_bytes(bytes);
            put("comment", &expression.comment_bytes());
            put("disassembly", &expression.disassembly_bytes());
            put("formatted", &expression.formatted_expression_bytes()?);
            put("formatted_comment", &expression.formatted_comment_bytes()?);
            let copy = expression.copy_construct();
            put("copy_disassembly", &copy.disassembly_bytes());
            put("copy_comment", &copy.comment_bytes());
            put(
                "python",
                &lift_to_python_bytes(&context, Some(&expression), true)?,
            );
            put(
                "smt",
                &lift_to_smt_bytes(&context, Some(&expression), false, true)?,
            );
        }
        3 => {
            let mut instruction = Instruction::default();
            instruction.set_address(0x4000);
            instruction.set_disassembly_bytes(bytes);
            let node = AstContext::bitvector(&context, 42u32.into(), 8)?;
            let expression = SymbolicExpression::new(Some(node), 0, 2, String::new());
            instruction.add_symbolic_expression(Some(&expression))?;
            put("instruction", &instruction.render_bytes());
            put("disassembly", instruction.disassembly_bytes());
            put("writeback", &expression.disassembly_bytes());
            let mut block = BasicBlock::new();
            block.add(&instruction);
            block.add(&instruction);
            put("block", &block.render_bytes());
            put("copy", &instruction.clone().render_bytes());
        }
        4 => {
            let mut path = PathConstraint::new();
            path.set_comment_bytes(bytes);
            let copy = path.clone();
            path.set_comment("changed".into());
            put("copy", copy.comment_bytes());
            put("original", path.comment_bytes());
        }
        5 => {
            let node = AstContext::string_bytes(&context, bytes);
            let output = ferriton_ast_foundation_core::lift_to_dot_bytes(Some(&node))?;
            let marker = format!("\n{} ", node.identity()).into_bytes();
            let index = output
                .windows(marker.len())
                .position(|part| part == marker)
                .ok_or("missing Rust DOT root")?;
            let mut canonical = output[..index + 1].to_vec();
            canonical.extend_from_slice(b"ROOT");
            canonical.extend_from_slice(&output[index + marker.len() - 1..]);
            put("dot", &canonical);
        }
        6 => {
            use ferriton_arm_context_core::{Architecture, ArmContext};
            let mut owner = ArmContext::new();
            owner.set_architecture(Architecture::Aarch64);
            owner.set_ast_representation_mode(mode)?;
            let ast = owner.ast_context();
            let variable = owner.new_symbolic_variable(8, String::new())?;
            let node = AstContext::variable(&ast, variable)?;
            let one = AstContext::bitvector(&ast, 1u8.into(), 8)?;
            let value =
                AstContext::binary(&ast, ferriton_numeric_core::BinaryOp::Add, &node, &one)?;
            let inner = AstContext::zx(&ast, 8, &value)?;
            let root = AstContext::sx(&ast, 8, &inner)?;
            owner.set_mode(ferriton_modes_core::Mode::AstOptimizations, true);
            let expression = owner.new_expression_bytes(Some(&root), bytes.clone())?;
            put("ids", expression.id().to_string().as_bytes());
            put("main_comment", &expression.comment_bytes());
            let expressions = owner.symbolic_expressions()?;
            let zero = expressions
                .get(&0)
                .ok_or("Expected first auxiliary expression")?;
            let one = expressions
                .get(&1)
                .ok_or("Expected second auxiliary expression")?;
            put("aux_zero", &zero.comment_bytes());
            put("aux_one", &one.comment_bytes());
            let mut instruction = Instruction::default();
            instruction.set_address(0x4000);
            instruction.set_disassembly_bytes(bytes);
            instruction.add_symbolic_expression(Some(&expression))?;
            put("address", expression.address().to_string().as_bytes());
            put("disassembly", &expression.disassembly_bytes());
            put("aux_disassembly", &zero.disassembly_bytes());
            put("formatted", &expression.formatted_expression_bytes()?);
        }
        7..=9 => {
            use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
            use ferriton_ast_foundation_core::MemoryAccess;
            let mut owner = ArmContext::new();
            owner.set_architecture(Architecture::Aarch64);
            owner.set_ast_representation_mode(mode)?;
            let reg = owner.register("x0")?;
            let mut memory = MemoryAccess::new(0x1000, 2)?;
            owner.write_register(&reg, &37u8.into(), false)?;
            owner.write_memory(&memory, &0x1234u32.into(), false)?;
            owner.set_mode(ferriton_modes_core::Mode::AlignedMemory, true);
            let trace = Rc::new(RefCell::new(Vec::new()));
            let symbolic_trace = trace.clone();
            owner.on_symbolic_simplification(CallbackId(0), move |current, node| {
                symbolic_trace.borrow_mut().extend_from_slice(&snapshot(
                    current.symbolic_variables()?,
                    current.symbolic_expressions()?,
                    b'S',
                ));
                Ok(node.cloned())
            });
            let write_trace = trace.clone();
            if family == 7 {
                owner.on_register_write(CallbackId(1), move |current, _, _| {
                    write_trace.borrow_mut().extend_from_slice(&snapshot(
                        current.symbolic_variables()?,
                        current.symbolic_expressions()?,
                        b'W',
                    ));
                    Ok(())
                });
                let variable = owner.symbolize_register_bytes(&reg, bytes)?;
                put("alias", variable.borrow().alias_bytes());
                put(
                    "value",
                    owner
                        .concrete_variable_value(&variable)?
                        .to_string()
                        .as_bytes(),
                );
            } else {
                owner.on_memory_write(CallbackId(1), move |current, _, _| {
                    write_trace.borrow_mut().extend_from_slice(&snapshot(
                        current.symbolic_variables()?,
                        current.symbolic_expressions()?,
                        b'W',
                    ));
                    Ok(())
                });
                if family == 8 {
                    let mut instruction = Instruction::default();
                    instruction.set_address(0x4000);
                    instruction.set_disassembly_bytes(bytes.clone());
                    let instruction = Rc::new(RefCell::new(instruction));
                    let root = AstContext::bitvector(&owner.ast_context(), 0x1234u32.into(), 16)?;
                    let expression = owner.create_memory_expression_bytes(
                        &instruction,
                        &root,
                        &memory,
                        bytes,
                    )?;
                    put("comment", &expression.comment_bytes());
                    put("instruction", &instruction.borrow().render_bytes());
                    put(
                        "attached",
                        instruction
                            .borrow()
                            .expressions()
                            .len()
                            .to_string()
                            .as_bytes(),
                    );
                } else {
                    let variable = owner.symbolize_memory_bytes(&mut memory, bytes)?;
                    put("alias", variable.borrow().alias_bytes());
                    put(
                        "value",
                        owner
                            .concrete_variable_value(&variable)?
                            .to_string()
                            .as_bytes(),
                    );
                }
            }
            put("trace", &trace.borrow());
            put(
                "final",
                &snapshot(
                    owner.symbolic_variables()?,
                    owner.symbolic_expressions()?,
                    b'F',
                ),
            );
        }
        _ => return Err("unknown metadata family".into()),
    }
    Ok(result)
}
