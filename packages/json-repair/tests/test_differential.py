"""Compares the port with the original on random damaged JSON."""

from __future__ import annotations

import io
import json
import random
from typing import Any

import pytest

import oxiport_json_repair as port

original = pytest.importorskip("json_repair")

PIECES = [
    *"\"'“”„{}[](),:`\\/#*-_.eE+0159 \n\r\ttfnuxab",
    *[
        '\\"',
        "\\'",
        "\\n",
        "\\u00e9",
        "\\ud83d\\ude00",
        "\\ud83d",
        "\\x41",
        "```json",
        "```",
        "...",
        "true",
        "null",
        "None",
    ],
    *[
        "//",
        "/*",
        "*/",
        "# c\n",
        '": "',
        '", "',
        '"a": ',
        '"a": 1, ',
        "[1, 2], ",
        '{"a": ',
        "}}",
        "]]",
        "NaN",
        "-Infinity",
    ],
    *[
        "1e999",
        "1.50",
        "12,345",
        "٣",
        "é",
        "日本",
        "😀",
        "\u00a0",
        "\u2028",
        "²",
        "\x00",
        "\x1c",
        "\x7f",
        '""',
        "''",
        "key",
    ],
]
WORDS = ["text", 'he said "hi", ok', "a: b", "x, y", "", "é😀", "line\nnew", "C:\\dir", "[a]", "{b}", "it's", "0"]
NUMBERS = [1, -5, 2.5, 1e30, 1e-7, 1e16, 123456789012345678901234567890, True, False, None]
KEYS = ["k", '"k"', '"two words"', "k_1", "-k", "é", "7", "'k'", ""]
VALUES = [
    "word",
    "two words",
    "two, words",
    "x: y",
    '"v"',
    '"v, w"',
    "1",
    "[1, 2]",
    '{"z": 1}',
    "[]",
    '""',
    "[^'\"]+",
    "",
]
SPACES = ["", " ", "\n", "\n  ", "\r\n", "\u00a0"]
DUMPS = [{}, {"ensure_ascii": False}, {"indent": 2}, {"indent": 0}, {"indent": "\t"}, {"sort_keys": True}]


def value(rng: random.Random, depth: int = 0) -> Any:
    kind = rng.random()
    if depth > 3 or kind < 0.5:
        return rng.choice([*WORDS, *NUMBERS])
    if kind < 0.75:
        return [value(rng, depth + 1) for _ in range(rng.randrange(4))]
    return {f"{rng.choice(['a', 'key', 'x y', 'é'])}{rng.randrange(4)}": value(rng, depth + 1) for _ in range(3)}


def damaged(rng: random.Random) -> str:
    if rng.random() < 0.2:
        return "".join(rng.choices(PIECES, k=rng.randrange(1, 40)))
    text = json.dumps(value(rng), ensure_ascii=rng.random() < 0.5, indent=rng.choice([None, None, 1]))
    letters = list(text.replace('"', rng.choice(['"', '"', '"', "'", "", '\\"'])))
    for _ in range(rng.choice([0, 1, 1, 2, 3, 6])):
        place = rng.randrange(len(letters) + 1)
        kind = rng.random()
        if kind < 0.5:
            letters.insert(place, rng.choice(PIECES))
        elif kind < 0.85:
            del letters[place : place + rng.choice([1, 1, 2, 5])]
        else:
            del letters[place:]
    return "".join(letters)


def loose_members(rng: random.Random) -> str:
    parts = []
    for _ in range(rng.randrange(1, 7)):
        key, spaces = rng.choice(KEYS), rng.choices(SPACES, k=3)
        has_value = rng.random() < 0.8
        parts.append(spaces[0] + key + (f":{spaces[1]}{rng.choice(VALUES)}" if has_value else "") + spaces[2])
    return "{" + rng.choice([",", ",\n", ", "]).join(parts) + rng.choice(["}", "\n}", "", "]"])


def outcome(function: Any, *arguments: Any, **options: Any) -> Any:
    try:
        return repr(function(*arguments, **options))
    except Exception as error:
        return type(error), str(error)


def options(rng: random.Random) -> dict[str, bool]:
    return {name: rng.random() < 0.2 for name in ("strict", "stream_stable", "skip_json_loads")}


@pytest.mark.parametrize("seed", range(8))
def test_random_text(seed: int):
    rng = random.Random(seed)
    for _ in range(1500):
        text, choices = rng.choice([damaged, damaged, loose_members])(rng), options(rng)
        for extra in ({"logging": True}, rng.choice(DUMPS)):
            expected = outcome(original.repair_json, text, **choices, **extra)
            assert outcome(port.repair_json, text, **choices, **extra) == expected, (text, choices, extra)


@pytest.mark.parametrize("seed", range(4))
def test_random_files(seed: int):
    rng = random.Random(seed)
    for _ in range(500):
        text, start = damaged(rng), rng.choice([0, 0, 2])
        chunk = rng.choice([0, 0, 7, 5000])
        results = []
        for library in (original, port):
            file = io.StringIO(text)
            file.seek(start)
            results.append((outcome(library.load, file, logging=True, chunk_length=chunk), file.tell()))
        assert results[0] == results[1], (text, start)


class Text(str):
    pass


@pytest.mark.parametrize("text", [None, 5, [], {}, b"{a: 1", bytearray(b"{a: 1"), Text("{a: 1"), "\ud800{a: 1", ""])
@pytest.mark.parametrize("name", ["strict", "stream_stable", "skip_json_loads", "logging", "return_objects"])
def test_odd_arguments(text: Any, name: str):
    for choice in (False, True, None, 2, "x"):
        expected = outcome(original.repair_json, text, **{name: choice})
        assert outcome(port.repair_json, text, **{name: choice}) == expected, choice
