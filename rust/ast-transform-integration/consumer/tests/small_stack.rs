#[test]
fn small_stack_subprocess() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ferriton-ast-transform-consumer"))
        .arg("--small-stack")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("pure Rust transform consumer passed")
    );
}
