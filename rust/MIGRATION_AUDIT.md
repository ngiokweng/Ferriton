# Triton → Ferriton 移植與收尾盤點

核對日期：2026-11-28；原始盤點已同步 ARM instruction-form 的 ADR-143 完成紀錄。後續依使用者授權接續 R01～R03、R04～R10、R11～R13 及剩餘交付／驗收工作；原始測試、固定 oracle 與歷史錄製結果保留。

## R14～R15 交付與驗收收尾

[完整計畫](migration-audit-r14-r15-plan.md)、[整合 checkpoint](migration-audit-r14-r15/CHECKPOINT.md) 與 [統一驗收入口](migration-audit-r14-r15/verify.py) 接續既有 Rust SDK。R14 已補 Windows／Linux／macOS × Rust 1.97／stable 的 [持續建置矩陣](../.github/workflows/rust-sdk.yml)，Linux 另有八種 backend 組合；LLVM 依平台選擇 shared library，安裝 consumer 實際執行三個後端。本機 Windows 檢查與其他平台的待執行狀態分別列在 [驗收收據](migration-audit-r14-r15/validation.json)。Linux／macOS 及乾淨 Windows／macOS 的 optional native SDK 部署尚未實測，R14 不標示為跨平台全部完成。

R15 的 [契約清單](migration-audit-r14-r15/contracts.md) 包含 29 項契約、全部 90 個原始 include 檔、46 個原版 unittest caller 檔及 13 cores＋facade 的來源清單。25 個交付能力群組有 Rust 入口、證據及相容邊界，其餘明列架構／Python binding 排除及 native support 替代。宣告候選數是來源盤點，不是所有公開 API 的等價百分比；原版完整 Python 測試也沒有被聲稱已透過 Rust 執行。現行 MAP／GLOSSARY 的過期 open 狀態已修正，舊里程碑及其範圍仍保留。

本機整合通過 1,448 項 workspace 測試、八種 backend 組合、16 項公開 Solver 測試、12 個 LLVM build-script 分支及五項契約 validator regression。LLVM 的 1,481 個未改案例全數相符；reviewed gate 為 14/14，strict gate 的 13/14 原收據及兩條 caught-error 的原生 trace 證據分別保留。預設／全後端 SDK 均完成 checkout 外的安裝與執行驗證；4,914 個歷史證據檔與 Cargo.lock 未改。這是本機交付驗收，不另宣稱已重跑完整歷史 native corpus 或效能量測。

## R11～R13 完成紀錄

[整合 checkpoint](migration-audit-r11-r13/CHECKPOINT.md) 已完成全部 79 個 libc symbols 的實際執行、11 項完整 workload 的效能優化及統一 Rust source SDK。原里程碑通過 1,448 項 workspace 測試、八種 backend 組合、11 個受影響 gates／20,145 個未改案例，並有 592 個新 execution cases。R12 的 libc execution 為 1.041x、AST lowlevel 為 1.361x native；本次交付改動不另宣稱新效能數字。原始來源及歷史收據的 hashes 保留，R14 的新版 SDK 安裝驗證另存。

## R04～R10 完成紀錄

[完整模組計畫](migration-audit-r4-r10-plan.md) 接續 AST 公開圖操作、Capstone 5.0.7 來源對齊、callback／引擎生命週期驗證、明確的容器操作及任意 bytes metadata；R05 沿用已完成的 ADR-143。詳細實作、驗證入口與保留邊界見 [整合 checkpoint](migration-audit-r4-r10/CHECKPOINT.md)。

最終來源的 96 個 adapters 共重播 395,820 筆案例：385,516 個既有目標結果與 10,304 個新增案例相符；舊 MOV 預期的 168 個差異仍保留，另以現行 native 重複核對。20 個受影響 adapters 共 244 項 gate 檢查／38,188 個案例通過；完整 workspace fmt／check／Clippy、1,423 項測試與 Debug／Release 建置通過。8 種 LLVM／Z3／Bitwuzla 組合及公開 Solver converter 測試全部通過，來源 pins 一致。新 gates 為 12/12、14/14、12/12、14/14、12/12，四種 shadow 均零差異；短 Python loader 對應 C++ 來源的 size accounting 與 strict v5 原收據均明載。[最終驗收](migration-audit-r4-r10/validation.json) 為 `passed=true`，ADR-145 與本輪 claim 已關閉，依指示於 R10 停下。

