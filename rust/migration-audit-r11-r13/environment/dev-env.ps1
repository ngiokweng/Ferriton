param([switch]$Solvers, [switch]$Llvm)

# Set only this PowerShell process's environment; no machine PATH changes.
& {
$ErrorActionPreference = 'Stop'
$taskRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$taskVsRoot = (& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1).Trim()
if (!$taskVsRoot) { throw 'MSVC x64 Build Tools were not found.' }
$taskVcvars = Join-Path $taskVsRoot 'VC\Auxiliary\Build\vcvars64.bat'
$taskEnvironment = & cmd.exe /d /s /c "`"$taskVcvars`" >nul && set"
if ($LASTEXITCODE -ne 0) { throw 'MSVC environment initialization failed.' }
foreach ($taskLine in $taskEnvironment) {
    if ($taskLine -match '^([^=]+)=(.*)$') {
        [Environment]::SetEnvironmentVariable($matches[1], $matches[2], 'Process')
    }
}
$env:PATH = (Join-Path $taskVsRoot 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin') + ';' + $env:PATH
$env:PYO3_PYTHON = (Get-Command python.exe).Source
$env:FERRITON_NATIVE_ROOT = Join-Path $taskRoot 'target\migration-audit-r11-r13\native'
if ($Solvers -or $Llvm) {
    $taskSolverRoot = Join-Path $taskRoot 'target\solver-native'
    $env:Z3_LIBRARY_PATH_OVERRIDE = Join-Path $taskSolverRoot 'z3-4.13.3-x64-win\bin'
    $env:Z3_SYS_Z3_VERSION = '4.13.3'
    $env:Z3_SYS_Z3_HEADER = Join-Path $taskSolverRoot 'z3-4.13.3-x64-win\include\z3.h'
    $env:LIBCLANG_PATH = Join-Path $taskSolverRoot 'venv\Lib\site-packages\clang\native'
    $env:BITWUZLA_LIB_DIR = Join-Path $taskSolverRoot 'bitwuzla-shared'
    $env:BITWUZLA_INCLUDE_DIR = Join-Path $taskSolverRoot 'Bitwuzla-Win64-x86_64-static\include'
    $env:PATH = $env:BITWUZLA_LIB_DIR + ';' + $env:Z3_LIBRARY_PATH_OVERRIDE + ';' + $env:PATH
}
if ($Llvm) {
    $env:LLVM_SYS_201_PREFIX = Join-Path $taskRoot 'target\llvm-native\clang+llvm-20.1.8-x86_64-pc-windows-msvc'
    $env:PATH = (Join-Path $env:LLVM_SYS_201_PREFIX 'bin') + ';' + $env:PATH
}
}
