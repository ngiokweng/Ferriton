# Import the installed MSVC toolchain for native dependencies built outside CMake.
& {
$ErrorActionPreference = 'Stop'
$installation = & 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe' -latest -products '*' -property installationPath
$vcvars = Join-Path $installation 'VC\Auxiliary\Build\vcvars64.bat'
$environmentLines = & cmd.exe /d /s /c "`"$vcvars`" >nul && set"
if ($LASTEXITCODE -ne 0) { throw 'MSVC environment initialization failed.' }
foreach ($line in $environmentLines) {
    if ($line -match '^([^=]+)=(.*)$') {
        [Environment]::SetEnvironmentVariable($matches[1], $matches[2], 'Process')
    }
}
$solverRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..\target\solver-native')).Path
$env:PATH = (Join-Path $solverRoot 'venv\Scripts') + ';' + $env:PATH
$env:Z3_LIBRARY_PATH_OVERRIDE = Join-Path $solverRoot 'z3-4.13.3-x64-win\bin'
$env:Z3_SYS_Z3_VERSION = '4.13.3'
$env:Z3_SYS_Z3_HEADER = Join-Path $solverRoot 'z3-4.13.3-x64-win\include\z3.h'
$env:LIBCLANG_PATH = Join-Path $solverRoot 'venv\Lib\site-packages\clang\native'
$env:BITWUZLA_LIB_DIR = Join-Path $solverRoot 'bitwuzla-shared'
$env:BITWUZLA_INCLUDE_DIR = Join-Path $solverRoot 'Bitwuzla-Win64-x86_64-static\include'
$env:PATH = $env:BITWUZLA_LIB_DIR + ';' + $env:Z3_LIBRARY_PATH_OVERRIDE + ';' + $env:PATH
$env:PYTHONPATH = (Join-Path $PSScriptRoot 'python-runtime') + ';' + $env:PYTHONPATH
}