R07／R08 已補上先前缺少的 clear／erase 後 throw／null、跨架構且目的已有 array 的原生證據。另實測確認 capture 釋放時間、退休引擎洩漏與 donor 借用的原生／Rust 差異；這些差異保留並加測試，不視為全面原生生命週期等價。R09 新增原生 slot 規則的型別化編輯與程序內位址排序入口，原始 Rust Vec 的任意操作仍保留明確邊界。

## R01～R03 後續實作

[完整模組計畫](migration-audit-r1-r3-plan.md) 已完成：R01 補齊 MOV lane／taint，R02 交付持續狀態的 DOT lifter 與 Context 入口，R03 公開 Z3／Bitwuzla backend AST converter。[整合驗收](migration-audit-r1-r3/validation.json) 為 `passed=true`：三項新 diff 合計 5,472 個案例全部相符，各自 gate 為 14/14、14/14、12/12，四種 shadow 均零差異；完整驗證與相容邊界見 [整合 checkpoint](migration-audit-r1-r3/CHECKPOINT.md)。

88 個舊 adapters 的 380,044 個案例全部與原固定 native 相符；Rust 保留其中 379,876 個原預期，另有 168 個 MOV lane 案例改採現行 Triton 的修正結果。這 168 個輸入各以現行 native 執行兩次並與重建 Rust 核對，完整 SIMD corpus 的 11,491 個案例也全部對照現行 native；舊錄製與 `passed=false` 的歷史重播收據保留。連同新案例，最終 91 個 adapters 共驗收 385,516 個不同案例；168 個重錄輸入未重複計數。11 個受影響舊 gates 中 10 個原始通過，指令形式 gate 保留 6 個舊 MOV 預期差異，其餘 13 項品質檢查通過，另以新版 native 證據完成驗收。

完整 workspace 基準的 1,388 項測試通過；之後限定 DOT 的修改另通過 70 項 AST、6 項公開 DOT、2 項 adapter 測試，以及最終全 workspace fmt／check／Clippy／Debug／Release 檢查。8 種 LLVM／Z3／Bitwuzla 組合與 7 項公開 converter 測試通過；9,894 個歷史證據檔及舊依賴版本／checksums 皆保留。

R01 另對照目前 sibling Triton 的封存來源與 runtime，不更換舊固定基準。DOT 比較映射不同程序的 allocation IDs，保留節點共享、synthetic variable IDs、邊、重複 records 及多行 metadata 的內部順序；頂層完整 records 的排列不列入跨程序等價。SMT converter 回傳可直接組合的 backend AST；Z3 建構時會為其共用 thread-local context 選用原生 C++ 列印模式，僅此缺少 safe-binding 的 setter 使用隔離且附 SAFETY 說明的 FFI。

以下「直接證據」保留修正前盤點的重現結果，不能解讀為後續實作仍有相同缺口。最新完成狀態以此節、狀態表與連結 checkpoint 為準。

「核心已移植」不等於原版所有公開接口、所有可觀察行為、驗證與套件交付均已完成。本報告把確定缺口、相容性邊界、尚缺驗證及交付／效能工作分別標明；後三者不能被誤讀為整個演算法尚未移植，也不能從已完成清單中消失。

## 核對方法與目前證據

