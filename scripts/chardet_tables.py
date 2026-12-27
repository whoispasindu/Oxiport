"""Generate packages/chardet/src/tables from the models and the registry of the original, and Python's codecs."""

from __future__ import annotations

import argparse
import codecs
import math
import re
import struct
import sys
import types
import unicodedata
from itertools import product
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "packages" / "chardet"
OUTPUT = ROOT / "src" / "tables"
CODECS = [
    "big5hkscs",
    "cp932",
    "cp949",
    "euc_jis_2004",
    "euc_kr",
    "gb18030",
    "johab",
    "shift_jis_2004",
    "shift_jis",
]
JAMO = bytes([0xA4, 0xD4])
UNDEFINED = 0xFFFF
OTHER, LETTER, MARK, SPACE, SEPARATOR, CONTROL, UNSURE, FORMAT = range(8)
GROUPS = {
    "L": LETTER,
    "M": MARK,
    "Zs": SPACE,
    "Zl": SEPARATOR,
    "Zp": SEPARATOR,
    "Cn": UNSURE,
    "Cf": FORMAT,
    "C": CONTROL,
}


def bitmap(numbers: list[int], size: int) -> bytes:
    bits = bytearray(size // 8)
    for number in numbers:
        bits[number >> 3] |= 1 << (number & 7)
    return bytes(bits)


def is_valid(codec: str, data: bytes, final: bool = True) -> bool:
    try:
        codecs.getincrementaldecoder(codec)().decode(data, final)
    except UnicodeError:
        return False
    return True


def one_byte(codec: str, byte: int) -> tuple[int, int]:
    """Return the character of a single byte and the number of its category."""
    from oxiport_chardet.pipeline.confusion import CATEGORY_TO_INT

    try:
        text = bytes([byte]).decode(codec)
    except UnicodeError:
        return UNDEFINED, CATEGORY_TO_INT["Cn"]
    if len(text) != 1:
        return UNDEFINED, CATEGORY_TO_INT["Cn"]
    return ord(text), CATEGORY_TO_INT[unicodedata.category(text)]


def characters() -> bytes:
    from oxiport_chardet.registry import REGISTRY

    return b"".join(struct.pack("<HB", *one_byte(name, byte)) for name in REGISTRY for byte in range(256))


def two_bytes(codec: str) -> bytes:
    """Return which single bytes are valid, which ones need a second byte, and the valid pairs."""
    single = [byte for byte in range(256) if is_valid(codec, bytes([byte]))]
    lead = [byte for byte in range(256) if byte not in single and is_valid(codec, bytes([byte]), final=False)]
    assert set(range(128)) <= set(single)
    pairs = [
        (first - 128) << 8 | second
        for first in lead
        for second in range(256)
        if is_valid(codec, bytes([first, second]))
    ]
    return bitmap(single, 256) + bitmap(lead, 256) + bitmap(pairs, 128 * 256)


def three_bytes(codec: str) -> bytes:
    """Return the valid second and third bytes after 0x8F in EUC-JP."""
    assert all(is_valid(codec, bytes([0x8F, second]), final=False) for second in range(256))
    found = [(a, b) for a, b in product(range(256), repeat=2) if is_valid(codec, bytes([0x8F, a, b]))]
    assert all(first >= 128 for first, _ in found)
    return bitmap([(first - 128) << 8 | second for first, second in found], 128 * 256)


def jamo() -> bytes:
    """Return the valid bytes in the three places of a composed syllable in EUC-KR."""
    good = [0xA1, 0xBF, 0xD4]
    result = b""
    for place in range(3):
        parts = [[*good[:place], byte, *good[place + 1 :]] for byte in range(256)]
        valid = [part[place] for part in parts if is_valid("euc_kr", JAMO + b"".join(bytes([0xA4, x]) for x in part))]
        result += bitmap(valid, 256)
    return result


def multibyte() -> bytes:
    return b"".join(map(two_bytes, CODECS)) + three_bytes("euc_jis_2004") + jamo()


def group(char: int) -> int:
    category = unicodedata.category(chr(char))
    return GROUPS.get(category, GROUPS.get(category[0], OTHER))


def read_categories() -> list[int]:
    """Return the group of every character in the committed table."""
    data = (OUTPUT / "categories.bin").read_bytes()
    starts = [int.from_bytes(data[at : at + 3], "little") for at in range(0, len(data), 4)]
    result: list[int] = []
    for index, end in enumerate([*starts[1:], sys.maxunicode + 1]):
        result += [data[index * 4 + 3]] * (end - starts[index])
    return result


def categories(known: list[int] | None = None) -> bytes:
    """Return where a new group of characters begins. Groups that differ from the known ones become unsure."""
    result = b""
    last = None
    for char in range(sys.maxunicode + 1):
        value = group(char)
        if known and known[char] != value:
            value = UNSURE
        if value != last:
            result += char.to_bytes(3, "little") + bytes([value])
            last = value
    return result


def scripts() -> bytes:
    """Return where another script begins in the UTF-16 units, and the number of the script."""
    from oxiport_chardet.pipeline.escape import _script_sets

    units, _ = _script_sets()
    starts = [unit for unit in range(65536) if unit == 0 or units[unit] != units[unit - 1]]
    return b"".join(struct.pack("<HB", unit, units[unit]) for unit in starts)


def script_sets() -> list[str]:
    """Return the sets of scripts that every script is written together with."""
    from oxiport_chardet.pipeline.escape import _script_sets

    return [hex(sets % (1 << 128)) for sets in _script_sets()[1]]


def lone_characters() -> bytes:
    """Return the characters that are likely to be the only one between two shifts in UTF-7."""
    from oxiport_chardet.pipeline.escape import _plausible_lone_unit

    surrogates = range(0xD800, 0xE000)
    return bitmap([unit for unit in range(65536) if unit not in surrogates and _plausible_lone_unit(unit)], 65536)


class Models:
    """The models in the order of the registry, each encoding's in the order of the original."""

    def __init__(self) -> None:
        from oxiport_chardet.models import get_enc_index
        from oxiport_chardet.registry import REGISTRY

        index = get_enc_index()
        assert set(index) <= set(REGISTRY)
        self.first: dict[str, int] = {}
        self.all: list[tuple[str, bytes, str]] = []
        for name in REGISTRY:
            self.first[name] = len(self.all)
            self.all += index.get(name, [])
        self.languages = sorted({language for language, _, _ in self.all} | self.registry_languages())

    @staticmethod
    def registry_languages() -> set[str]:
        from oxiport_chardet.registry import REGISTRY

        return {language for encoding in REGISTRY.values() for language in encoding.languages}

    def weights(self) -> bytes:
        """Return, for every pair of bytes, the models that have it and its weight in them."""
        lists: list[bytearray] = [bytearray() for _ in range(65536)]
        for number, (_, table, _) in enumerate(self.all):
            for match in re.finditer(rb"[^\0]", table, re.DOTALL):
                lists[match.start()] += struct.pack("<HB", number, match[0][0])
        starts = [0]
        for entries in lists:
            starts.append(starts[-1] + len(entries))
        return struct.pack("<65537I", *starts) + b"".join(lists)

    def row_maxima(self) -> bytes:
        """Return the largest weight of every model for every first byte."""
        from oxiport_chardet.models import get_rowmax

        maxima = get_rowmax()
        return bytes(maxima[key][row] for row in range(256) for _, _, key in self.all)

    def norms(self) -> bytes:
        from oxiport_chardet.models import _get_model_norms, get_language_norms

        ours, language = _get_model_norms(), get_language_norms()
        return b"".join(struct.pack("<2d", ours[key], language[key]) for _, _, key in self.all)


def pairs() -> tuple[list[str], bytes]:
    """Return the pairs of encodings that are easily confused, and the bytes that differ with their categories."""
    from oxiport_chardet.pipeline.confusion import CATEGORY_TO_INT, load_confusion_data
    from oxiport_chardet.registry import REGISTRY

    numbers = {name: number for number, name in enumerate(REGISTRY)}
    rows, data = [], b""
    for (first, second), (_, table) in load_confusion_data().items():
        rows.append(f"({numbers[first]}, {numbers[second]}, {len(data) // 3}, {len(table)})")
        for byte, (one, two) in sorted(table.items()):
            data += bytes([byte, CATEGORY_TO_INT[one], CATEGORY_TO_INT[two]])
    return rows, data


def constant(name: str, kind: str, rows: list[str]) -> str:
    return f"pub static {name}: [{kind}; {len(rows)}] = [\n" + "".join(f"    {row},\n" for row in rows) + "];\n"


def names(models: Models, confused: list[str]) -> str:
    from oxiport_chardet.models import _LANGUAGE_SCALE_FACTOR, ART_LANGUAGE, RARE_LANGUAGES, infer_language
    from oxiport_chardet.registry import REGISTRY

    language = {name: number for number, name in enumerate(models.languages)}
    assert len(language) <= 64
    labels: dict[str, int] = {}
    encodings = []
    for number, (name, info) in enumerate(REGISTRY.items()):
        for label in (name, *(alias.lower() for alias in info.aliases)):
            labels.setdefault(label, number)
        undefined = [byte for byte in range(256) if one_byte(name, byte)[0] == UNDEFINED]
        mask = struct.unpack("<4Q", bitmap(undefined, 256))
        known = infer_language(name)
        count = sum(key.split("/", 1)[1] == name for _, _, key in models.all)
        encodings.append(
            f'Encoding {{ name: "{name}", era: {int(info.era)}, cjk: {str(info.is_multibyte_cjk).lower()}, '
            f"language: {'None' if known is None else f'Some({language[known]})'}, "
            f"models: ({models.first[name]}, {count}), undefined: [{', '.join(map(hex, mask))}] }}"
        )
    roots = [round(_LANGUAGE_SCALE_FACTOR * math.sqrt(value)) for value in range(256)]
    rare = sum(1 << language[name] for name in RARE_LANGUAGES)
    return "\n".join(
        [
            "//! Generated by scripts/chardet_tables.py.\n",
            "use super::Encoding;\n",
            constant("ENCODINGS", "Encoding", encodings),
            constant("LABELS", "(&str, u8)", [f'("{label}", {number})' for label, number in sorted(labels.items())]),
            constant("LANGUAGES", "&str", [f'"{name}"' for name in models.languages]),
            constant("MODEL_LANGUAGES", "u8", [str(language[name]) for name, _, _ in models.all]),
            constant("PAIRS", "(u8, u8, u16, u8)", confused),
            constant("ROOTS", "u8", list(map(str, roots))),
            constant("SCRIPT_SETS", "u128", script_sets()),
            f"pub const RARE: u64 = {rare:#x};\n",
            f"pub const ART: u8 = {language[ART_LANGUAGE]};\n",
        ]
    )


def tables() -> dict[str, bytes]:
    """Return the contents of all files but the one that depends on the Unicode version."""
    models = Models()
    rows, differences = pairs()
    return {
        "names.rs": names(models, rows).encode(),
        "weights.bin": models.weights(),
        "maxima.bin": models.row_maxima(),
        "norms.bin": models.norms(),
        "pairs.bin": differences,
        "characters.bin": characters(),
        "multibyte.bin": multibyte(),
        "scripts.bin": scripts(),
        "lone.bin": lone_characters(),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--check", action="store_true", help="only tell whether the files are up to date")
    modes.add_argument("--merge", action="store_true", help="only mark characters that this Python sees differently")
    options = parser.parse_args()
    package = types.ModuleType("oxiport_chardet")
    package.__path__ = [str(ROOT / "python" / "oxiport_chardet")]
    sys.modules["oxiport_chardet"] = package
    if options.merge:
        (OUTPUT / "categories.bin").write_bytes(categories(read_categories()))
        return
    if options.check:
        stale = [name for name, data in tables().items() if (OUTPUT / name).read_bytes() != data]
        known = read_categories()
        if any(value not in (UNSURE, group(char)) for char, value in enumerate(known)):
            stale.append("categories.bin")
        sys.exit(f"Out of date: {', '.join(stale)}" if stale else 0)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for name, data in tables().items():
        (OUTPUT / name).write_bytes(data)
    (OUTPUT / "categories.bin").write_bytes(categories())


if __name__ == "__main__":
    main()
