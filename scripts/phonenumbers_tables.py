"""Pack the prefix data of phonenumbers into the binary tables of oxiport-phonenumbers.

Usage: python scripts/phonenumbers_tables.py <folder that holds the original phonenumbers package>

A table holds the sorted prefixes, the entry of each prefix, the entries and the strings. An entry is a list of
language and string numbers. The names table maps a region and a language to a string number instead.
"""

from __future__ import annotations

import importlib
import struct
import sys
from pathlib import Path
from typing import Any

PACKAGE = Path(__file__).parent.parent / "packages/phonenumbers"
OUTPUT = PACKAGE / "python/oxiport_phonenumbers/tables"
NO_LANGUAGE = 0xFF


class Strings:
    """Strings numbered in the order in which they were first seen."""

    def __init__(self) -> None:
        self.numbers: dict[str, int] = {}

    def number(self, text: str) -> int:
        return self.numbers.setdefault(text, len(self.numbers))

    def pack(self) -> bytes:
        return pack_slices([text.encode() for text in self.numbers])


def pack_slices(slices: list[bytes]) -> bytes:
    ends = [0]
    for part in slices:
        ends.append(ends[-1] + len(part))
    return struct.pack(f"<{len(ends)}I", *ends) + b"".join(slices)


def pack_sections(*sections: bytes) -> bytes:
    return b"".join(struct.pack("<I", len(section)) for section in sections) + b"".join(sections)


def pack_items(value: Any, languages: Strings, strings: Strings) -> bytes:
    if isinstance(value, dict):
        pairs = [(languages.number(language), text) for language, text in value.items()]
    else:
        pairs = [(NO_LANGUAGE, text) for text in value]
    return b"".join(struct.pack("<I", strings.number(text) << 8 | language) for language, text in pairs)


def pack_prefixes(data: dict[str, Any]) -> bytes:
    prefixes = list(data)
    assert prefixes == sorted(prefixes) and all(p.isdigit() and p[0] != "0" and len(p) <= 9 for p in prefixes)
    languages, strings, entries = Strings(), Strings(), {}
    numbers = [entries.setdefault(pack_items(value, languages, strings), len(entries)) for value in data.values()]
    assert len(languages.numbers) < NO_LANGUAGE
    return pack_sections(
        struct.pack(f"<{len(prefixes)}I", *map(int, prefixes)),
        struct.pack(f"<{len(numbers)}H", *numbers),
        pack_slices(list(entries)),
        languages.pack(),
        strings.pack(),
    )


def pack_names(data: dict[str, dict[str, str]]) -> bytes:
    languages = list(next(iter(data.values())))
    assert list(data) == sorted(data) and languages == sorted(languages)
    assert all(list(names) == languages for names in data.values())
    strings = Strings()
    numbers = [strings.number(text) for names in data.values() for text in names.values()]
    return pack_sections(
        pack_slices([region.encode() for region in data]),
        pack_slices([language.encode() for language in languages]),
        struct.pack(f"<{len(numbers)}H", *numbers),
        strings.pack(),
    )


def write_parts(folder: str, function: str, size: int) -> None:
    """Write modules like the original's data files, which hold 10,000 prefixes each."""
    for number in range(-(-size // 10_000)):
        text = f"""\"\"\"Part {number} of the prefixes, taken from the Rust core.\"\"\"

from .. import _core, _live
from ..util import u

data = _live.part(_core.{function}(), {number})
"""
        path = PACKAGE / f"python/oxiport_phonenumbers/{folder}/data{number}.py"
        path.write_text(text, encoding="utf-8", newline="\n")


def main(source: str) -> None:
    sys.path.insert(0, source)

    def load(module: str, name: str) -> Any:
        return getattr(importlib.import_module(f"phonenumbers.{module}"), name)

    tables = {
        "geocoder": pack_prefixes(load("geodata", "GEOCODE_DATA")),
        "carrier": pack_prefixes(load("carrierdata", "CARRIER_DATA")),
        "timezone": pack_prefixes(load("tzdata", "TIMEZONE_DATA")),
        "names": pack_names(load("geodata.locale", "LOCALE_DATA")),
    }
    for name, table in tables.items():
        (OUTPUT / f"{name}.bin").write_bytes(table)
        print(f"{name}: {len(table):,} bytes")
    write_parts("geodata", "geocode_data", len(load("geodata", "GEOCODE_DATA")))
    write_parts("carrierdata", "carrier_data", len(load("carrierdata", "CARRIER_DATA")))
    write_parts("tzdata", "timezone_data", len(load("tzdata", "TIMEZONE_DATA")))


if __name__ == "__main__":
    main(sys.argv[1])
