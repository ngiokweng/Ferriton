# Reuse the pinned SMT/MSVC environment while selecting the isolated LLVM SDK.
. (Join-Path $PSScriptRoot '..\solver-fixtures\dev-env.ps1')
$llvmTaskSdk = Join-Path $PSScriptRoot '..\..\target\llvm-native\clang+llvm-20.1.8-x86_64-pc-windows-msvc'
$env:LLVM_SYS_201_PREFIX = [IO.Path]::GetFullPath($llvmTaskSdk)
$env:PATH = (Join-Path $env:LLVM_SYS_201_PREFIX 'bin') + ';' + $env:PATH
$env:PYTHONPATH = (Join-Path $PSScriptRoot 'python-runtime') + ';' + $env:PYTHONPATH
