"""Generate packages/inflect/src/tables.rs from packages/inflect/python/oxiport_inflect/original.py."""

from __future__ import annotations

import argparse
import importlib
import re
import sys
import types
from collections import defaultdict
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
PKG_ROOT = ROOT / "packages" / "inflect" / "python"
PKG_DIR = PKG_ROOT / "oxiport_inflect"
SRC_DIR = ROOT / "packages" / "inflect" / "src"
OUTPUT = SRC_DIR / "tables.rs"
IMPORT_RE = re.compile(r"use crate::tables::(?:\{([^}]+)\}|([A-Z0-9_]+));")


def _identity(fn: Any) -> Any:
    return fn


def load_original() -> types.ModuleType:
    pkg = types.ModuleType("oxiport_inflect")
    pkg.__path__ = [str(PKG_DIR)]
    pkg.__package__ = "oxiport_inflect"
    sys.modules["oxiport_inflect"] = pkg
    if str(PKG_ROOT) not in sys.path:
        sys.path.insert(0, str(PKG_ROOT))
    try:
        importlib.import_module("oxiport_inflect._support")
    except ImportError:
        support = types.ModuleType("oxiport_inflect._support")
        support.pass_none = _identity  # type: ignore[attr-defined]
        support.typechecked = _identity  # type: ignore[attr-defined]
        support.windowed_complete = None  # type: ignore[attr-defined]
        sys.modules["oxiport_inflect._support"] = support
    return importlib.import_module("oxiport_inflect.original")


def used_tables() -> list[str]:
    names: set[str] = set()
    for path in SRC_DIR.glob("*.rs"):
        if path == OUTPUT:
            continue
        text = path.read_text(encoding="utf-8")
        for match in IMPORT_RE.finditer(text):
            names.update(re.findall(r"[A-Z0-9_]+", match.group(1) or match.group(2)))
    return sorted(names)


def rust_str(text: str) -> str:
    escaped = text.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def flatten_map(mapping: dict[str, Any], prefix: str = "") -> dict[str, str]:
    flat: dict[str, str] = {}
    for key, value in mapping.items():
        full = f"{prefix}:{key}" if prefix else key
        if isinstance(value, dict):
            flat.update(flatten_map(value, full))
        else:
            flat[full] = value
    return flat


def render_table(name: str, groups: dict[int, set[str]]) -> str:
    lines = ["#[rustfmt::skip]", f"pub static {name}: Table = Table(&["]
    for size in sorted(groups):
        items = ", ".join(rust_str(word) for word in sorted(groups[size]))
        lines.append(f"    ({size}, &[{items}]),")
    lines.append("]);")
    return "\n".join(lines)


def render_map(name: str, mapping: dict[str, str]) -> str:
    lines = ["#[rustfmt::skip]", f"pub static {name}: Map = Map(&["]
    for key in sorted(mapping):
        lines.append(f"    ({rust_str(key)}, {rust_str(mapping[key])}),")
    lines.append("]);")
    return "\n".join(lines)


def render_item(name: str, value: Any) -> str:
    if isinstance(value, dict):
        if all(isinstance(k, int) for k in value):
            groups = {k: set(v) for k, v in value.items()}
            return render_table(name, groups)
        return render_map(name, flatten_map(value))
    if isinstance(value, (set, list, tuple)):
        by_size: dict[int, set[str]] = defaultdict(set)
        for word in value:
            by_size[len(word)].add(word)
        return render_table(name, by_size)
    raise TypeError(f"unsupported table type for {name}: {type(value).__name__}")


def generate() -> str:
    original = load_original()
    by_upper = {
        name.upper(): value for name, value in vars(original).items() if isinstance(value, (dict, set, list, tuple))
    }
    blocks = [
        "//! Inflection tables generated from `original.py` by `scripts/inflect_tables.py`.",
        "use crate::table::{Map, Table};",
    ]
    blocks.extend(render_item(name, by_upper[name]) for name in used_tables())
    return "\n\n".join(blocks) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="exit non-zero if tables.rs is out of date")
    args = parser.parse_args()

    rendered = generate()
    if args.check:
        current = OUTPUT.read_text(encoding="utf-8") if OUTPUT.exists() else ""
        if current != rendered:
            print(f"{OUTPUT} is out of date; run scripts/inflect_tables.py", file=sys.stderr)
            sys.exit(1)
        return

    OUTPUT.write_text(rendered, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
