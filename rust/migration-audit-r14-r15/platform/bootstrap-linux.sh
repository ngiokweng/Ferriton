#!/usr/bin/env bash
# CI preparation for Ubuntu 24.04 x86_64; no developer machine settings are changed.
set -euo pipefail
: "${GITHUB_ENV:?This preparation script runs in GitHub Actions}"

task_native_root="${1:?Pass a writable native SDK directory}"
mkdir -p "$task_native_root"
task_native_root="$(cd "$task_native_root" && pwd)"

sudo apt-get update
sudo apt-get install -y curl gnupg unzip pkg-config libgmp-dev libmpfr-dev ninja-build
curl --fail --location https://apt.llvm.org/llvm-snapshot.gpg.key |
  gpg --dearmor > "$task_native_root/llvm-archive-keyring.gpg"
sudo install -m 644 "$task_native_root/llvm-archive-keyring.gpg" /usr/share/keyrings/ferriton-llvm.gpg
echo 'deb [signed-by=/usr/share/keyrings/ferriton-llvm.gpg] https://apt.llvm.org/noble/ llvm-toolchain-noble-20 main' |
  sudo tee /etc/apt/sources.list.d/ferriton-llvm.list
sudo apt-get update
task_llvm_version='1:20.1.8~++20250804090239+87f0227cb601-1~exp1~20250804210352.139'
sudo apt-get install -y "llvm-20-dev=$task_llvm_version" "libclang-20-dev=$task_llvm_version"
test "$(/usr/lib/llvm-20/bin/llvm-config --version)" = '20.1.8'

python -m pip install 'meson==1.9.1'
curl --fail --location --retry 3 \
  https://github.com/Z3Prover/z3/releases/download/z3-4.13.3/z3-4.13.3-x64-glibc-2.35.zip \
  --output "$task_native_root/z3.zip"
echo "32c7377026733c9d7b33c21cd77a68f50ba682367207b031a6bfd80140a8722f  $task_native_root/z3.zip" | sha256sum --check
unzip -q "$task_native_root/z3.zip" -d "$task_native_root"
curl --fail --location --retry 3 \
  https://codeload.github.com/bitwuzla/bitwuzla/tar.gz/refs/tags/0.11.0 \
  --output "$task_native_root/bitwuzla.tar.gz"
echo "97d916f5d5fbc79a39ad3d3f95b4871de0fb20d001045289a414826873821d41  $task_native_root/bitwuzla.tar.gz" | sha256sum --check
tar -xzf "$task_native_root/bitwuzla.tar.gz" -C "$task_native_root"
(
  cd "$task_native_root/bitwuzla-0.11.0"
  python configure.py release --shared --no-testing --no-unit-testing --no-mimalloc --no-lto \
    --prefix "$task_native_root/bitwuzla"
  meson configure build --libdir lib
  meson compile -C build -j 2
  meson install -C build
)

task_z3_root="$task_native_root/z3-4.13.3-x64-glibc-2.35"
{
  echo "LLVM_SYS_201_PREFIX=/usr/lib/llvm-20"
  echo "LIBCLANG_PATH=/usr/lib/llvm-20/lib"
  # z3-sys probes pkg-config before applying the explicit SDK search path.
  # Do not let Ubuntu's Z3 library override bindings from the pinned headers.
  echo 'Z3_NO_PKG_CONFIG=1'
  echo "Z3_LIBRARY_PATH_OVERRIDE=$task_z3_root/bin"
  echo "Z3_SYS_Z3_HEADER=$task_z3_root/include/z3.h"
  echo 'Z3_SYS_Z3_VERSION=4.13.3'
  echo "BITWUZLA_LIB_DIR=$task_native_root/bitwuzla/lib"
  echo "BITWUZLA_INCLUDE_DIR=$task_native_root/bitwuzla/include"
  echo "LD_LIBRARY_PATH=$task_z3_root/bin:$task_native_root/bitwuzla/lib:/usr/lib/llvm-20/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
} >> "$GITHUB_ENV"