- 比較 Ferriton 的固定基準 `rust/oracle-native/triton-pinned` 與目前 `../Triton/src`：納入 C/C++ headers、implementations、Python、spec、assembly 等來源類型，排除編譯產物。固定基準有 345 個來源檔；344 個內容相同（忽略 CRLF/LF），1 個改動；目前 Triton 另新增 1 個測試檔。
- 改動為 `libtriton/arch/arm/aarch64/aarch64Semantics.cpp` 的 `mov_s`。新增檔案為 `testers/unittests/test_aarch64_operands.py`。
- 初次盤點根 workspace 的 103 個 members、13 個 production `*-core` packages、其實作來源、原版 header 宣告及各模組 checkpoint／plan。名稱不同的 API 不直接算缺失；例如 `Context::getSymbolicEngine` 已有 `symbolic_registry`／`symbolic_registry_mut`，不能列為未移植。
- 初次盤點時，[LLVM validation](llvm-integration/validation.json) 的 `passed` 為 true；重新計算其中 1,078 個來源／錄製檔 SHA256，當時全部符合。這是 ADR-143 修改 production 前的核對結果，不是最新來源的 hash 驗證，也不表示本次重新跑過全部歷史測試。
- [ADR-143 checkpoint](arm-instruction-forms-unit/CHECKPOINT.md) 記錄 33,278 個新 cases、346,766 個 retained cases，合計 380,044 個 native/Rust cases、88 個 adapters、1,368 個 workspace tests，new gate 為 14/14。這些是修正前的既有驗證結果；本次 R01～R03 另外重建並重播這 380,044 個案例，結果另存，固定來源仍未涵蓋目前 Triton 新增的 MOV 修正。
- 初次盤點實際執行目前 Triton 的 `test_aarch64_operands.py`，8 個 unittest 方法全部通過（其中包含多組 subtests）。另以獨立的 Rust consumer 編譯連結當時 Ferriton production cores：MOV lane 與 taint 各有一個明確失敗；extended ADD 控制案例通過。ADR-143 未修改該 MOV 寫回路徑，本次提交前未重跑這個 consumer。

最新 [PORT_MAP.md](arm-instruction-forms-integration/PORT_MAP.md) 的 **88/88 是驗證 adapter 的完成數**，不是原版來源模組或公開 API 的完成率；先前 LLVM 的 87/87 也是相同口徑。本報告沒有把機械式函式名稱比對當成完整 API 等價證明。

提交前核對發現，[Complete ARM instruction-form compatibility](arm-instruction-forms-plan.md) 已由 commit `93c5399` 完成，MAP 頂端 ADR-143 已關閉 claim `codex-arm-instruction-forms-2026-11-27`，並有完成 checkpoint／validation receipt。因此 R05 不再列為當前欠項；保留編號供先前清單對照。相容基準仍是 `0ff0315…`，不能把這項完成解讀為也包含目前 sibling Triton 的新版 MOV 修正 R01。該 survey 的 528／6,114 個缺席 sample signatures 只是歷史 triage 候選，不是缺 handler／缺 form／bug 的數目。該模組的實作及驗證檔案不是本次盤點所建立或修改。

## 15 類盤點項目的目前狀態

R01～R13 已有完成的模組里程碑；R07／R08 保留實測的 Rust ownership 差異。R14 已交付 CI／平台建置與本機驗證，其他 host 的實際驗收仍待執行；R15 已整理統一契約、來源盤點及驗收入口。保留原編號，避免與先前清單的引用混淆。

