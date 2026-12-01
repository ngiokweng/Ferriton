//! External status and memory responses for LS64 stores in the flat memory domain.

use super::*;

/// One atomic ST64BV or ST64BV0 request after alignment and abort checks.
pub struct Aarch64Ls64Request {
    /// The translated flat address, symbolic LEA and 64-byte transfer width.
    pub memory: MemoryAccess,
    /// The outgoing 512 bits, with the lowest byte at the lowest address.
    pub data: NodeHandle,
    /// Outgoing data taint in ascending memory-byte order.
    pub data_taint: [bool; 64],
    /// Taint of the logical base and its address controls.
    pub address_tainted: bool,
    /// Whether ST64BV0 inserted ACCDATA_EL1 into the first word.
    pub accdata: bool,
}

/// A peripheral's response; status values and update rules are device-defined.
pub struct Aarch64Ls64Response {
    /// The 64-bit status to publish after the memory operation completes.
    pub status: NodeHandle,
    /// Taint of the returned status, including any device input dependencies.
    pub status_tainted: bool,
    /// The resulting 512-bit memory image in ascending-byte order.
    /// Return the old memory AST here if the device leaves the location unchanged.
    pub memory: NodeHandle,
    /// Resulting data taint in ascending memory-byte order.
    pub memory_taint: [bool; 64],
}

pub(super) type Device =
    dyn Fn(&mut CallbackContext<'_>, &Aarch64Ls64Request) -> Result<Aarch64Ls64Response, String>;

impl ArmContext {
    /// Replace the ST64BV/ST64BV0 device model. The callback supplies symbolic
    /// status and post-access memory; no status code implies a generic update rule.
    /// Without a model, these accesses return all ones and make memory UNKNOWN.
    /// `clear_callbacks` and `reset` remove this model. Callback errors propagate.
    pub fn set_aarch64_ls64_device(
        &mut self,
        device: impl Fn(
            &mut CallbackContext<'_>,
            &Aarch64Ls64Request,
        ) -> Result<Aarch64Ls64Response, String>
        + 'static,
    ) {
        self.callbacks.aarch64_ls64 = Some(Rc::new(device));
    }

    /// Remove the LS64 peripheral model, selecting unsupported-location responses.
    pub fn clear_aarch64_ls64_device(&mut self) {
        self.callbacks.aarch64_ls64 = None;
    }

    pub(super) fn aarch64_ls64_response(
        &mut self,
        request: &Aarch64Ls64Request,
    ) -> Result<Aarch64Ls64Response, String> {
        let response = if let Some(owner) = self.concrete_callback_owner.clone() {
            owner
                .try_borrow_mut()
                .map_err(|_| "Concrete callback owner is already borrowed.")?
                .aarch64_ls64_device_response(request)?
        } else {
            self.aarch64_ls64_device_response(request)?
        };
        let response = if let Some(response) = response {
            response
        } else {
            // Unsupported 64-byte locations return all ones without a Data Abort.
            // Their contents are UNKNOWN, so preserve a concrete seed while giving
            // analysis a fresh input independent of both old and outgoing data.
            let seed = self.cpu()?.read_memory(&request.memory)?;
            let variable = self.new_symbolic_variable(512, "LS64 unsupported memory".into())?;
            let memory = AstContext::variable(&self.ast, variable.clone())?;
            self.set_concrete_variable_value(&variable, seed)?;
            Aarch64Ls64Response {
                status: AstContext::bitvector(&self.ast, u64::MAX.into(), 64)?,
                status_tainted: false,
                memory,
                memory_taint: [false; 64],
            }
        };
        if response.status.bitvector_size() != 64
            || response.memory.bitvector_size() != 512
            || response.status.is_logical()
            || response.memory.is_logical()
            || response.status.is_array()
            || response.memory.is_array()
        {
            return Err("Context::ls64Device(): Expected 64-bit status and 512-bit memory.".into());
        }
        Ok(response)
    }

    fn aarch64_ls64_device_response(
        &mut self,
        request: &Aarch64Ls64Request,
    ) -> Result<Option<Aarch64Ls64Response>, String> {
        let Some(device) = self.callbacks.aarch64_ls64.clone() else {
            return Ok(None);
        };
        if self.aarch64_ls64_active {
            return Err("Context::ls64Device(): Recursive LS64 device access.".into());
        }
        self.aarch64_ls64_active = true;
        let result = device(&mut CallbackContext { owner: self }, request);
        self.aarch64_ls64_active = false;
        result.map(Some)
    }
}

impl CallbackContext<'_> {
    /// Replace the owner's LS64 model for subsequent accesses, including nested execution.
    pub fn set_aarch64_ls64_device(
        &mut self,
        device: impl Fn(
            &mut CallbackContext<'_>,
            &Aarch64Ls64Request,
        ) -> Result<Aarch64Ls64Response, String>
        + 'static,
    ) {
        self.owner.set_aarch64_ls64_device(device);
    }

    /// Remove the owner's LS64 model without changing registers or memory.
    pub fn clear_aarch64_ls64_device(&mut self) {
        self.owner.clear_aarch64_ls64_device();
    }
}
