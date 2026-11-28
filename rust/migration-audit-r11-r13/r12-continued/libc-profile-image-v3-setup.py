"""Copy the sealed profiler snapshot and split full-image write/sync costs."""

import hashlib
import json
from pathlib import Path
import shutil
import tomllib

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).parent
BASE = ROOT / "target/r12-libc-profile/ferriton-0.1.0-sdk"
ROOT_COPY = ROOT / "target/r12-libc-profile-image-v3/ferriton-0.1.0-sdk"
LABELS = ("image_cpu_write", "image_btree_collect", "image_symbolic_sync", "image_symbolic_erase_loop")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def replace(path, old, new, label, changes):
    text = path.read_text(encoding="utf-8")
    if text.count(old) != 1:
        raise RuntimeError(f"Expected exactly one {label} anchor")
    path.write_text(text.replace(old, new), encoding="utf-8")
    changes.append({"path": path.relative_to(ROOT_COPY).as_posix(), "label": label,
                    "modified_sha256": digest(path)})


def guard(index):
    return '\n        #[cfg(feature = "stage-profile")]\n        let _stage_profile = ferriton_profile::Guard::new(' + str(index) + ');\n'


def main():
    if ROOT_COPY.exists():
        raise RuntimeError("Preserve existing image split snapshot; do not overwrite it")
    shutil.copytree(BASE, ROOT_COPY)
    changes = []
    profile = ROOT_COPY / "ferriton-profile/src/lib.rs"
    text = profile.read_text(encoding="utf-8")
    existing_count = int(next(line.split("=")[1].split(";")[0] for line in text.splitlines() if line.startswith("const COUNT:")))
    if existing_count != 25:
        raise RuntimeError(f"Expected 25 initial profile labels, found {existing_count}")
    text = text.replace(f"const COUNT:usize={existing_count};", f"const COUNT:usize={existing_count + len(LABELS)};")
    old = "\"ast_collect\"];"
    if text.count(old) != 1:
        raise RuntimeError("Profile label table changed")
    text = text.replace(old, '"ast_collect",' + ",".join(json.dumps(label) for label in LABELS) + "];")
    profile.write_text(text, encoding="utf-8")
    changes.append({"path": profile.relative_to(ROOT_COPY).as_posix(), "label": "append-image-stages", "modified_sha256": digest(profile)})

    workspace = ROOT_COPY / "Cargo.toml"
    with workspace.open("a", encoding="utf-8", newline="\n") as file:
        file.write('\n[profile.image-instrumented]\ninherits = "instrumented"\n')
    changes.append({"path": workspace.relative_to(ROOT_COPY).as_posix(), "label": "image-instrumented-profile", "modified_sha256": digest(workspace)})

    context = ROOT_COPY / "rust/arm-context-core/src/lib.rs"
    replace(context,
            '        } else {\n            self.cpu_mut()?.write_concrete_memory_area(address, bytes);\n        }\n        self.sync_memory(address, bytes.len())',
            '        } else {' + guard(25) + '            self.cpu_mut()?.write_concrete_memory_area(address, bytes);\n        }\n        {' + guard(27) + 'self.sync_memory(address, bytes.len())}',
            "image-cpu-write-and-sync", changes)
    replace(context,
            '                let symbolic = &mut self.state_mut()?.symbolic;\n                for at in addresses(address, size) {',
            '                let symbolic = &mut self.state_mut()?.symbolic;' + guard(28) + '                for at in addresses(address, size) {',
            "symbolic-erase-loop", changes)

    aarch64 = ROOT_COPY / "rust/aarch64-core/src/port.rs"
    replace(aarch64,
            '            self.memory = bytes\n                .iter()\n                .enumerate()\n                .map(|(i, &byte)| (address.wrapping_add(i as u64), byte))\n                .collect();',
            '            self.memory = {' + guard(26) + '                bytes\n                    .iter()\n                    .enumerate()\n                    .map(|(i, &byte)| (address.wrapping_add(i as u64), byte))\n                    .collect()\n            };',
            "first-btree-collect", changes)
    primary = json.loads((HERE / "libc-profile-instrumented.json").read_text(encoding="utf-8"))
    receipt = {"passed": True, "parent_snapshot": str(BASE),
               "parent_snapshot_compiled_source_sha256": primary["compiled_source_sha256"],
               "sdk_archive_sha256": primary["sdk_archive_sha256"], "adapter_sources_at_copy": primary["adapter_sources_at_copy"],
               "additional_stages": list(LABELS),
               "instrumentation_changes": changes,
               "snapshot_source_sha256": {str(path.relative_to(ROOT_COPY)): digest(path)
                                          for path in ROOT_COPY.rglob("*") if path.is_file()}}
    (HERE / "libc-profile-image-v3-snapshot.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": True, "snapshot": str(ROOT_COPY), "stages": LABELS, "files": len(receipt["snapshot_source_sha256"])}, indent=2))


if __name__ == "__main__":
    main()