| ID | 部分 | 判定 | 尚需處理的具體內容 |
| --- | --- | --- | --- |
| R01 | 目前 Triton 的 AArch64 MOV lane 修正 | **完成；整合驗收通過** | [Checkpoint](aarch64-mov-lanes-unit/CHECKPOINT.md)：未修改 lane、舊目的符號依賴、taint 聯集與原版新增 regression；3,375 個 exact cases。 |
| R02 | DOT lifting | **完成；整合驗收通過** | [Checkpoint](dot-unit/CHECKPOINT.md)：AST／expression 入口、slice、legend／metadata、持續 lifter／Context 狀態、MSVC 共用 root metadata 次序與 allocation-ID 比較規則；1,139 個 exact cases。 |
| R03 | SMT converter 對外接口 | **完成；整合驗收通過** | [Checkpoint](smt-converter-unit/CHECKPOINT.md)：Triton→Z3、Z3→Triton、Triton→Bitwuzla 與 variables／symbols／sorts 存取；958 個 exact cases、公開 backend consumers。 |
| R04 | AST 低階公開 API | **接口與原生驗證完成** | [Checkpoint](ast-lowlevel-unit/CHECKPOINT.md)：父節點列舉／管理、祖先 traversal、cached width setter、collect、實際 children 容器的可變借用；426 個 exact cases。原始編輯需顯式維護圖關係／init，弱父節點與安全釋放另有測試。 |
| R05 | ARM operand／指令形式的等價驗證 | **固定基準內已完成；不再列為欠項** | ADR-143 已交付 267 個 native dispatch routes 的來源定義 forms／aliases／errors 及 owner／scoped instruction／block callers；33,278 個新 cases、14/14 gate。相容目標與有限驗證邊界見完成 checkpoint，不擴張為整個 ARM ISA 或所有輸入的窮盡證明。 |
| R06 | 解碼器版本與任意 opcode 相容 | **來源版本對齊與驗證完成** | [Checkpoint](decoder-alignment/CHECKPOINT.md)：實際 Capstone 5.0.7 來源、保留 0.14.0／0.18.0 bindings；1,062 個 scenarios 含 121,603 組 buffers、完整 Thumb16。修正 AArch64 長 buffer 的已解碼 bytes 回傳；不宣稱窮盡 32-bit opcodes。 |
| R07 | 執行中 callback list 修改 | **例外／null 已驗證；保留安全擴充及釋放差異** | [Checkpoint](lifetime-audit-unit/CHECKPOINT.md)：clear／erase 後 throw、null 與重試的 defined 行為相符；ordinary return 的安全停止規則及執行中 capture 延後至返回才釋放，仍是明示 Rust 差異。 |
| R08 | 引擎 copy／assignment、Context lifecycle、donor／alias ownership | **缺少的跨架構驗證已補齊；ownership 差異保留** | [Checkpoint](lifetime-audit-unit/CHECKPOINT.md)：已有目的 array 的跨架構 assignment、width error 與後續寫入、明確 callback dispatch 中引擎替換已有原生證據；donor 借用錯誤／強引用、Context drop 釋放退休引擎及 destructor timing 不承諾原生 raw-pointer 等價。 |
| R09 | Instruction／BasicBlock／effect 容器語意 | **型別化容器操作與驗證完成；原始 Vec 邊界保留** | [Checkpoint](value-container-unit/CHECKPOINT.md)：replace／insert／erase-range／resize 保留目的 slot 的初始化 Thumb；effect 提供實際程序內位址排序，531 個 exact cases。不同程序的指標順序與任意原始 Vec 編輯不承諾 C++ 等價。 |
| R10 | metadata 字串與有效輸入範圍 | **安全物件範圍的任意 bytes metadata 已完成** | [Checkpoint](metadata-bytes-unit/CHECKPOINT.md)：新增無損 bytes 建構／讀寫／lookup／hash／copy／輸出，涵蓋 AST、variable、expression、path、instruction／block、owner／scoped lifter 與 callback 配置；既有 UTF-8 API 保留，無效 UTF-8 的 text view／錯誤規則明載。原生 malformed／dangling／allocation-failure 範圍仍有限制。 |
| R11 | AArch64 libc stub 全符號執行驗證 | **全部 79 個入口已執行並通過差分** | [Checkpoint](libc-stubs-execution-unit/CHECKPOINT.md)：保留 79,935 bytes 與 79 symbols；381 scenarios、393 calls、592 exact cases，兩次 native repeats、四種 shadow 及 14/14 gate。 |
| R12 | 效能收尾 | **完整 11 項 workload 均快於 native** | [R12 release](migration-audit-r11-r13/PERFORMANCE-r12-optimized-candidate.md)：11 項 workload、17,805 cases、35,610 exact replays；libc execution 1.041x、AST lowlevel 1.361x；registry 與 memory sync fast path、AST hash/ownership 優化均保留 focused proof。 |
| R13 | 統一 Rust 套件交付 | **已完成獨立 Rust SDK 安裝驗證；後續改動須重新封裝驗證** | [ferriton crate](ferriton/README.md) 匯出 13 cores；版本化依賴、內含 Capstone 的 source SDK，已通過獨立 consumer、全部 backend 編譯與 hashes 驗證。crates.io 發布及原版 Python／C++ 介面不屬本次範圍。 |
| R14 | 跨平台建置、native dependencies 與持續驗證 | **CI／建置支援已交付；其他 host 的實測待完成** | [平台入口](migration-audit-r14-r15/platform/README.md) 涵蓋三個 OS 的最低 Rust／stable、Linux 八種 backend、versioned SDK 配置與獨立安裝；本機 Windows 有完整新驗收。Linux／macOS 的實際 runner，以及乾淨 Windows／macOS 的 optional native SDK 部署仍待驗證。 |
| R15 | 整庫驗收與移植台帳收尾 | **契約／台帳與統一驗收入口已交付** | [契約](migration-audit-r14-r15/contracts.md) 對照 90 include／46 原版 caller 檔與 29 能力／排除契約，列出來源、入口、證據及未覆蓋邊界；[統一 verifier](migration-audit-r14-r15/verify.py) 檢查當前來源、安裝、gates 與歷史保留。不是所有原版 API／合法輸入的等價證明。 |

