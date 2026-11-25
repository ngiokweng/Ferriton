fn program(arch: u32, which: u32) -> &'static [&'static str] {
    const ARM: &[&[&str]] = &[
        &["00f020e3"],
        &["000000ea", "00f020e3"],
        &["1eff2fe1", "00f020e3"],
        &["04001fe5", "020011e7"],
        &["010080e2", "", "00f020e3"],
        &["04001fe5", "ffffffff", "00f020e3"],
        &["00f020e300f020e3"],
        &["610020e0", "010080e2"],
        &["100a00ee", "ba0f07ee", "00f020e3"],
        &["", "00", "ffffffff", "00f020e3"],
    ];
    const THUMB: &[&[&str]] = &[
        &["00bf"],
        &["00e0", "00bf"],
        &["00bd", "00bf"],
        &["0048", "0130"],
        &["0020", "", "00bf"],
        &["0048", "ffffffff", "00bf"],
        &["00bf00bf"],
        &["0cbf", "0020", "0120", "0020"],
        &["08bf", "08bf", "0020", "00bf"],
        &["", "00", "ffffffff", "00bf"],
    ];
    const A64: &[&[&str]] = &[
        &["1f2003d5"],
        &["00000014", "1f2003d5"],
        &["c0035fd6", "1f2003d5"],
        &["200040f9", "1f2003d5"],
        &["200080d2", "", "1f2003d5"],
        &["200040f9", "ffffffff", "1f2003d5"],
        &["1f2003d51f2003d5"],
        &["0b02008b", "20003bd5", "20f44f38", "200c044e"],
        &["2080228b", "20c0228b", "007508d5", "000080f9"],
        &["", "00", "ffffffff", "1f2003d5"],
    ];
    let programs = match arch {
        1 => THUMB,
        2 => A64,
        _ => ARM,
    };
    programs[which as usize]
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<String>>>);
impl Trace {
    fn row(&self, row: impl Serialize) -> Result<(), String> {
        self.0
            .borrow_mut()
            .push(serde_json::to_string(&row).map_err(|e| e.to_string())?);
        Ok(())
    }
}
