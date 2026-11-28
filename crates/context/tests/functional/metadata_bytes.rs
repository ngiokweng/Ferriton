//! Owner and callback-scoped byte metadata preserve output and staged allocation.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, NodeType};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    owner
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|part| part == needle)
}

#[test]
fn owner_and_scoped_lifters_preserve_alias_comments_disassembly_and_representation()
-> Result<(), String> {
    let mut owner = context();
    let alias = vec![0xff, 0, b'x'];
    let comment = vec![0x80, 0, b'c'];
    let disassembly = vec![0xfe, 0, b'd'];
    let variable = owner.new_symbolic_variable_bytes(8, alias.clone())?;
    assert!(Rc::ptr_eq(
        &owner.symbolic_variable_by_name_bytes(&alias)?,
        &variable
    ));
    assert!(owner.symbolic_variable_by_name("�\0x").is_err());
    let root = AstContext::variable(&owner.ast_context(), variable)?;
    let expression = owner.new_expression_bytes(Some(&root), comment.clone())?;
    expression.set_disassembly_bytes(disassembly.clone());
    owner.set_ast_representation_mode(2)?;
    let python = owner.lift_to_python_bytes(Some(&expression), true)?;
    let smt = owner.lift_to_smt_bytes(Some(&expression), false, true)?;
    for output in [&python, &smt] {
        assert!(contains(output, &alias));
        assert!(contains(output, &comment));
        assert!(contains(output, &disassembly));
    }
    assert_eq!(owner.ast_representation_mode(), 2);
    assert!(
        owner
            .lift_to_python(Some(&expression), true)
            .unwrap_err()
            .contains("use the bytes API")
    );
    let dot = owner.lift_expression_to_dot_bytes(Some(&expression))?;
    assert!(contains(&dot, &disassembly));

    let called = Rc::new(Cell::new(false));
    let observed = called.clone();
    owner.on_register_read(CallbackId(0), move |scoped, _| {
        assert_eq!(
            scoped.lift_to_python_bytes(Some(&expression), true)?,
            python
        );
        assert_eq!(
            scoped.lift_to_smt_bytes(Some(&expression), false, true)?,
            smt
        );
        assert!(contains(
            &scoped.lift_expression_to_dot_bytes(Some(&expression))?,
            &disassembly
        ));
        assert!(contains(
            &scoped.lift_to_dot_bytes(Some(&root))?,
            &disassembly
        ));
        assert_eq!(scoped.ast_representation_mode(), 2);
        let fresh = scoped.new_symbolic_variable_bytes(8, vec![0xfd])?;
        assert!(Rc::ptr_eq(
            &scoped.symbolic_variable_by_name_bytes(&[0xfd])?,
            &fresh
        ));
        let fresh_node = AstContext::variable(&scoped.ast_context(), fresh)?;
        let expression = scoped.new_expression_bytes(Some(&fresh_node), vec![0xfc])?;
        assert_eq!(expression.comment_bytes(), [0xfc]);
        observed.set(true);
        Ok(())
    });
    let register = owner.register("x0")?;
    owner.read_register(&register, true)?;
    assert!(called.get());
    Ok(())
}