## 修正前缺口的直接證據與其餘邊界

### R01：目前來源同步與實際錯誤

目前 [Triton MOV implementation](../../Triton/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp) 的 `mov_s`，在目的暫存器帶 vector-index／VAS 時，先讀取 parent vector，再以 extract／concat 保留其他 lane；taint 使用 union。

修正前的 [Ferriton move_live](arm-context-core/src/execution.rs) 只在 `kind == 206`（MOVK）讀取原目的值並採 union。一般 MOV 路徑沒有 lane insertion，會將來源 element 延伸後寫回整個目的向量。以下為該盤點時的重現；後續 R01 已補齊 lane insertion／union，並另錄目前 native 案例，舊 source pin／recordings 保留。

本次獨立 Rust consumer 的輸出：

```text
MOV_LANE actual=00000000000000000000000011223344
current_triton_expected=11223344ffffffffffffffffffffffff
matches=false

MOV_TAINT actual=false current_triton_expected=true matches=false

ADD_UXTB actual=71210cd348 current_triton_expected=71210cd348 matches=true
```

MOV lane opcode 為 `01 64 1c 6e`，來源 Q0 為 `112233445566778899aabbccddeeff00`、目的 Q1 為全 1。taint 案例為來源未 taint、目的已 taint。ADD 控制案例 opcode 為 `c8 0e 20 8b`，X22=`0x71210cd220`、X0=`0x25`。

原版實際執行指令：

```powershell
# Working directory: ../Triton
.\.venv\Scripts\python.exe src\testers\unittests\test_aarch64_operands.py
# Ran 8 tests ... OK
```

初次盤點的 Rust consumer 位於本機 `%TEMP%\Ferriton-migration-audit\repro`，連結當時的 production core、使用根目錄相同的 Capstone patch；該重現未改寫 workspace、原版測試或 recordings。後續 [R01 checkpoint](aarch64-mov-lanes-unit/CHECKPOINT.md) 已補上符號 lane、重新賦值、taint、六種 caller 與原版 regression 驗證。

### R02–R04：核心存在但對外契約尚有缺項

