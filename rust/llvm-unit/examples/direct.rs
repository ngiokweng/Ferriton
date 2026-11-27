//! Observe the production direct converter APIs in the native probe's exact format.
use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{AstContext, NodeHandle, NodeType, print_node, search};
use ferriton_llvm_core::{LiftingToLlvm, LlvmContext, LlvmToTriton, TritonToLlvm, parse_ir};
use ferriton_numeric_core::BinaryOp;
use std::io::Write;

fn snapshot(node: Option<&NodeHandle>) -> Result<(), String> {
    let Some(node) = node else {
        println!("null");
        return Ok(());
    };
    println!(
        "{}\n{}\n{}\n{},{},{},{},{}",
        print_node(node)?,
        node.evaluate(),
        node.get_hash(),
        node.level(),
        node.bitvector_size(),
        node.node_type() as u32,
        u8::from(node.is_symbolized()),
        u8::from(node.is_logical())
    );
    for n in search(node, Some(NodeType::Variable))? {
        let variable = n.symbolic_variable().ok_or("missing probe variable")?;
        print!("{},", variable.borrow().get_id());
    }
    println!();
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let mode = args.get(1).ok_or("missing mode")?;
    let input = args.get(2).ok_or("missing input")?;
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let ast = ctx.ast_context();
    let llvm = LlvmContext::create();
    let mut owners = Vec::new();
    if mode == "forward" || mode == "stream" {
        let vx = ctx.new_symbolic_variable(8, "x".into())?;
        let vy = ctx.new_symbolic_variable(8, "y".into())?;
        let x = AstContext::variable(&ast, vx)?;
        let y = AstContext::variable(&ast, vy)?;
        let node = AstContext::binary(&ast, BinaryOp::Add, &y, &x)?;
        if mode == "forward" {
            let mut converter = TritonToLlvm::new(&llvm);
            for name in &args[3..] {
                converter.convert(&node, name, input == "1")?;
            }
            let tail = AstContext::binary(&ast, BinaryOp::Sub, &x, &y)?;
            converter.convert(&tail, "tail", false)?;
            print!("{}", converter.module().print_to_string().to_string_lossy());
        } else {
            let lifter = LiftingToLlvm;
            let mut stream = b"prefix\n".to_vec();
            let address = &stream as *const Vec<u8>;
            let first = std::ptr::eq(
                lifter.lift_to(&mut stream, &node, &args[3], false)?,
                address,
            );
            let expression = ctx.new_expression(Some(&node), String::new())?;
            let second = std::ptr::eq(
                lifter.lift_expression_to(&mut stream, &expression, &args[3], true)?,
                address,
            );
            println!("{}", u8::from(first && second));
            std::io::stdout()
                .write_all(&stream)
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if mode == "ast" {
        let variable = ctx.new_symbolic_variable(8, "existing".into())?;
        let node = AstContext::variable(&ast, variable.clone())?;
        ctx.set_concrete_variable_value(&variable, 37u8.into())?;
        owners.push(Some(node));
    }
    let text = std::fs::read_to_string(input).map_err(|e| e.to_string())?;
    let module = parse_ir(&llvm, &text)?;
    let mut allocator = |width, name: &str| {
        let variable = ctx.new_symbolic_variable(width, name.into())?;
        AstContext::variable(&ast, variable)
    };
    {
        let mut converter = if mode == "ast" {
            LlvmToTriton::new(ast.clone())
        } else {
            LlvmToTriton::with_allocator(ast.clone(), &mut allocator)
        };
        for name in &args[3..] {
            let (function_name, selected) = name
                .split_once(':')
                .map_or((name.as_str(), None), |(a, b)| (a, Some(b)));
            let result = if mode == "value" || mode == "instruction" {
                let function = module
                    .get_function(function_name)
                    .ok_or("missing probe function")?;
                let block = function.get_first_basic_block().ok_or("missing entry")?;
                let terminator = block.get_terminator().ok_or("missing terminator")?;
                let mut value = None;
                if let Some(selected) = selected {
                    for block in function.get_basic_blocks() {
                        for instruction in block.get_instructions() {
                            if instruction
                                .get_name()
                                .is_some_and(|n| n.to_bytes() == selected.as_bytes())
                            {
                                value = Some(
                                    inkwell::values::BasicValueEnum::try_from(
                                        inkwell::values::AnyValue::as_any_value_enum(&instruction),
                                    )
                                    .map_err(|_| "non-basic probe instruction")?,
                                );
                            }
                        }
                    }
                    for argument in function.get_param_iter() {
                        if argument.get_name().to_bytes() == selected.as_bytes() {
                            value = Some(argument);
                        }
                    }
                }
                if let Some(value) = value {
                    converter.convert_value(value)
                } else if mode == "instruction" {
                    converter.convert_instruction(terminator)
                } else {
                    converter.convert_value(
                        terminator
                            .get_operand(0)
                            .and_then(|v| v.value())
                            .ok_or("missing return")?,
                    )
                }
            } else {
                converter.convert_module(&module, function_name)
            };
            match result {
                Ok(node) => {
                    snapshot(node.as_ref())?;
                    owners.push(node);
                }
                Err(error) => println!("error:{error}"),
            }
        }
    }
    for id in ctx.symbolic_variables()?.into_keys() {
        print!("{id},");
    }
    println!(
        "\n{}",
        ctx.new_symbolic_variable(8, String::new())?
            .borrow()
            .get_id()
    );
    Ok(())
}
