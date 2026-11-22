param(
    [string]$TritonRoot = (Join-Path $PSScriptRoot '..\..\..\Triton'),
    [string]$PythonExe = 'python'
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$TritonRoot = (Resolve-Path $TritonRoot).Path
$capstoneTag = '5.0.7'
$capstoneCommit = '52c66920fc7bfa15fd9626dfd9f646c698aaa99b'
$capstoneSource = Join-Path $PSScriptRoot "capstone-$capstoneTag"
$capstoneBuild = Join-Path $PSScriptRoot 'capstone-507-build'
$capstonePrefix = Join-Path $PSScriptRoot 'capstone-507-prefix'
$tritonBuild = Join-Path $PSScriptRoot 'triton-507-build'
$probeBuild = Join-Path $PSScriptRoot 'cpu-probe-build'

$vsWhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
if (!(Test-Path -LiteralPath $vsWhere)) {
    throw "Visual Studio Build Tools were not found at $vsWhere"
}
$vsRoot = (& $vsWhere -latest -products '*' -property installationPath | Select-Object -First 1).Trim()
if (!$vsRoot) {
    throw 'vswhere did not return a Visual Studio installation.'
}
$cmake = Join-Path $vsRoot 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
if (!(Test-Path -LiteralPath $cmake)) {
    throw "Visual Studio CMake was not found at $cmake"
}

if (!(Test-Path -LiteralPath $TritonRoot)) {
    throw "Triton source directory does not exist: $TritonRoot"
}
if (!(Test-Path -LiteralPath $capstoneSource)) {
    git clone --depth 1 --branch $capstoneTag https://github.com/capstone-engine/capstone.git $capstoneSource
    if ($LASTEXITCODE -ne 0) { throw 'Could not fetch the Capstone source.' }
}
$actualCapstoneCommit = (& git -C $capstoneSource rev-parse HEAD).Trim()
if ($actualCapstoneCommit -ne $capstoneCommit) {
    throw "Expected Capstone $capstoneTag at $capstoneCommit, found $actualCapstoneCommit."
}

& $cmake -S $capstoneSource -B $capstoneBuild -G 'Visual Studio 18 2026' `
    -DCAPSTONE_INSTALL=ON `
    -DCAPSTONE_BUILD_TESTS=OFF `
    -DCAPSTONE_BUILD_CSTOOL=OFF `
    -DCAPSTONE_ARCHITECTURE_DEFAULT=OFF `
    -DCAPSTONE_ARM_SUPPORT=ON `
    -DCAPSTONE_ARM64_SUPPORT=ON `
    -DCAPSTONE_BUILD_DIET=OFF
if ($LASTEXITCODE -ne 0) { throw 'Capstone configuration failed.' }
& $cmake --build $capstoneBuild --config Release --target capstone_static --parallel 4
if ($LASTEXITCODE -ne 0) { throw 'Capstone build failed.' }
& $cmake --install $capstoneBuild --config Release --prefix $capstonePrefix
if ($LASTEXITCODE -ne 0) { throw 'Capstone install failed.' }

$pythonPath = (& $PythonExe -c 'import sys; print(sys.executable)').Trim()
if ($LASTEXITCODE -ne 0 -or !$pythonPath) { throw "Python could not be started: $PythonExe" }
$sourceCommit = (& git -C $TritonRoot rev-parse HEAD).Trim()
$buildNumber = (Get-Content -Raw (Join-Path $TritonRoot '.build_number')).Trim()
Write-Host "Building Triton source commit $sourceCommit (build $buildNumber) against Capstone $capstoneTag."

& $cmake -S $TritonRoot -B $tritonBuild -G 'Visual Studio 18 2026' `
    -DZ3_INTERFACE=OFF `
    -DBITWUZLA_INTERFACE=OFF `
    -DLLVM_INTERFACE=OFF `
    -DBOOST_INTERFACE=OFF `
    -DBUILD_EXAMPLES=OFF `
    -DENABLE_TEST=OFF `
    -DPYTHON_BINDINGS=ON `
    -DPYTHON_BINDINGS_AUTOCOMPLETE=OFF `
    "-DPYTHON_EXECUTABLE=$pythonPath" `
    "-DCAPSTONE_INCLUDE_DIRS=$(Join-Path $capstonePrefix 'include')" `
    "-DCAPSTONE_LIBRARIES=$(Join-Path $capstonePrefix 'lib\capstone.lib')"
if ($LASTEXITCODE -ne 0) { throw 'Triton configuration failed.' }
& $cmake --build $tritonBuild --config Release --target python-triton --parallel 4
if ($LASTEXITCODE -ne 0) { throw 'Triton build failed.' }

$module = Join-Path $tritonBuild 'src\libtriton\Release\triton.pyd'
if (!(Test-Path -LiteralPath $module)) { throw "Expected Python module was not produced: $module" }
Copy-Item -LiteralPath $module -Destination (Join-Path $PSScriptRoot 'triton.pyd') -Force
$env:TRITON_EXPECTED_BUILD = $buildNumber
& $PythonExe (Join-Path $PSScriptRoot 'check_oracle.py')
if ($LASTEXITCODE -ne 0) { throw 'The freshly built Triton Python module failed its source-location/version check.' }

& $cmake -S (Join-Path $PSScriptRoot 'cpu_probe') -B $probeBuild -G 'Visual Studio 18 2026' `
    "-DTRITON_SOURCE=$TritonRoot" `
    "-DTRITON_BUILD=$tritonBuild" `
    "-DTRITON_CAPSTONE_INCLUDE=$(Join-Path $capstonePrefix 'include')" `
    "-DPython3_EXECUTABLE=$pythonPath"
if ($LASTEXITCODE -ne 0) { throw 'Native CPU probe configuration failed.' }
& $cmake --build $probeBuild --config Release --target cpu_probe _arm_operand_oracle _symbolic_variable_oracle _modes_oracle --parallel 4
if ($LASTEXITCODE -ne 0) { throw 'Native CPU probe build failed.' }
& (Join-Path $probeBuild 'Release\cpu_probe.exe')
if ($LASTEXITCODE -ne 0) { throw 'Native CPU probe behavior assertions failed.' }

Write-Host "Oracle ready at $(Join-Path $PSScriptRoot 'triton.pyd')"

