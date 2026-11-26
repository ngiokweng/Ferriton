"""Apply the source-derived CPU/engine separation without changing generated bindings."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def edit(name, changes):
    """Apply checked replacements to an already preserved production file."""
    path = ROOT / name
    text = path.read_text(encoding="utf-8-sig")
    for before, after in changes:
        assert before in text, (name, before)
        text = text.replace(before, after)
    if name.endswith("/src/lib.rs"):
        start, end = text.index("    pub fn disassemble_with_filter"), text.index("    pub fn new()")
        text = text[:start] + text[start:end].replace("self.state()?", "self.cpu()?") + text[end:]
    path.write_text(text, encoding="utf-8")


def main():
    """Keep existing analysis guards while routing physical operations to either CPU owner."""
    edit("rust/arm-context-core/src/lib.rs", [
        ("struct Configured {", "mod engine_lifecycle;\n\nstruct Configured {"),
        ("    state: Option<Configured>,", "    state: Option<Configured>,\n    detached_cpu: Option<Cpu>,\n    retired_engines: Vec<(SymbolicRegistry, TaintEngine)>,"),
        ("            state: None,", "            state: None,\n            detached_cpu: None,\n            retired_engines: Vec::new(),"),
        ("self.state.as_ref().map(|state| state.cpu.architecture())", "self.cpu().ok().map(Cpu::architecture)"),
        ("self.state_mut()?.cpu.clear();", "self.cpu_mut()?.clear();"),
        ("""        if let Some(mut state) = self.state.take() {
            state.cpu.clear();
            self.replace_engines(state.cpu);
            self.clear_callbacks();
            self.modes.borrow_mut().clear_modes();
        }""", """        if self.architecture().is_some() {
            self.remove_engines();
            if let Some(mut cpu) = self.detached_cpu.take() {
                cpu.clear();
                self.install_engines(cpu);
            }
            self.clear_callbacks();
            self.modes.borrow_mut().clear_modes();
        }"""),
        ("""        if let Some(previous) = self.state.as_ref() {
            for read in &mut self.active_register_reads {
                if read.is_none() {
                    *read = Some(previous.cpu.concrete_snapshot());
                }
            }
        }
        self.ast = AstContext::shared(self.modes.clone());
        let symbolic""", """        let previous = self.cpu().ok().map(Cpu::concrete_snapshot);
        if let Some(previous) = previous {
            for read in &mut self.active_register_reads {
                if read.is_none() {
                    *read = Some(previous.concrete_snapshot());
                }
            }
        }
        self.detached_cpu = None;
        self.ast = AstContext::shared(self.modes.clone());
        self.install_engines(cpu);
    }

    fn install_engines(&mut self, cpu: Cpu) {
        let symbolic"""),
        ("self.state.as_ref().ok_or_else(|| UNCONFIGURED.into())", "self.state.as_ref().ok_or_else(|| self.missing_state().into())"),
        ("self.state.as_mut().ok_or_else(|| UNCONFIGURED.into())", "let error = self.missing_state();\n        self.state.as_mut().ok_or_else(|| error.into())"),
        ("""self.state
            .as_ref()
            .is_some_and(|state| state.cpu.is_thumb())""", "self.cpu().is_ok_and(Cpu::is_thumb)"),
        ("""        if let Some(state) = &mut self.state {
            state.cpu.set_thumb(thumb);
        }""", """        if let Ok(cpu) = self.cpu_mut() {
            cpu.set_thumb(thumb);
        }"""),
        ("""Ok(self
            .state
            .as_ref()
            .map_or(0, |state| state.cpu.gpr_bit_size()))""", "Ok(self.cpu().map_or(0, Cpu::gpr_bit_size))"),
        ("""self.state
            .as_ref()
            .ok_or("Architecture::getRegister(): You must define an architecture.")?
            .cpu""", "self.cpu().map_err(|_| \"Architecture::getRegister(): You must define an architecture.\")?"),
        ("self.state()?.cpu", "self.cpu()?"),
        ("self.state_mut()?.cpu", "self.cpu_mut()?"),
        ("""self.state()?
            .cpu""", "self.cpu()?"),
        ("""self.state_mut()?
                .cpu""", "self.cpu_mut()?"),
        ("""self.state_mut()?
            .cpu""", "self.cpu_mut()?"),
        ("""self
            .state()?
            .cpu""", "self.cpu()?"),
        ("let cpu = &self.cpu()?;", "let cpu = self.cpu()?;"),
        ("None => &mut self.cpu_mut()?,", "None => self.cpu_mut()?,"),
        ("""        self.state()?;
        self.active_register_reads.push(None);""", """        self.cpu()?;
        self.active_register_reads.push(None);"""),
        ("""        let state = self.state_mut()?;
        state
            .cpu
            .write_concrete_register_value(register.get_id(), value)?;
        state.symbolic.concretize_register(&state.cpu, register);
        Ok(())""", """        self.cpu_mut()?.write_concrete_register_value(register.get_id(), value)?;
        self.concretize_register(register)"""),
        ("""        self.state()?;
        self.dispatch_memory_read(memory, callbacks)?;""", """        self.cpu()?;
        self.dispatch_memory_read(memory, callbacks)?;"""),
        ("""        self.state()?;
        if callbacks""", """        self.cpu()?;
        if callbacks"""),
        ("""    fn sync_memory(&mut self, address: u64, size: usize) -> Result<(), String> {
        for at""", """    fn sync_memory(&mut self, address: u64, size: usize) -> Result<(), String> {
        if size != 0 { self.state.as_ref().ok_or(NO_SYMBOLIC)?; }
        for at"""),
    ])
    edit("rust/arm-context-core/src/architecture_info.rs", [
        ("self.state.is_some()", "self.architecture().is_some()"),
        ("""self.state
            .as_ref()
            .ok_or("Architecture::getEndianness(): You must define an architecture.")?;""", """self.cpu().map_err(|_| "Architecture::getEndianness(): You must define an architecture.")?;"""),
        ("""self.state
            .as_ref()
            .map_or(0, |state| state.cpu.gpr_bit_size() / 8)""", "self.cpu().map_or(0, |cpu| cpu.gpr_bit_size() / 8)"),
        ("""self.state
            .as_ref()
            .map_or(0, |state| state.cpu.register_count())""", "self.cpu().map_or(0, |cpu| cpu.register_count())"),
        ("""self
            .state
            .as_ref()
            .ok_or(UNCONFIGURED)?
            .cpu""", "self.cpu().map_err(|_| UNCONFIGURED)?"),
        ("""let cpu = &self
            .state
            .as_ref()
            .ok_or("Architecture::getParentRegister(): You must define an architecture.")?
            .cpu;""", """let cpu = self.cpu().map_err(|_| "Architecture::getParentRegister(): You must define an architecture.")?;"""),
        ("""self.state
            .as_ref()
            .ok_or("Architecture::getParentRegister(): You must define an architecture.")?
            .cpu""", """self.cpu().map_err(|_| "Architecture::getParentRegister(): You must define an architecture.")?"""),
        ("""self.state
            .as_ref()
            .and_then(|state| state.cpu.get_register(id).ok())""", "self.cpu().ok().and_then(|cpu| cpu.get_register(id).ok())"),
        ("""self.state
            .as_ref()
            .is_some_and(|state| state.cpu.get_register(id).is_ok())""", "self.cpu().is_ok_and(|cpu| cpu.get_register(id).is_ok())"),
    ])
    edit("rust/arm-context-core/src/concrete_state.rs", [
        ("""&donor
            .state
            .as_ref()
            .ok_or("Context::setConcreteState(): Invalid architecture.")?
            .cpu""", "donor.cpu().map_err(|_| \"Context::setConcreteState(): Invalid architecture.\")?"),
        ("self.state_mut()?.cpu", "self.cpu_mut()?"),
        ("self.state()?.cpu", "self.cpu()?"),
        ("""self.state_mut()?
            .cpu""", "self.cpu_mut()?"),
    ])


if __name__ == "__main__":
    main()
