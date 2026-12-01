//! Independent allocation-tag storage and symbolic arrays for the flat AArch64 memory image.

use super::*;

#[derive(Default)]
pub(super) struct TagMemory {
    pub(super) values: Option<NodeHandle>,
    pub(super) taint: Option<NodeHandle>,
}

impl ArmContext {
    /// Read the concrete four-bit allocation tag of `address`'s 16-byte granule.
    /// This API addresses the flat memory image directly, without TBI or translation.
    pub fn allocation_tag(&self, address: u64) -> Result<u8, String> {
        match self.cpu()? {
            Cpu::Aarch64(cpu) => Ok(cpu.allocation_tag(address)),
            _ => Err("Context::allocationTag(): AArch64 architecture required.".into()),
        }
    }

    /// Write a four-bit allocation tag and replace its symbolic value at this granule.
    /// Data bytes and existing tag taint are preserved; no data-memory callbacks run.
    pub fn write_allocation_tag(&mut self, address: u64, tag: u8) -> Result<(), String> {
        match self.cpu_mut()? {
            Cpu::Aarch64(cpu) => cpu.set_allocation_tag(address, tag)?,
            _ => {
                return Err("Context::writeAllocationTag(): AArch64 architecture required.".into());
            }
        }
        if let Some(array) = self
            .state
            .as_ref()
            .and_then(|s| s.aarch64_tags.values.clone())
        {
            let value = AstContext::bitvector(&self.ast, tag.into(), 8)?;
            let array = AstContext::store(&self.ast, &array, (address & !15).into(), &value)?;
            self.state_mut()?.aarch64_tags.values = Some(array);
        }
        Ok(())
    }

    /// Return the four-bit symbolic tag at a flat memory-image address.
    pub fn allocation_tag_ast(&mut self, address: u64) -> Result<NodeHandle, String> {
        let (array, _) = self.aarch64_tag_arrays()?;
        let value = AstContext::select(&self.ast, &array, (address & !15).into())?;
        AstContext::extract(&self.ast, 3, 0, &value)
    }

    /// Set taint on one allocation-tag granule, independently of data-byte taint.
    pub fn set_allocation_tag_taint(&mut self, address: u64, tainted: bool) -> Result<(), String> {
        let (_, array) = self.aarch64_tag_arrays()?;
        let value = AstContext::bitvector(&self.ast, u32::from(tainted).into(), 8)?;
        let array = AstContext::store(&self.ast, &array, (address & !15).into(), &value)?;
        self.state_mut()?.aarch64_tags.taint = Some(array);
        Ok(())
    }

    /// Inspect allocation-tag taint at `address` using the current concolic inputs.
    pub fn is_allocation_tag_tainted(&mut self, address: u64) -> Result<bool, String> {
        let (_, array) = self.aarch64_tag_arrays()?;
        Ok(
            AstContext::select(&self.ast, &array, (address & !15).into())?.evaluate()
                != BigUint::default(),
        )
    }

    pub(super) fn aarch64_tag_arrays(&mut self) -> Result<(NodeHandle, NodeHandle), String> {
        self.state()?;
        let Cpu::Aarch64(cpu) = self.cpu()? else {
            return Err("Context::allocationTag(): AArch64 architecture required.".into());
        };
        if self.state()?.aarch64_tags.values.is_none() {
            let mut array = AstContext::array(&self.ast, 64);
            for (&address, &tag) in cpu.allocation_tags() {
                let value = AstContext::bitvector(&self.ast, tag.into(), 8)?;
                array = AstContext::store(&self.ast, &array, address.into(), &value)?;
            }
            self.state_mut()?.aarch64_tags.values = Some(array);
        }
        if self.state()?.aarch64_tags.taint.is_none() {
            self.state_mut()?.aarch64_tags.taint = Some(AstContext::array(&self.ast, 64));
        }
        let tags = &self.state()?.aarch64_tags;
        Ok((tags.values.clone().unwrap(), tags.taint.clone().unwrap()))
    }
}

impl CallbackContext<'_> {
    /// Read a concrete allocation tag from the owner's flat AArch64 memory image.
    pub fn allocation_tag(&self, address: u64) -> Result<u8, String> {
        self.owner.allocation_tag(address)
    }

    /// Replace one concrete/symbolic allocation tag while preserving its taint.
    pub fn write_allocation_tag(&mut self, address: u64, tag: u8) -> Result<(), String> {
        self.owner.write_allocation_tag(address, tag)
    }

    /// Read the owner's four-bit allocation-tag AST at a flat image address.
    pub fn allocation_tag_ast(&mut self, address: u64) -> Result<NodeHandle, String> {
        self.owner.allocation_tag_ast(address)
    }

    /// Set allocation-tag taint independently of data-memory taint.
    pub fn set_allocation_tag_taint(&mut self, address: u64, tainted: bool) -> Result<(), String> {
        self.owner.set_allocation_tag_taint(address, tainted)
    }

    /// Inspect allocation-tag taint using the owner's current concolic inputs.
    pub fn is_allocation_tag_tainted(&mut self, address: u64) -> Result<bool, String> {
        self.owner.is_allocation_tag_tainted(address)
    }
}
