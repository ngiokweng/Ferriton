//! Physical range inspection and invalidation for sparse program images.

use super::{ArmContext, CallbackContext};
use ferriton_architecture_values_core::MemoryState;

impl ArmContext {
    /// Return whether all `size` bytes at `address` exist, wrapping at 64 bits.
    /// Empty ranges are defined; an architecture is required even for zero bytes.
    pub fn is_memory_area_defined(&self, address: u64, size: usize) -> Result<bool, String> {
        Ok(self.cpu()?.is_concrete_memory_defined(address, size))
    }

    /// Erase physical bytes in the wrapping `address`/`size` range, requiring a CPU.
    /// Native clears leave symbolic bindings, taint and exclusive tags intact.
    pub fn clear_memory_area(&mut self, address: u64, size: usize) -> Result<(), String> {
        self.cpu_mut()?.clear_concrete_memory(address, size);
        Ok(())
    }
}

impl CallbackContext<'_> {
    /// Query the owner's `address`/`size` physical range without firing callbacks.
    pub fn is_memory_area_defined(&self, address: u64, size: usize) -> Result<bool, String> {
        self.owner.is_memory_area_defined(address, size)
    }

    /// Erase the owner's physical range, retaining analysis state and returning CPU errors.
    pub fn clear_memory_area(&mut self, address: u64, size: usize) -> Result<(), String> {
        self.owner.clear_memory_area(address, size)
    }
}
