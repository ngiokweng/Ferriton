//! Link the explicit LLVM-C SDK instead of mixing its static CRT into Rust.

fn main() {
    println!("cargo:rerun-if-env-changed=LLVM_SYS_201_PREFIX");
    if std::env::var_os("CARGO_FEATURE_LLVM").is_some() {
        if let Some(sdk) = std::env::var_os("LLVM_SYS_201_PREFIX") {
            println!(
                "cargo:rustc-link-search=native={}/lib",
                sdk.to_string_lossy()
            );
        }
        println!("cargo:rustc-link-lib=dylib=LLVM-C");
    }
}
