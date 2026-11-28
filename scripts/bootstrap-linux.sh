#!/usr/bin/env bash
# SDK preparation for Ubuntu 24.04 x86_64. Uses sudo for system development
# packages; SDK downloads/builds stay outside Cargo target/.
set -euo pipefail
task_script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
task_native_root="${1:-$task_script_dir/../.native/linux-x86_64}"
mkdir -p "$task_native_root"
task_native_root="$(cd "$task_native_root" && pwd)"
if [ "$(uname -m)" != x86_64 ] || ! grep -q '^VERSION_ID="24.04"$' /etc/os-release ||
   ! grep -q '^ID=ubuntu$' /etc/os-release; then
  echo 'Automatic Linux installation supports Ubuntu 24.04 x86_64 only.' >&2
  exit 1
fi

# Use the same manifest and verified download cache as the Windows installer.
mapfile -t task_inputs < <(python - "$task_script_dir" "$task_native_root" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, sys.argv[1])
import native
cache = Path(sys.argv[2]) / "downloads"
print(native.PINS["linux"]["llvm_package"])
print(native.PINS["versions"]["meson"])
print(native.fetch("z3_linux", cache))
print(native.fetch("bitwuzla_source", cache))
PY
)
test "${#task_inputs[@]}" -eq 4

sudo apt-get update
sudo apt-get install -y curl gnupg unzip pkg-config libgmp-dev libmpfr-dev ninja-build
curl --fail --location https://apt.llvm.org/llvm-snapshot.gpg.key |
  gpg --dearmor > "$task_native_root/llvm-archive-keyring.gpg"
sudo install -m 644 "$task_native_root/llvm-archive-keyring.gpg" /usr/share/keyrings/ferriton-llvm.gpg
echo 'deb [signed-by=/usr/share/keyrings/ferriton-llvm.gpg] https://apt.llvm.org/noble/ llvm-toolchain-noble-20 main' |
  sudo tee /etc/apt/sources.list.d/ferriton-llvm.list
sudo apt-get update
task_llvm_version="${task_inputs[0]}"
sudo apt-get install -y "llvm-20-dev=$task_llvm_version" "libclang-20-dev=$task_llvm_version"
test "$(/usr/lib/llvm-20/bin/llvm-config --version)" = '20.1.8'

python -m pip install "meson==${task_inputs[1]}"
mkdir -p "$task_native_root/build"
if [ ! -d "$task_native_root/z3" ]; then
  unzip -q "${task_inputs[2]}" -d "$task_native_root/build"
  mv "$task_native_root/build/z3-4.13.3-x64-glibc-2.35" "$task_native_root/z3"
fi
if [ ! -f "$task_native_root/bitwuzla/lib/libbitwuzla.so" ]; then
  tar -xzf "${task_inputs[3]}" -C "$task_native_root/build"
  (
  cd "$task_native_root/build/bitwuzla-0.11.0"
  python configure.py release --shared --no-testing --no-unit-testing --no-mimalloc --no-lto \
    --prefix "$task_native_root/bitwuzla"
  meson configure build --libdir lib
  meson compile -C build -j 2
  meson install -C build
  )
fi
if [ ! -e "$task_native_root/llvm" ]; then
  ln -s /usr/lib/llvm-20 "$task_native_root/llvm"
fi
if [ -n "${GITHUB_ENV:-}" ]; then
  python "$task_script_dir/native.py" env --root "$task_native_root" --shell github >> "$GITHUB_ENV"
fi
echo "SDKs prepared in $task_native_root. Use scripts/native.py run -- <command>."
