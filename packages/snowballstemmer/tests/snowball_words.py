"""Words made from the tables of the stemmers, and the Python code of the stemmers as the reference."""

from __future__ import annotations

import ast
import inspect
import random
import sys
from functools import cache
from typing import Any

import oxiport_snowballstemmer
from oxiport_snowballstemmer._live import engine

EXTRA = ["'", "’", "7", " ", "-", "\U0001f600", "\U0001d518", "A", "Y", "İ", "\0", "\u0301", "\u200c", "ß", "é"]


@cache
def pool(language: str) -> tuple[list[str], list[str]]:
    """Return the strings and the characters that occur in a stemmer."""
    cls = type(oxiport_snowballstemmer.stemmer(language))
    source = inspect.getsource(sys.modules[cls.__module__])
    strings = [
        node.value
        for node in ast.walk(ast.parse(source))
        if isinstance(node, ast.Constant) and isinstance(node.value, str) and 0 < len(node.value) < 12
    ]
    return strings, sorted(set("".join(strings)))


def words(language: str, seed: int, count: int) -> list[str]:
    strings, chars = pool(language)
    rng = random.Random(f"{language}-{seed}")

    def part() -> str:
        kind = rng.random()
        if kind < 0.45:
            return rng.choice(strings)
        if kind < 0.9:
            return "".join(rng.choice(chars) for _ in range(rng.randint(1, 4)))
        return rng.choice(EXTRA)

    made = ["".join(part() for _ in range(rng.randint(0, 6))) for _ in range(count)]
    return [word.upper() if rng.random() < 0.05 else word for word in made]


def python_stem(stemmer: Any, word: Any) -> Any:
    """Stem with the Python code alone."""
    stemmer.set_current(word)
    stemmer._stem()
    return stemmer.get_current()


def outcome(function: Any, *arguments: Any) -> tuple[str, Any]:
    try:
        return "result", function(*arguments)
    except Exception as error:
        return type(error).__name__, str(error)


def uses_rust(stemmer: Any, word: str = "stemming") -> bool:
    return engine.stem_word(stemmer, word) is not NotImplemented