#[test]
fn auxiliary_prefixes_keep_arbitrary_bytes_and_callbacks_see_prior_publications()
-> Result<(), String> {
    let mut owner = context();
    let ast = owner.ast_context();
    let leaf = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let inner = AstContext::zx(&ast, 8, &leaf)?;
    let outer = AstContext::sx(&ast, 8, &inner)?;
    owner.set_mode(Mode::AstOptimizations, true);
    let snapshots = Rc::new(RefCell::new(Vec::new()));
    let seen = snapshots.clone();
    owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
        if matches!(
            node.map(|node| node.node_type()),
            Some(NodeType::BitVector | NodeType::Zx | NodeType::Sx)
        ) {
            let mut entries = scoped
                .symbolic_expressions()?
                .into_values()
                .map(|entry| (entry.id(), entry.comment_bytes()))
                .collect::<Vec<_>>();
            entries.sort_by_key(|(id, _)| *id);
            seen.borrow_mut().push(entries);
        }
        Ok(node.cloned())
    });
    let bytes = vec![0xff, 0, 0x80];
    let final_expression = owner.new_expression_bytes(Some(&outer), bytes.clone())?;
    assert_eq!(final_expression.id(), 2);
    let expressions = owner.symbolic_expressions()?;
    assert_eq!(expressions[&2].comment_bytes(), bytes);
    let mut prefix = b"Extended part - ".to_vec();
    prefix.extend_from_slice(&bytes);
    assert_eq!(expressions[&1].comment_bytes(), prefix);
    let mut nested = b"Extended part - ".to_vec();
    nested.extend_from_slice(&prefix);
    assert_eq!(expressions[&0].comment_bytes(), nested);
    let states = snapshots.borrow();
    assert!(states.iter().any(Vec::is_empty));
    assert!(
        states
            .iter()
            .any(|state| state.len() == 1 && state[0].1 == nested)
    );
    assert!(
        states
            .iter()
            .any(|state| state.len() == 2 && state[1].1 == prefix)
    );
    Ok(())
}

#[test]
fn byte_allocation_keeps_guard_priority_and_consumed_ids_on_callback_failure() -> Result<(), String>
{
    let mut owner = ArmContext::new();
    assert!(
        owner
            .new_expression_bytes(None, vec![0xff])
            .err()
            .unwrap()
            .starts_with("Context::checkSymbolic")
    );
    for result in [
        owner.lift_to_dot_bytes(None),
        owner.lift_expression_to_dot_bytes(None),
        owner.lift_to_python_bytes(None, true),
        owner.lift_to_smt_bytes(None, false, true),
    ] {
        assert!(result.unwrap_err().starts_with("Context::checkLifting"));
    }
    owner.set_architecture(Architecture::Aarch64);
    let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    owner.on_symbolic_simplification(CallbackId(0), |_, _| Err("byte callback failure".into()));
    assert_eq!(
        owner
            .new_expression_bytes(Some(&root), vec![0xff])
            .err()
            .unwrap(),
        "byte callback failure"
    );
    assert!(owner.symbolic_expressions()?.is_empty());
    owner.clear_callbacks();
    assert_eq!(owner.new_expression_bytes(Some(&root), vec![0x80])?.id(), 1);
    Ok(())
}

#[test]
fn byte_aliases_are_visible_before_symbolization_writes_and_simplification() -> Result<(), String> {
    for memory_case in [false, true] {
        let mut owner = context();
        let alias = vec![0xff, 0, 0x80];
        let observed = Rc::new(RefCell::new(Vec::new()));
        let write_observed = observed.clone();
        owner.on_register_write(CallbackId(0), move |scoped, _, _| {
            write_observed.borrow_mut().push(
                scoped.symbolic_variables()?[&0]
                    .borrow()
                    .alias_bytes()
                    .to_vec(),
            );
            Ok(())
        });
        let write_observed = observed.clone();
        owner.on_memory_write(CallbackId(0), move |scoped, _, _| {
            write_observed.borrow_mut().push(
                scoped.symbolic_variables()?[&0]
                    .borrow()
                    .alias_bytes()
                    .to_vec(),
            );
            Ok(())
        });
        let simplify_observed = observed.clone();
        owner.on_symbolic_simplification(CallbackId(1), move |scoped, node| {
            simplify_observed.borrow_mut().push(
                scoped.symbolic_variables()?[&0]
                    .borrow()
                    .alias_bytes()
                    .to_vec(),
            );
            Ok(node.cloned())
        });
        let variable = if memory_case {
            owner.symbolize_memory_bytes(&mut MemoryAccess::new(0x1000, 2)?, alias.clone())?
        } else {
            owner.symbolize_register_bytes(&owner.register("x0")?, alias.clone())?
        };
        assert_eq!(variable.borrow().alias_bytes(), alias);
        assert!(!observed.borrow().is_empty());
        assert!(observed.borrow().iter().all(|seen| seen == &alias));
    }
    Ok(())
}

