# ARM form recording archives

The gzip files retain the original recorded bytes, including every preserved
recording prefix and observer-repair before-image. They replace oversized raw
Git blobs without changing any expected output or verification receipt.
`manifest.json` seals both the compressed and original bytes with SHA256.

Restore missing raw recordings before running the module verifier:

```powershell
python rust/arm-instruction-forms-archive/evidence.py
```

Check every archive and any existing raw recording without writing files:

```powershell
python rust/arm-instruction-forms-archive/evidence.py --check
```

Restoration refuses to overwrite a different existing recording. Per-shard
native preflight output is temporary; the complete native recording remains
archived. Compiler outputs and Python/native runtimes retain the repository's
existing build and restoration requirements.
