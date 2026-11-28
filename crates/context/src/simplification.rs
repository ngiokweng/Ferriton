//! Solver-free block simplification using native expression and address liveness.

use super::*;
use ferriton_ast_foundation_core::search;
use std::collections::BTreeMap;

impl ArmContext {
    /// Simplify `block` with native dead-store elimination and optional raw NOP padding.
    /// Preserve input values and caller state except effects of the caller's concrete callbacks.
    /// ARM32 uses a fresh ARM decoder, matching native concrete-state assignment.
    pub fn simplify_block(
        &mut self,
        block: &BasicBlock,
        padding: bool,
    ) -> Result<BasicBlock, String> {
        let cpu = &self.state.as_ref().ok_or(NO_SYMBOLIC)?.cpu;
        if block.size() == 0 {
            return Ok(BasicBlock::new());
        }
        let mut temporary = Self::new();
        temporary.replace_engines(cpu.concrete_snapshot());
        let mut owner = Rc::new(RefCell::new(std::mem::take(self)));
        temporary.concrete_callback_owner = owner
            .borrow()
            .concrete_callback_owner
            .clone()
            .or_else(|| Some(owner.clone()));
        let result = temporary.eliminate_dead_stores(block, padding);
        drop(temporary);
        // Only the temporary dispatcher can borrow this private owner. Every Result path
        // releases its callback guard before restoring the original Context, including errors.
        let restored = Rc::get_mut(&mut owner).ok_or("Block callback owner was retained.")?;
        std::mem::swap(self, restored.get_mut());
        result
    }

    fn eliminate_dead_stores(
        &mut self,
        block: &BasicBlock,
        padding: bool,
    ) -> Result<BasicBlock, String> {
        let mut input = block.clone();
        // Native ignores the returned CPU fault, then analyzes the partially executed copy.
        self.processing_block(&mut input, 0)?;
        let state = self.state_mut()?;
        let mut lifetime = BTreeMap::new();
        let registers = state.symbolic.symbolic_registers(&state.cpu);
        let memory = state.symbolic.symbolic_memory();
        for expression in registers.values().chain(memory.values()) {
            lifetime.extend(SymbolicRegistry::slice_expressions(Some(expression))?);
        }
        for instruction in input.instructions() {
            for entry in instruction
                .stores()
                .groups()
                .chain(instruction.loads().groups())
                .flat_map(|group| group.members())
            {
                let memory = entry.value();
                for root in entry.node().cloned().into_iter().chain(memory.lea()) {
                    for node in search(&root, Some(NodeType::Reference))? {
                        if let Some(expression) = node.referenced_expression() {
                            lifetime.insert(expression.id(), expression);
                        }
                    }
                }
            }
        }
        let mut instructions = BTreeMap::new();
        for expression in lifetime.values() {
            if !expression.disassembly().is_empty()
                && let Some(instruction) = input
                    .instructions()
                    .iter()
                    .find(|instruction| instruction.address() == expression.address())
            {
                instructions.insert(instruction.address(), instruction);
            }
        }
        let code: &[u8] = match self.architecture() {
            Some(Architecture::Aarch64) => &[0x1f, 0x20, 0x03, 0xd5],
            _ if self.is_thumb() => &[0x00, 0xbf],
            _ => &[0x00, 0xf0, 0x20, 0xe3],
        };
        let nop = Instruction::at(0, code)?;
        let mut out = BasicBlock::new();
        let mut last_address = input.first_address()?;
        for instruction in instructions.values() {
            if padding {
                while instruction.address() > last_address {
                    out.add(&nop);
                    last_address = last_address.wrapping_add(u64::from(nop.size()));
                }
            }
            out.add(instruction);
            last_address = instruction.next_address();
        }
        Ok(out)
    }
}

impl CallbackContext<'_> {
    /// Simplify `block` through its owner, preserving native concrete-callback routing.
    /// Return a copied block with optional NOP padding or the original diagnostic.
    pub fn simplify_block(
        &mut self,
        block: &BasicBlock,
        padding: bool,
    ) -> Result<BasicBlock, String> {
        self.owner.simplify_block(block, padding)
    }
}