- **DOT（修正前）**：原版 [liftingToDot.cpp](../../Triton/src/libtriton/engines/lifters/liftingToDot.cpp) 與 `Context::liftToDot` 均有公開入口；歷史 [symbolic export checkpoint](symbolic-export-unit/CHECKPOINT.md) 的 DOT open 狀態現由 [R02 checkpoint](dot-unit/CHECKPOINT.md) 接續。已新增公開 DOT implementation 與持續狀態／allocation identity 契約。
- **SMT interoperability（修正前）**：原版 [tritonToZ3.hpp](../../Triton/src/libtriton/includes/triton/tritonToZ3.hpp) 公開 `convert`、`symbols`、`variables`；[z3ToTriton.hpp](../../Triton/src/libtriton/includes/triton/z3ToTriton.hpp) 公開 reverse `convert`；[tritonToBitwuzla.hpp](../../Triton/src/libtriton/includes/triton/tritonToBitwuzla.hpp) 公開 `convert`、`getVariables`、`getBitvectorSorts`。盤點時 Rust 只有 solver 對外入口；後續 [R03 checkpoint](smt-converter-unit/CHECKPOINT.md) 已交付三個公開 converter、inventories 與直接 backend AST consumers，參見 [solver lib](solver-core/src/lib.rs)。
- **AST（修正前）**：原版 [ast.hpp](../../Triton/src/libtriton/includes/triton/ast.hpp) 公開 `getParents`、兩個 `setParent` overload、`removeParent`、`setBitvectorSize`，並有 free `parentsExtraction`。Rust [shared AST implementation](ast-foundation-unit/src/port.rs) 的 `set_parent`、`remove_parent`、`live_parents` 都是 private；外部只有 `parent_count`／`has_parent`，沒有祖先列舉入口與直接 width setter。`children()` 回傳複製的 Vec，`resize_children()` 只允許縮短；不是原版 mutable vector reference 的完整替代。`AstContext::collect` 也僅是 private helper。55 個 node kinds 的一般建構、求值、printer 與內部父關係維護已存在，不應說整個 AST 沒移植。

以上不要求保留 C++ 原名稱或 raw pointer；缺的是相應能力的安全公開接口與驗證。`AstContext::getArraySize` 雖留在原版 header，來源找不到對應 definition，因此未把單純的未匹配名稱計成已證實缺功能。

### R05–R10：修正前記錄與保留的邊界

以下為修正前盤點保留的來源註記；R06～R10 最新狀態以上表與後續 checkpoint 為準。解碼器已對齊 5.0.7，例外 callback／跨架構 array 已補驗證，任意 bytes 以新介面提供，不再沿用舊版欠項敘述。

- **ISA routing 與 decoded/prepared forms（R05 已完成）**：先前 [ARM32 completion checkpoint](arm32-completion-unit/CHECKPOINT.md)、[SIMD checkpoint](aarch64-simd-unit/CHECKPOINT.md)、[memory checkpoint](aarch64-memory-unit/CHECKPOINT.md)、[comparison checkpoint](aarch64-comparison-unit/CHECKPOINT.md) 的有限形式證據，已由後續 [ADR-143 checkpoint](arm-instruction-forms-unit/CHECKPOINT.md) 與 [reviewed form manifest](arm-instruction-forms-integration/form-manifest.json) 補上整個固定來源模組的驗收。所有 267 routes 有 witnesses，278 個 instruction-dependent predicates 均有兩側觀測；不可再以舊 checkpoint 的局部範圍斷言此模組仍未交付。任意 graph／callback／lifetime 交互仍須按 R07／R08 各自判定。
- **歷史 LEA 未量測註記**：[LEA validity checkpoint](lea-register-validity-unit/CHECKPOINT.md) 曾記載 zero-width displacement 的 GPR-width fallback 未量測；它不是缺程式碼的證據，也不能不對照後續 ADR-143 manifest 就沿用為當前 R05 欠項。segment LEA arithmetic 已在後續單元完成，不能再列為未移植。
- **Decoder**：[decoder integration](decoder-properties/README.md) 記錄 Capstone 5.0.6／5.0.7 的不同；本次 production-only consumer 也仍編譯 `capstone-sys 0.18.0`，沒有進行解碼器升版。
- **Active callbacks**：[removal checkpoint](callback-removal-unit/CHECKPOINT.md) 明載 erased active anchor 的停止 traversal 是 Rust extension，active erasure followed by exception 仍是另個 lifetime 問題；[clear checkpoint](callback-clear-unit/CHECKPOINT.md) 明載 active scoped clear 的 Rust-only 行為與 clear-then-throw／null 未 characterization。不能用 idle replay 代替這些情境的驗證。
- **Engine copy／Context**：[engine copy README](symbolic-engine-copy-unit/README.md) 仍明載跨架構＋已有目的 array 的排除項；同架構 populated／orphaned array assignment 已有測試，不能一併說沒做。[lifecycle plan](engine-lifecycle-plan.md) 保留 suspended engine-call destruction／destructor aliases 等範圍；[concrete transplant](arm-context-core/src/concrete_state.rs) 與具體 callback dispatch 會在 donor／owner 借用衝突時回傳 Rust error。重複 `init_engines` 保留 retired owners 至 Context drop；不宣稱原生漏失 raw-pointer owners 在 Context 銷毀後的 lifetime 相同。
- **容器／順序**：[instruction plan](instruction-plan.md) 明確不承諾 equivalent-key member 的 allocator pointer sequence；[BasicBlock plan](basic-block-plan.md) 明確區分自身 assign／remove 的 native slot rules，與外部任意 Vec 編輯的 Rust move 語意。native unordered inventories 的 observation 也採 membership／sorted snapshots，未建立原指標／hash iteration order 的完全相容契約。
- **字串**：[statement AST plan](ast-statement-plan.md) 對 arbitrary invalid UTF-8 保留獨立 API/domain decision。目前 AST string、variable aliases/comments 等使用 Rust `String`，支援合法 UTF-8 與內嵌 NUL；不能因此宣稱任意 C++ byte string 完整相容。

