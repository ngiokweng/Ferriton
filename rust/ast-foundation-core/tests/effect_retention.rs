//! Node retention preserves effect ordering, identity and shared graph owners.

use ferriton_ast_foundation_core::{AstContext, EffectSet, MemoryAccess};

#[test]
fn retains_distinct_node_identity_and_removes_empty_groups() -> Result<(), String> {
    let context = AstContext::shared(AstContext::default_modes());
    let first = AstContext::bitvector(&context, 7u32.into(), 8)?;
    let second = AstContext::bitvector(&context, 7u32.into(), 8)?;
    let high = MemoryAccess::new(0x2000, 1)?;
    let low = MemoryAccess::new(0x1000, 1)?;
    let mut effects = EffectSet::default();
    effects.insert(&high, Some(&first));
    effects.insert(&low, Some(&first));
    effects.insert(&low, Some(&second));
    effects.insert(&low, None);
    assert_eq!(effects.len(), 4);
    effects.retain_nodes(|node| node.is_some_and(|node| node.ptr_eq(&second)));
    assert_eq!(effects.len(), 1);
    assert_eq!(effects.groups().count(), 1);
    let item = effects
        .groups()
        .next()
        .and_then(|g| g.members().next())
        .ok_or("missing retained node")?;
    assert_eq!(item.value().address(), 0x1000);
    assert!(item.node().is_some_and(|node| node.ptr_eq(&second)));
    drop(first);
    assert_eq!(
        item.node().ok_or("lost graph owner")?.evaluate(),
        7u32.into()
    );
    effects.retain_nodes(|_| false);
    assert!(effects.is_empty());
    assert_eq!(effects.groups().count(), 0);
    Ok(())
}
