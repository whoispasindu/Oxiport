"""Compares the port with the original on random garbled text and options."""

from __future__ import annotations

import importlib
import random
import re
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_ftfy as port
from oxiport_ftfy.bad_codecs import utf8_variants as port_variants

original = pytest.importorskip("ftfy")
original_variants = pytest.importorskip("ftfy.bad_codecs.utf8_variants")

KINDS = [*original.badness.MOJIBAKE_CATEGORIES.values(), *original.chardata.UTF8_CLUES.values()]
CHARACTERS = [re.findall(f"[{kind}]", "".join(map(chr, range(0x80, 0xFFFF)))) for kind in KINDS]
WORDS = [
    *[
        "schön",
        "voilà le travail",
        "à la mode",
        "l’humanité — “naïve”",
        "Привет, мир",
        "ελληνικά",
        "日本語の文章です。",
    ],
    *[
        "한국어",
        "العربية",
        "žluťoučký kůň",
        "Łódź",
        "👍🏽 😂",
        "…–—™®©",
        "ñandú às àquele",
        "हिन्दी",
        "x²≤½µ",
        "\xa0\xa0",
    ],
]
PIECES = [
    *["&amp;", "&EACUTE;", "&eacute;", "&#233;", "&#x27;", "&#59;", "&#x85;", "&#128;", "&#0;", "&#xD800;", "&#xx;"],
    *["&nbsp;", "&notit;", "&amp;amp;", "&;", "&a", "<b>", "\x1b[31m", "\x1b[", "\x1b[٣m", "\x1b[;m", "\x1b", "\r\n"],
    *[
        "\r",
        "\n",
        "\u2028",
        "\x85",
        "\t",
        " ",
        "\0",
        "\x07",
        "\x1a",
        "?",
        "\ufffd",
        "\ufeff",
        "\u206a",
        "\u201c",
        "\u2018",
    ],
    *[
        "ﬁ",
        "ŉ",
        "Ǆ",
        "ｱ",
        "ﾞ",
        "Ａ",
        "＆",
        "　",
        "\u0301",
        "e\u0301",
        "\u1100\u1161\u11a8",
        "\u212b",
        "a",
        "Z",
        "7",
        ";",
    ],
]
BYTES = [
    *[
        b"\xc0\x80",
        b"\xc0",
        b"\xed",
        b"\xed\xa0\xbd",
        b"\xed\xa0\xbd\xed\xb8\x8d",
        b"\xed\xa0\x80\xed\xb0",
        b"\n",
        b"a",
    ],
    *["é".encode(), "한".encode(), "😀".encode(), b"\xff\xfe", b"\xfe\xff", b"\xed\xbf\xbf", b"\x80", b"\r"],
]
FUNCTIONS = ["fix_text", "fix_text", "fix_and_explain", "fix_encoding_and_explain", "fix_encoding", "fix_text_segment"]
SWITCHES = original.TextFixerConfig._fields[1:13]


@pytest.mark.parametrize("name", ["", ".fixes", ".badness", ".chardata", ".bad_codecs.utf8_variants", ".cli"])
def test_same_public_names(name: str):
    ours, theirs = (importlib.import_module(library + name) for library in ("oxiport_ftfy", "ftfy"))
    ours, theirs = ({key for key in vars(module) if key[0] != "_"} for module in (ours, theirs))
    assert ours == theirs


def garbled(rng: random.Random) -> str:
    text = rng.choice(WORDS)
    for _ in range(rng.choice([1, 1, 1, 2, 3])):
        text = text.encode().decode(rng.choice(original.chardata.CHARMAP_ENCODINGS), "replace")
    if rng.random() < 0.4:
        text = text.replace("\xa0", " ")
    if rng.random() < 0.2:
        text = text.replace(rng.choice(text), rng.choice(["?", "\ufffd", "\x1a", ""]))
    return text


def piece(rng: random.Random) -> str:
    kind = rng.random()
    if kind < 0.5:
        return garbled(rng)
    if kind < 0.8:
        return rng.choice(PIECES + WORDS)
    return "".join(rng.choice(rng.choice([*CHARACTERS, "aZ z_.,7ÃÂÎвЂβ€ā√≈‚Äâ×²Œœ"])) for _ in range(rng.randint(1, 6)))


def options(rng: random.Random) -> dict[str, Any]:
    chosen: dict[str, Any] = {}
    while rng.random() < 0.4:
        chosen[rng.choice(SWITCHES)] = rng.random() < 0.5
        chosen |= rng.choice(
            [
                {},
                {"unescape_html": rng.choice([True, False, "auto"])},
                {"normalization": rng.choice(["NFC", "NFD", "NFKC", "NFKD", None])},
                {"max_decode_length": rng.choice([1, 3, 10**6])},
                {"explain": rng.random() < 0.3},
            ]
        )
    return chosen


def outcome(call: Callable[..., Any], *arguments: Any, **options: Any) -> Any:
    try:
        return repr(call(*arguments, **options))
    except Exception as error:
        return type(error).__name__, str(error)


def answers(module: ModuleType, name: str, text: str, chosen: dict[str, Any]) -> list[Any]:
    return [
        outcome(getattr(module, name), text, **chosen),
        outcome(module.badness.badness, text),
        outcome(module.badness.is_bad, text),
        outcome(module.fixes.unescape_html, text),
        outcome(module.fixes.decode_inconsistent_utf8, text),
    ]


@pytest.mark.parametrize("seed", range(40))
def test_text(seed: int):
    rng = random.Random(seed)
    for _ in range(200):
        text = "".join(piece(rng) + rng.choice(["", " "]) for _ in range(rng.choice([1, 1, 2, 3, 8])))
        name, chosen = rng.choice(FUNCTIONS), options(rng)
        assert answers(port, name, text, chosen) == answers(original, name, text, chosen), (name, text, chosen)


@pytest.mark.parametrize("seed", range(10))
def test_bytes(seed: int):
    rng = random.Random(seed)
    for _ in range(500):
        data = b"".join(rng.choices(BYTES, k=rng.randint(0, 6)))
        errors = rng.choice(["strict", "strict", "replace", "ignore"])
        ours, theirs = (
            (outcome(variants.StreamReader.decode, data, errors), outcome(module.guess_bytes, data))
            for variants, module in ((port_variants, port), (original_variants, original))
        )
        assert ours == theirs, (data, errors)


@pytest.mark.parametrize("part", range(8))
def test_every_character(part: int):
    for code in range(part, 0x30000, 8):
        text = chr(code)
        for call in ("fix_text", "fix_and_explain"):
            assert outcome(getattr(port, call), text) == outcome(getattr(original, call), text), hex(code)
        around = f"é{text}1Â{text}"
        assert port.badness.badness(around) == original.badness.badness(around), hex(code)
