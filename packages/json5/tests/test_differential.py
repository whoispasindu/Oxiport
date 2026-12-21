"""Compares the port with the original on random documents, broken input and Python objects."""

from __future__ import annotations

import math
import random
from collections import OrderedDict
from typing import Any

import pytest

import oxiport_json5 as port

original = pytest.importorskip("json5")

CHARS = ("a", "b", "Z", "_", "$", "0", " ", "\t", "\n", "\r", "'", '"', "\\", "é", "中", "\u2028", "\u0000")
WS = (" ", "\t", "\n", "\r\n", "\u00a0", "\ufeff", "// c\n", "/* x */")
LEAVES = (
    "null",
    "true",
    "false",
    "0",
    "-0",
    "+42",
    "-12345",
    "0x1aF",
    "-0X0b",
    "1.5",
    ".5",
    "5.",
    "+1E5",
    "-2.5e-3",
    "Infinity",
    "-Infinity",
    "NaN",
    "-NaN",
)
BROKEN_DOCS = [
    "",
    " ",
    "{",
    "}",
    "[",
    "]",
    "[,]",
    "{,}",
    "{a}",
    "{a:}",
    "{:1}",
    "{1: 1}",
    "{a: 1 b: 2}",
    "[1 2]",
    "'unterminated",
    '"line\nbreak"',
    r'"\x0"',
    r'"\xj"',
    r'"\u123"',
    r'"\u123g"',
    r'"\01"',
    r'"\1"',
    "01",
    "--1",
    "++1",
    "+-1",
    "0x",
    "0x+",
    "14d",
    "nul",
    "tru",
    "fals",
    "Inf",
    "Na",
    "/* unclosed",
    "/ 1",
    "1 / 2",
    "0 1",
    '"café" !',
    '"é"\n{a: 01}',
    r"{\u12: 1}",
    r"{\z: 1}",
    '"" ""',
    "{foo: 1, bar: 2",
    "[1, 2, ] trailing",
]


def normalize(value: Any) -> Any:
    if isinstance(value, float):
        kind = "nan" if math.isnan(value) else value
        return (float, kind, math.copysign(1.0, value))
    if isinstance(value, list):
        return (list, [normalize(item) for item in value])
    if isinstance(value, tuple):
        return (tuple, tuple(normalize(item) for item in value))
    if isinstance(value, dict):
        return (dict, [(k, normalize(v)) for k, v in value.items()])
    return (type(value), value)


def outcome(func: Any, *args: Any, **kwargs: Any) -> Any:
    try:
        return ("ok", normalize(func(*args, **kwargs)))
    except Exception as err:
        return ("err", type(err), str(err))


def rand_str(rng: random.Random) -> str:
    quote = rng.choice(('"', "'"))
    parts = [rng.choice(CHARS) for _ in range(rng.randint(0, 6))]
    escapes = (r"\n", r"\t", r"\\", r"\'", r"\"", r"\x41", r"\u00e9", r"\ud800", r"\ud83d\ude00", r"\0", "\\\n")
    if rng.random() < 0.4:
        parts.append(rng.choice(escapes))
    body = "".join(parts).replace(quote, "\\" + quote).replace("\r", r"\r").replace("\n", r"\n")
    return quote + body + quote


def rand_doc(rng: random.Random, depth: int = 0) -> str:
    ws = rng.choice(WS) if rng.random() < 0.3 else ""
    if depth >= 3 or rng.random() < 0.55:
        leaf = rand_str(rng) if rng.random() < 0.25 else rng.choice(LEAVES)
        return ws + leaf + ws
    if rng.random() < 0.5:
        items = [rand_doc(rng, depth + 1) for _ in range(rng.randint(0, 4))]
        trail = "," if items and rng.random() < 0.4 else ""
        return f"{ws}[{','.join(items)}{trail}]{ws}"
    pairs = []
    for _ in range(rng.randint(0, 4)):
        raw_key = rng.choice(("foo", "_bar", "$x", "new", "true", "café", "a b", "", "1", "a\\u0062", "a\u200cb"))
        key = raw_key if rng.random() < 0.5 and raw_key and raw_key not in ("1", "a b") else f'"{raw_key}"'
        pairs.append(f"{key}:{rand_doc(rng, depth + 1)}")
    trail = "," if pairs and rng.random() < 0.4 else ""
    return f"{ws}{{{','.join(pairs)}{trail}}}{ws}"


def test_random_documents() -> None:
    rng = random.Random(2026)
    for _ in range(150):
        doc = rand_doc(rng)
        strict = rng.choice((True, False))
        allow_dup = rng.choice((True, False))
        consume = rng.choice((True, False))
        kwargs = {"strict": strict, "allow_duplicate_keys": allow_dup, "consume_trailing": consume}
        assert outcome(port.parse, doc, **kwargs) == outcome(original.parse, doc, **kwargs)
        assert outcome(port.loads, doc, strict=strict, allow_duplicate_keys=allow_dup) == outcome(
            original.loads, doc, strict=strict, allow_duplicate_keys=allow_dup
        )


def test_broken_documents() -> None:
    for doc in BROKEN_DOCS:
        for strict in (True, False):
            assert outcome(port.parse, doc, strict=strict) == outcome(original.parse, doc, strict=strict)
            assert outcome(port.loads, doc, strict=strict) == outcome(original.loads, doc, strict=strict)


def test_python_objects() -> None:
    objects: list[Any] = [
        None,
        True,
        False,
        0,
        -42,
        10**60,
        0.0,
        -0.0,
        1.25,
        float("inf"),
        float("-inf"),
        float("nan"),
        float("-nan"),
        "plain",
        "quote \" ' \\ \n\t\x00\u2028\u2029 café 😀 \ud800",
        [1, (2, 3), {"a": "b", "new": None, "café": True}],
        {1: "a", "1": "b", False: "c", None: "d", 2.0: "e"},
        OrderedDict([("z", 1), ("a", 2), ((1, 2), 3)]),
    ]
    options = [
        {},
        {"indent": 2, "trailing_commas": True, "quote_keys": False},
        {"indent": 0, "trailing_commas": False, "quote_keys": True, "sort_keys": True},
        {"indent": "\t", "ensure_ascii": False},
        {"skipkeys": True, "allow_nan": False},
        {"allow_duplicate_keys": False, "separators": (",  ", ":  ")},
    ]
    for obj in objects:
        for opts in options:
            assert outcome(port.dumps, obj, **opts) == outcome(original.dumps, obj, **opts)
        for style in ("ALWAYS_DOUBLE", "ALWAYS_SINGLE", "PREFER_DOUBLE", "PREFER_SINGLE"):
            assert outcome(port.dumps, obj, quote_style=getattr(port.QuoteStyle, style)) == outcome(
                original.dumps, obj, quote_style=getattr(original.QuoteStyle, style)
            )
