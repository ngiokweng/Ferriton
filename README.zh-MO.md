# Ferriton

[English](README.md)

Ferriton 是一套用於 ARM32、Thumb 與 AArch64 程式分析的 Rust 函式庫，結合具體
指令執行、污點傳播、符號運算式、符號記憶體、路徑限制，以及可選的求解器與
LLVM 後端。

Ferriton 提供自己的 Rust API，不提供 Triton 的 Python 命名空間或 C++ ABI。

## 開始使用

將此 checkout 作為 Cargo 路徑相依套件：

```toml
[dependencies]
ferriton = { path = "../Ferriton" }
```

```rust
use ferriton::{Architecture, ArmContext, ExecutionFault, Instruction};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let x0 = context.register("x0")?;
    context.write_register(&x0, &41u32.into(), false)?;
    let instruction = Rc::new(RefCell::new(Instruction::at(
        0x1000, &0x91000401u32.to_le_bytes(), // ADD X1, X0, #1
    )?));
    assert_eq!(context.processing(&instruction)?, ExecutionFault::NoFault);
    let x1 = context.register("x1")?;
    assert_eq!(context.read_register(&x1, false)?, 42u32.into());
    Ok(())
}
```

需要 Rust 1.97 或更新版本，以及 C/C++ 編譯器。預設建置會包含 Capstone，執行時
不需要 Python、Triton、Z3、Bitwuzla 或 LLVM。

## 範例

```text
cargo run --example execute
cargo run --example taint_flow
cargo run --example concolic_replay
cargo run --example custom_ir
cargo run --example export_trace
```

`ferriton` crate 提供 `context`、`aarch64`、`arm32`、`cpu`、`values`、`operands`、
`ast`、`numeric`、`modes`、`variables`、`solver`、`synthesis`、`llvm` 與 `stubs`
模組。常用型別也會從 crate 根目錄重新匯出。

## 可選後端

獨立的 Cargo features `z3`、`bitwuzla` 與 `llvm` 預設為停用，啟用時各自需要
原生開發函式庫。啟用前請參閱[後端設定](docs/backends.md)。若後端不可用，程式會
回傳明確錯誤。

在 Windows x64 與 Ubuntu 24.04 x64 上，可安裝並使用固定版本的 SDK：

```text
python scripts/native.py install
python scripts/native.py doctor
python scripts/native.py run -- cargo test --workspace --all-features
```

SDK、下載檔與原生建置工具都放在會被忽略的 `.native/<host>/` 目錄中，執行
`cargo clean` 後仍會保留。`run` 會為子程序設定建置與程式庫載入路徑，也會尋找
Windows C++ Build Tools。

## 開發

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
```

此 workspace 在此處包含公開 crate，並在 [`crates/`](crates/README.md) 下包含專注
於各項功能的實作 crates。測試涵蓋 Ferriton 的功能，不會呼叫 Triton、重播移植
語料或要求移植工具。後端檢查與測試政策請參閱[測試說明](docs/testing.md)。

使用 `python scripts/package.py` 建立獨立的原始碼發行套件。加上 `--verify` 可在
checkout 以外的暫存目錄中建置並執行套件。只有建立原始碼套件與使用可選 SDK
管理工具時才需要 Python 3.12 或更新版本。

## 感謝

Ferriton 移植並延伸了 [Triton](https://github.com/JonathanSalwan/Triton) 的動態
二進位分析框架與設計。移植過程使用了
[rust-anything](https://github.com/erkamyaman/rust-anything)。

## 授權條款

Apache-2.0。請參閱 [LICENSE](LICENSE) 與 [NOTICE](NOTICE) 了解著作權歸屬。vendor/
下的 Capstone 原始碼保留其各自的授權條款。
