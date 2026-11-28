//! Use the Windows LLVM-C import library or llvm-config's Unix shared library.

use std::{path::PathBuf, process::Command};

fn shared_library_name(file: &str) -> Option<&str> {
    let file = file.strip_prefix("lib")?;
    file.strip_suffix(".dylib")
        .or_else(|| file.split_once(".so").map(|(name, _)| name))
        .filter(|name| !name.is_empty())
}

fn main() {
    for variable in ["LLVM_SYS_201_PREFIX", "FERRITON_LLVM_CONFIG", "PATH"] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    if std::env::var_os("CARGO_FEATURE_LLVM").is_none() {
        return;
    }
    let prefix = std::env::var_os("LLVM_SYS_201_PREFIX").map(PathBuf::from);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // LLVM's Windows SDK exposes the C ABI in a separate DLL. Keeping this
        // import library avoids bringing the SDK's static C++ CRT into Rust.
        if let Some(sdk) = prefix {
            println!(
                "cargo:rustc-link-search=native={}",
                sdk.join("lib").display()
            );
        }
        println!("cargo:rustc-link-lib=dylib=LLVM-C");
        return;
    }
    let config = std::env::var_os("FERRITON_LLVM_CONFIG")
        .map(PathBuf::from)
        .or_else(|| prefix.map(|sdk| sdk.join("bin/llvm-config")))
        .unwrap_or_else(|| PathBuf::from("llvm-config"));
    let query = |arguments: &[&str]| -> String {
        let output = Command::new(&config)
            .args(arguments)
            .output()
            .unwrap_or_else(|error| panic!("Cannot run {}: {error}. Set LLVM_SYS_201_PREFIX or FERRITON_LLVM_CONFIG to an LLVM 20.1 SDK.", config.display()));
        assert!(
            output.status.success(),
            "{} {} failed: {}. A shared LLVM 20.1 library is required.",
            config.display(),
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .unwrap_or_else(|error| panic!("llvm-config returned invalid UTF-8: {error}"))
            .trim()
            .to_owned()
    };
    let version = query(&["--version"]);
    assert!(
        version.starts_with("20.1."),
        "LLVM 20.1 is required by the pinned bindings; llvm-config reports {version}"
    );
    println!("cargo:rustc-link-search=native={}", query(&["--libdir"]));
    let libraries = query(&["--link-shared", "--libnames"]);
    assert!(
        !libraries.is_empty(),
        "llvm-config returned no shared libraries"
    );
    for file in libraries.split_whitespace() {
        let name = shared_library_name(file).unwrap_or_else(|| {
            panic!("llvm-config returned an unsupported shared library: {file}")
        });
        println!("cargo:rustc-link-lib=dylib={name}");
    }
}

#[cfg(test)]
mod tests {
    use super::shared_library_name;

    #[test]
    fn uses_platform_library_names_without_assuming_windows() {
        for (file, name) in [
            ("libLLVM.so", "LLVM"),
            ("libLLVM-20.so", "LLVM-20"),
            ("libLLVM.so.20.1", "LLVM"),
            ("libLLVM.dylib", "LLVM"),
            ("libLLVM.20.1.dylib", "LLVM.20.1"),
        ] {
            assert_eq!(shared_library_name(file), Some(name));
        }
        assert_eq!(shared_library_name("libLLVM.a"), None);
        assert_eq!(shared_library_name("LLVM-C.lib"), None);
    }
}
