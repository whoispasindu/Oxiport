"""Random patterns and files compared with the original."""

from __future__ import annotations

import pathlib
import random
import re

import pytest

import oxiport_pathspec as port

ATOMS = [*"ab.*?-+($^|{#! ~é😀\\[]\x1c\x85\n\r\0A", "ab", "*", "**", "[ab]", "[!a]", "[^b]", "[a-c]", "[]a]", "[!]]"]
ATOMS += ["[a", "\\*", "\\ ", "\\[", ".py", "*.py", "[+-9]", "[\\]", "[a\\]b]", "[[a]", "[a-]", "[--a]", "\udc80"]
NAMES = [*"ab.é-+$cA*] \\#!\0\r(1/", "", "ab", "abc", "..", "😀", "x.c", "a.py", ".py", "[a", "a b"]
SEPARATORS = [None, None, None, (), ("\\",), [":"], ("",), {"\\"}, (1,)]


def make_line(source: random.Random) -> str:
    def part() -> str:
        return "".join(source.choice(ATOMS) for _ in range(source.choice([1, 1, 2, 3])))

    parts = [source.choice([part(), part(), "**", "*", ""]) for _ in range(source.choice([1, 1, 2, 3, 5]))]
    return source.choice(["", "", "!", "/", "#"]) + "/".join(parts) + source.choice(["", "", "/", " ", "\\ "])


def make_file(source: random.Random) -> object:
    parts = [source.choice(NAMES) + source.choice(["", "", *NAMES]) for _ in range(source.randint(1, 6))]
    text = source.choice(["", "", "/", "./", ".\\"]) + source.choice("///\\").join(parts)
    text += source.choice(["", "", "", "/", "\n", "\udc80"])
    kind = source.choice([str] * 9 + [pathlib.PurePosixPath, pathlib.PureWindowsPath, len])
    return kind(text)


def shape(value: object) -> object:
    """A result or an exception without the name of the module."""
    if isinstance(value, Exception):
        return type(value).__name__, str(value).replace("oxiport_", ""), type(value.__cause__).__name__
    if hasattr(value, "index") and hasattr(value, "include"):
        return value.file, value.include, value.index
    return type(value), value


def collect(work: object) -> list[object]:
    """Everything that a generator gives, with the exception at its end."""
    results = []
    try:
        for each in work():
            results.append(shape(each))
    except Exception as error:
        results.append(shape(error))
    return results


def answers(library: object, kind: str, lines: list[str], files: list[object], *options: object) -> object:
    """Everything that a library says about the files."""
    separators, negate = options
    patterns = collect(lambda: make(library, kind, lines).patterns)
    if any(isinstance(each[0], str) for each in patterns):
        return patterns
    spec = make(library, kind, lines)

    def one_by_one():
        for file in files:
            for check in (spec.match_file, spec.check_file):
                yield collect(lambda file=file, check=check: [check(file, separators)])

    return [
        [(each.include, each.regex and each.regex.pattern) for each in spec.patterns],
        list(one_by_one()),
        collect(lambda: spec.match_files(files, separators, negate=negate)),
        collect(lambda: spec.check_files(iter(files), separators)),
    ]


def make(library: object, kind: str, lines: list[str]) -> object:
    if kind == "git":
        return library.GitIgnoreSpec.from_lines(lines, backend="simple")
    if kind == "basic":
        return library.PathSpec.from_lines("gitignore", lines, backend="simple")
    expressions = [library.RegexPattern(line).regex for line in ("a", "^b", "[^/]*c$") for _ in lines]
    expressions.append(re.compile("A", re.IGNORECASE))
    patterns = [library.RegexPattern(each, number % 2 == 0) for number, each in enumerate(expressions)]
    return library.PathSpec(patterns, backend="simple")


@pytest.mark.filterwarnings("ignore::FutureWarning")
@pytest.mark.parametrize("seed", range(6))
def test_random_patterns(original, seed):
    source = random.Random(seed)
    for _ in range(1500):
        kind = source.choice(["git", "git", "basic", "basic", "regex"])
        lines = [make_line(source) for _ in range(source.choice([1, 2, 4, 9]))]
        files = [make_file(source) for _ in range(source.choice([1, 8]))]
        options = source.choice(SEPARATORS), source.choice([None, None, True, 0])
        results = [answers(library, kind, lines, files, *options) for library in (original, port)]
        assert results[0] == results[1], (kind, lines, files, options)
