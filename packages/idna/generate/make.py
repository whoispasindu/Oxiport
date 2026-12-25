"""Writes `src/unicode_tables.rs` from what several Python versions know about Unicode.

Run it with the path of every supported Python, oldest first:

    python generate/make.py python3.10 python3.11 python3.12 python3.13 python3.14 python3.15

A code point that is not assigned in the oldest version, or about which two versions disagree,
is marked as unstable: the Rust code leaves it to Python.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

END = 0x110000
BIDI = ("", "L", "R", "AL", "AN", "EN", "ES", "CS", "ET", "ON", "BN", "NSM")
OTHER_BIDI = len(BIDI)
MARK, NAMED, UNSTABLE, CHECK_NFC = 0x10, 0x20, 0x40, 0x80
PER_LINE = 4


def dump(python: str) -> dict:
    script = Path(__file__).with_name("dump.py")
    return json.loads(subprocess.run([python, "-I", str(script)], capture_output=True, check=True).stdout)


def expand(runs: list[list]) -> list[tuple]:
    values: list[tuple] = [()] * END
    for run, after in zip(runs, [*runs[1:], [END]]):
        values[run[0] : after[0]] = [tuple(run[1:])] * (after[0] - run[0])
    return values


def pack(values: tuple) -> int:
    _, bidi, mark, named, combining, check_nfc, _, _ = values
    packed = BIDI.index(bidi) if bidi in BIDI else OTHER_BIDI
    packed |= MARK * mark | NAMED * named | CHECK_NFC * check_nfc
    return packed | combining << 8


def main() -> None:
    dumps = [dump(python) for python in sys.argv[1:]]
    tables = [expand(each["runs"]) for each in dumps]
    runs: list[tuple[int, int]] = []
    for code, values in enumerate(zip(*tables)):
        first = values[0]
        packed = pack(first) if first[0] and all(other == first for other in values) else UNSTABLE
        if not runs or runs[-1][1] != packed:
            runs.append((code, packed))
    write(runs, [each["version"] for each in dumps])


def write(runs: list[tuple[int, int]], versions: list[str]) -> None:
    pairs = [f"(0x{code:x}, 0x{packed:x})," for code, packed in runs]
    lines = ["    " + " ".join(pairs[at : at + PER_LINE]) for at in range(0, len(pairs), PER_LINE)]
    known = ", ".join(f'"{version}"' for version in versions)
    text = "\n".join(
        [
            "//! Made by `generate/make.py`. Do not edit.",
            "",
            "/// The Unicode versions that the table is true for.",
            f"pub const VERSIONS: [&str; {len(versions)}] = [{known}];",
            "",
            "/// The first code point of each run, with what is true for all of the run.",
            "#[rustfmt::skip]",
            f"pub static RUNS: [(u32, u16); {len(runs)}] = [",
            *lines,
            "];",
            "",
        ]
    )
    Path(__file__).parent.parent.joinpath("src", "unicode_tables.rs").write_text(text, encoding="utf-8", newline="\n")


main()