### R11–R12：修正前的執行與效能證據

本節保留初次盤點時的缺口與測量；目前已完成全部 symbols 的 execution 與完整 workload 優化，以上方完成紀錄、狀態表及 R11～R13 checkpoint 為準。

[libc checkpoint](libc-stubs-unit/CHECKPOINT.md) 明載完整 image／79 symbols 均已交付。執行過的 routine 為 `abs`、`atoi`、`ffs`、`memcpy`、`memset`、`strcmp`、`strlen`、`toupper`；其餘符號沒有被這個 milestone 的實際執行證據涵蓋。不能把 71 個未執行符號算成 71 個未移植函式。

初次盤點需要接受或優化的效能結果：

| 項目 | 已記錄結果 | 限制 |
| --- | --- | --- |
| [Solver Z3 simplify](solver-unit/CHECKPOINT.md) | 3.360 ms native／6.166 ms Rust，Rust 約慢 1.84 倍 | warmed caller fixture，非所有 Solver 操作。 |
| [Synthesis 完整 corpus](synthesis-unit/CHECKPOINT.md) | 3.355 ms native／3.422 ms Rust，約慢 2% | 部分 successful subsets 較快，不能替代完整 corpus 結果。 |
| [libc 完整 fixture](libc-stubs-unit/CHECKPOINT.md) | 1.112 ms native／2.130 ms Rust，約慢 1.92 倍 | 包含 image load、guest execution、觀察、JSON／bridge。 |
| [AST bitvector adapter](ast-bitvector-unit/README.md) | 明載慢於 Python baseline | JSON／PyO3 crossing 影響大；typed-core 性能未由此證明。 |

這些是功能移植完成後的效能限制，不是尚缺相同名稱演算法的證據，也不能直接推論整個實際應用程式的速度。

### R13–R15：修正前的交付與驗收證據

以下為初次盤點的佈局／文件狀態。R13 已有統一 facade／獨立 SDK，R14 已新增 CI 與平台入口，R15 已統一契約及修正台帳；其他 host 的實測仍保留為未完成。