#[test]
fn memory_byte_comments_reach_callbacks_before_later_owners_publish() -> Result<(), String> {
    let mut owner = context();
    owner.set_mode(Mode::AlignedMemory, true);
    let comment = vec![0xff, 0, 0x80];
    let observed = Rc::new(RefCell::new(Vec::new()));
    let snapshots = observed.clone();
    owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
        let mut entries = scoped
            .symbolic_expressions()?
            .into_values()
            .map(|entry| (entry.id(), entry.comment_bytes()))
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| entry.0);
        snapshots.borrow_mut().push(entries);
        Ok(node.cloned())
    });
    let root = AstContext::bitvector(&owner.ast_context(), 0x1234u32.into(), 16)?;
    let instruction = Rc::new(RefCell::new(Instruction::default()));
    let expression = owner.create_memory_expression_bytes(
        &instruction,
        &root,
        &MemoryAccess::new(0x1000, 2)?,
        comment.clone(),
    )?;
    let prefixed = |prefix: &[u8]| [prefix, comment.as_slice()].concat();
    assert_eq!(
        expression.comment_bytes(),
        prefixed(b"Original memory access - ")
    );
    let expressions = owner.symbolic_expressions()?;
    assert_eq!(
        expressions[&0].comment_bytes(),
        prefixed(b"Aligned optimization - ")
    );
    assert_eq!(
        expressions[&1].comment_bytes(),
        prefixed(b"Byte reference - ")
    );
    assert_eq!(
        expressions[&2].comment_bytes(),
        prefixed(b"Byte reference - ")
    );
    assert!(
        observed
            .borrow()
            .iter()
            .any(|entries| entries.len() == 3 && entries[2].1 == prefixed(b"Byte reference - "))
    );
    assert_eq!(instruction.borrow().expressions().len(), 3);
    Ok(())
}

#[test]
fn scoped_byte_helpers_keep_kind_origin_path_comments_and_instruction_attachment()
-> Result<(), String> {
    let mut owner = context();
    let completed = Rc::new(Cell::new(false));
    let observed = completed.clone();
    owner.on_register_read(CallbackId(0), move |scoped, _| {
        let alias = vec![0xff, 0, 0x80];
        let register = scoped.register("x1")?;
        let variable = scoped.symbolize_register_bytes(&register, alias.clone())?;
        assert_eq!(
            variable.borrow().get_origin(),
            u64::from(register.get_id().0)
        );
        assert_eq!(variable.borrow().alias_bytes(), alias);
        let variable =
            scoped.symbolize_memory_bytes(&mut MemoryAccess::new(0x1000, 1)?, alias.clone())?;
        assert_eq!(variable.borrow().get_origin(), 0x1000);
        assert_eq!(variable.borrow().alias_bytes(), alias);
        let ast = scoped.ast_context();
        let root = AstContext::bitvector(&ast, 7u8.into(), 64)?;
        let instruction = Rc::new(RefCell::new(Instruction::default()));
        let volatile =
            scoped.create_volatile_expression_bytes(&instruction, Some(&root), alias.clone())?;
        assert_eq!(volatile.comment_bytes(), alias);
        let assigned = scoped.create_register_expression_bytes(
            &instruction,
            &root,
            &register,
            alias.clone(),
        )?;
        assert_eq!(assigned.comment_bytes(), alias);
        let memory_root = AstContext::bitvector(&ast, 7u8.into(), 8)?;
        let stored = scoped.create_memory_expression_bytes(
            &instruction,
            &memory_root,
            &MemoryAccess::new(0x2000, 1)?,
            alias.clone(),
        )?;
        assert!(stored.comment_bytes().ends_with(&alias));
        let replacement = scoped.symbolize_expression_bytes(volatile.id(), 64, alias.clone())?;
        assert_eq!(replacement.borrow().alias_bytes(), alias);
        let input = AstContext::variable(&ast, replacement)?;
        let predicate = AstContext::equal(&ast, &input, &root)?;
        scoped.push_path_constraint_bytes(&predicate, alias.clone())?;
        assert_eq!(
            scoped.path_constraints()?.last().unwrap().comment_bytes(),
            alias
        );
        observed.set(true);
        Ok(())
    });
    owner.read_register(&owner.register("x0")?, true)?;
    assert!(completed.get());
    Ok(())
}
