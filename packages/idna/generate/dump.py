"""Writes what this Python knows about every code point, as runs of equal values."""

from __future__ import annotations

import json
import sys
import unicodedata

HANGUL_SECONDS = [*range(0x1161, 0x1176), *range(0x11A8, 0x11C3)]


def composing() -> set[int]:
    """The code points that can join with a character before them in NFC."""
    seconds = set(HANGUL_SECONDS)
    for code in range(sys.maxunicode + 1):
        parts = unicodedata.decomposition(chr(code)).split()
        if len(parts) == 2 and parts[0][0] != "<" and unicodedata.normalize("NFC", chr(code)) == chr(code):
            seconds.add(int(parts[1], 16))
    return seconds


def main() -> None:
    seconds = composing()
    runs: list[list[object]] = []
    last: list[object] | None = None
    for code in range(sys.maxunicode + 1):
        char = chr(code)
        category = unicodedata.category(char)
        alone = 0xD800 <= code < 0xE000 or unicodedata.normalize("NFC", char) == char
        values = [
            category != "Cn",
            unicodedata.bidirectional(char),
            category[0] == "M",
            unicodedata.name(char, "") != "",
            unicodedata.combining(char),
            not alone or code in seconds,
            category,
            unicodedata.decomposition(char),
        ]
        if values != last:
            runs.append([code, *values])
            last = values
    json.dump({"version": unicodedata.unidata_version, "runs": runs}, sys.stdout)


main()