- [根 Cargo.toml](../Cargo.toml) 只有 `[workspace]`；13 個 production cores 全部 `publish=false`。AArch64／ARM32／AST 等 8 個 core 使用 `../*-unit/src/port.rs`，不具備目前形狀即可各自發佈的獨立 package layout；另有未附 registry version 的 path dependencies。這不妨礙本機 path dependency 使用，但套件發布仍需處理。
- `python/ferriton_*`、PyO3 scenario／shadow wrappers 是 characterization transport。它們沒有提供原版 `import triton` 的完整 objects、namespaces、Python operators／callbacks API。原版 C++ headers／ABI、CMake install 與 wheel／distribution 整合也未交付為 Ferriton 相容套件。若交付範圍只維持 Rust library，這些屬「原版呼叫端替換尚未交付」，不自動變成當前 ARM 核心的 blocker。
- 最新 [LLVM checkpoint](llvm-unit/CHECKPOINT.md) 的驗證 host 是 Windows x64 MSVC；其他 host 尚無同等里程碑證據。根目錄沒有 `.github/workflows`／root README，尚無公開套件的持續平台矩陣與統一入口文件；backend SDK、DLL、library paths 目前由本地 dev-env 腳本準備。
- MAP 頂端 ADR-143 正確記載 ARM instruction-form 完成，但末段仍有 `ARM instruction semantics / IR integration | Open; blocked on engines` 等歷史狀態；GLOSSARY 也有舊的 semantics-open 敘述。原 `triton-plan.md` 是 Python adapter／scripts 的早期分析，不能當成目前 C++ library 的剩餘模組清單。
- 已有受封存的 native/Rust corpora、affected gates、feature 矩陣與個別 upstream-test capture；尚沒有把目前 Triton 所有 module／public capability／original caller tests 對應到同一份整庫驗收清單。不能從 adapter gate 全過推導原版所有 API 都可呼叫。

## 整個原版仍未移植、但原本就不在 ARM 範圍內的部分

[ADR-001](DECISIONS.md) 明確只選 ARM32／AArch64。若「完成」改以整個原版 Triton 為目標，還需：

| 範圍 | 尚未移植內容 |
| --- | --- |
| x86／x86-64 | CPU、register／specification、disassembly glue、instruction semantics、架構整合，及 i386 System V／x86-64 System V／x86-64 MS libc guest stubs。 |
| RISC-V 32／64 | CPU、register／specification、disassembly glue、instruction semantics、架構整合。 |

目前 `Architecture` enum 只有 AArch64／Arm32，workspace 也沒有上述架構的 production cores。這些不能算 ARM 範圍內漏做的 handler，但仍是相對「整個原版」的移植缺項。

## 不應誤列為新的移植欠項

- **舊清單的 IRBuilder／自訂語義流程已補齊**：[ADR-138 checkpoint](ir-builder-unit/CHECKPOINT.md) 於 2026-11-26 交付公開 `pre_ir_init`／`post_ir_init`、prepared instruction／block build 與 owner／scoped caller；[公開實作](arm-context-core/src/ir_builder.rs)、[custom_ir example](arm-context-core/examples/custom_ir.rs) 與 [public tests](arm-context-core/tests/ir_builder.rs) 均已存在。自訂 register／memory effects 的建立與後續一般 ARM 執行已整合，因此「前後處理主要只有內部可用，仍需補完整公開流程」是過期狀態，不再單列為功能缺口。IR 流程遇到任意 active callback reset／engine replacement／alias／destructor 的限制仍歸 R07／R08；AST 低階接口缺項另歸 R04。
- Solver 的 Z3／Bitwuzla 查詢、Synthesis passes、LLVM forward／reverse conversion／O3、ARM IR builder、Python／SMT program export、一般 memory concretization callbacks、segment LEA、ARM instruction dispatch 核心已有實作與後續完成證據。R03 特別指出的是 converter 的外部互操作接口，不是說查詢／轉換演算法全未移植。
- LLVM 的 general control-flow reconstruction／JIT，以及 ARM 原版就不支援的 LD1／LD2、DUP、XTN2、floating arithmetic、部分 PAC／AUT／PSTATE／LDAXP／STLXP forms，不能自動算成「原版有、Ferriton 沒移植」。若要擴充這些能力，是另個目標。
- Capstone、Z3、Bitwuzla、LLVM 的底層 native libraries 是目前明確保留的外部依賴。移植 Triton integration 不等於重寫這四套上游引擎。
- uninitialized Thumb、null/dangling-pointer dereference、越界 opcode buffer、native iterator invalidation 的 ordinary-return 等 undefined behavior，不應透過重現崩潰來補齊。與它們相鄰但尚未 characterization 的定義內情境，仍應另外列出而非全部當作 UB。

本次確認的是上述具體缺口、明確保留的相容性邊界及收尾工作，並未建立原版所有合法輸入的完整等價證明；因此也不再聲稱「只剩幾個大模組，其他全部完成」。
