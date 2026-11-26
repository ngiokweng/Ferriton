"""Add the verification package to the workspace without altering production dependencies."""

from pathlib import Path


def main():
    """Insert the new member once and retain every existing workspace member."""
    root = Path(__file__).resolve().parents[2]
    path = root / "Cargo.toml"
    text = path.read_text(encoding="utf-8-sig")
    if '"rust/concrete-state-unit"' not in text:
        path.write_text(text.replace('members = [', 'members = ["rust/concrete-state-unit", ', 1), encoding="utf-8")


if __name__ == "__main__":
    main()
