"""Compares the port with the original on random documents, changes to them, and plain dictionaries."""

from __future__ import annotations

import copy
import datetime
import enum
import pickle
import random
from pathlib import Path
from types import ModuleType
from typing import Any, Callable

import pytest

import oxiport_tomlkit as port
from oxiport_tomlkit import _fast

FILES = Path(__file__).parent / "upstream" / "tests"
DOCUMENTS = [path.read_bytes() for path in sorted(FILES.rglob("*.toml"))]
EXAMPLES = [data.decode("utf-8", "surrogateescape") for data in DOCUMENTS if len(data) < 5000]
KEYS = ["a", "b", "c", "d", "e-f", "1", '"a"', "'b'", '"x y"', '""', "'a.b'", '"\\u00e9"', '"\\n"', "true"]
VALUES = [
    "1",
    "0",
    "-0",
    "+5",
    "1_000",
    "0xDEAD_beef",
    "0o755",
    "0b1_0",
    "123456789012345678901234567890",
    "-9223372036854775808",
    "1.0",
    "+0.25",
    "1e5",
    "5E-3",
    "-0.0",
    "1e999",
    "inf",
    "-inf",
    "+nan",
    "6.02e2_3",
    "true",
    "false",
    "1979-05-27",
    "1979-05-27T07:32:00Z",
    "1979-05-27t07:32:00.999999999-07:30",
    "07:32:00",
    "07:32",
    '""',
    "''",
    '"a"',
    "'b'",
    '"a\\tb"',
    '"\\U0001F600"',
    '"\\x41\\e"',
    '"é😀"',
    "'C:\\x'",
    "'''b'''",
    "''''q''''",
    "[]",
    "{}",
]
VALUES += ["1979-05-27 07:32:00", "1979-05-27 ", '"""\nx\n"""', "'''\r\ny\r\n'''", '"""a \\\n   b"""', '"""q""""']
BAD = [
    "01",
    "1__0",
    "1.",
    ".5",
    "+0x1",
    "1979-13-01",
    "7:32",
    '"a',
    '"\\q"',
    '"\\ud800"',
    "tru",
    "[1",
    "[,]",
    "{,}",
    "",
]
SPACES = ["", "", "", " ", "\n", "\n  ", " \t", "\r\n", " # c\n", "\n # é\n"]
PIECES = [
    "\n",
    "\r",
    "\r\n",
    " ",
    '"',
    "'",
    "=",
    ".",
    ",",
    "[",
    "]",
    "{",
    "}",
    "#",
    "\\",
    "0",
    "_",
    "é",
    "\0",
    "\ud800",
]
MOMENTS = [
    datetime.date(2020, 1, 2),
    datetime.time(1, 2, 3, 400),
    datetime.datetime(2020, 1, 2, 3, 4, 5),
    datetime.datetime(2020, 1, 2, 3, 4, 5, 6, datetime.timezone.utc),
    datetime.datetime(2020, 1, 2, tzinfo=datetime.timezone(datetime.timedelta(hours=-1, minutes=30))),
]
PLAIN = [1, 0, -5, 10**30, 1.5, -0.0, float("inf"), float("nan"), 1e22, True, False, "", "s", "a\nb", "\0\x7f\x1b"]
PLAIN += ['q"\\', "é😀", "\r\n", "\ud800", None, *MOMENTS]


class Maker:
    """Makes random documents and changes."""

    def __init__(self, seed: int) -> None:
        self.random = random.Random(seed)

    def is_so(self, chance: float) -> bool:
        return self.random.random() < chance

    def one(self, choices: Any) -> Any:
        return self.random.choice(choices)

    def key(self) -> str:
        parts = [self.one(KEYS[:3] if self.is_so(0.7) else KEYS)]
        while len(parts) < 5 and self.is_so(0.3):
            parts.append(self.one(KEYS[:3]))
        return self.one([".", ".", " . "]).join(parts)

    def value(self, depth: int = 0) -> str:
        kind = self.random.random()
        if kind < 0.01:
            return self.one(BAD)
        if depth > 3 or kind > 0.3:
            return self.one(VALUES)
        is_array = kind < 0.15
        parts = [self.one(SPACES)]
        count = self.random.randrange(4)
        for place in range(count):
            if not is_array:
                parts.append(f"{self.key()} = ")
            parts += [self.value(depth + 1), self.one(SPACES)]
            if place < count - 1 or self.is_so(0.2):
                parts += [",", self.one(SPACES)]
        text = "".join(parts)
        return f"[{text}]" if is_array else f"{{{text}}}"

    def line(self) -> str:
        if self.is_so(0.2):
            return self.one(["\n", "  \n", "# c\n", "  # d\n", "\r\n"])
        return self.one(["", "", " "]) + f"{self.key()} = {self.value()}" + self.end()

    def end(self) -> str:
        return self.one(["", "", " ", "\t# é"]) + self.one(["\n"] * 9 + ["\r\n"])

    def document(self) -> str:
        lines, names = [self.line() for _ in range(self.random.randrange(3))], [""]
        for _ in range(self.random.randrange(8)):
            name = (self.one(names) + "." + self.key()).lstrip(".") if self.is_so(0.7) else self.one(names) or "a"
            names.append(name)
            lines.append(("[[%s]]" if self.is_so(0.35) else "[%s]") % name + self.end())
            lines += [self.line() for _ in range(self.random.randrange(3))]
        return "".join(lines)

    def headers(self) -> str:
        """Many tables with few names, so that parts of one table stand in several places."""
        names, lines = ["a"], []
        for number in range(self.random.choice([3, 5, 8, 12])):
            name = self.one(names) + (f".{self.one('abc')}" if self.is_so(0.6) else "")
            if self.is_so(0.2) or name.count(".") > 5:
                name = self.one("abc")
            names.append(name)
            lines.append(("[[%s]]\n" if self.is_so(0.4) else "[%s]\n") % name)
            if self.is_so(0.6):
                lines.append(self.one(["\n", "# c\n", f"x{number} = true\n", f"x.y{number} = {{a.b = 1, a.c = 2}}\n"]))
        return "".join(lines)

    def example(self) -> str:
        text = self.one(EXAMPLES)
        for _ in range(self.random.randrange(4)):
            at = self.random.randint(0, len(text))
            lines = text.splitlines(True)
            if lines and self.is_so(0.5):
                lines.insert(self.random.randint(0, len(lines)), self.one(lines))
                text = "".join(lines)
            elif self.is_so(0.5):
                text = text[:at] + self.one(PIECES) + text[at:]
            else:
                text = text[:at] + text[at + self.random.randint(1, 4) :]
        return text

    def plain(self, depth: int = 0) -> Any:
        kind = self.random.random()
        if depth < 4 and kind < 0.25:
            return {
                self.one(["a", "b", "x y", "", "é"]): self.plain(depth + 1) for _ in range(self.random.randrange(4))
            }
        if depth < 4 and kind < 0.4:
            return [self.plain(depth + 1) for _ in range(self.random.randrange(4))]
        if depth < 4 and kind < 0.5:
            return [{self.one("abc"): self.plain(depth + 2)} for _ in range(self.random.randint(1, 2))]
        return self.one(PLAIN)

    def change(self, document: Any) -> tuple[Any, Callable[[Any, Any], Any]]:
        """Something to do with a part of a document."""
        path = self.one(places(document))
        name = self.one(sorted(CHANGES))
        value, number, new = self.plain(1), self.random.randint(-2, 3), self.one(["a", "b", "n", "x y"])
        return (name, path, value, number, new), lambda library, document: CHANGES[name](
            library, document, path, value, number, new
        )


def places(part: Any, path: tuple[Any, ...] = ()) -> list[tuple[Any, ...]]:
    found = [path]
    if len(path) > 20:
        return found
    try:
        names = list(part) if isinstance(part, dict) else range(len(part)) if isinstance(part, list) else []
        for name in names:
            found += places(part[name], (*path, name))
    except Exception:
        return found
    return found


def go(document: Any, path: tuple[Any, ...]) -> Any:
    for name in path:
        document = document[name]
    return document


def add_table(library, document, path, value, number, new):
    table = library.table(number > 0)
    table.add("q", 1)
    table.add(library.comment("c"))
    go(document, path).append(new, table)


def add_tables(library, document, path, value, number, new):
    tables = library.aot()
    tables.append(library.item({"q": 1}))
    go(document, path)[new] = tables


def change_white_space(library, document, path, value, number, new):
    trivia = go(document, path).trivia
    trivia.indent, trivia.trail = " " * abs(number), "\n" * abs(number)


CHANGES = {
    "add": lambda library, document, path, value, number, new: go(document, path).add(new, value),
    "append": lambda library, document, path, value, number, new: go(document, path).append(value),
    "clear": lambda library, document, path, value, number, new: go(document, path).clear(),
    "comment": lambda library, document, path, value, number, new: go(document, path).comment("hi"),
    "dotted": lambda library, document, path, value, number, new: go(document, path).append(library.key([new, "k"]), 7),
    "insert": lambda library, document, path, value, number, new: go(document, path).insert(number, value),
    "lines": lambda library, document, path, value, number, new: go(document, path).multiline(True),
    "pop": lambda library, document, path, value, number, new: go(document, path[:-1]).pop(path[-1]),
    "set": lambda library, document, path, value, number, new: go(document, path[:-1]).__setitem__(path[-1], value),
    "sort": lambda library, document, path, value, number, new: go(document, path).sort(),
    "table": add_table,
    "tables": add_tables,
    "update": lambda library, document, path, value, number, new: go(document, path).update({new: value, "a": 5}),
    "white space": change_white_space,
}


def tree(thing: Any) -> list[Any]:
    """The class and the attributes of an object and of all in it, and which objects are there more than once."""
    found, seen, waiting = [], {}, [thing]
    while waiting:
        part = waiting.pop()
        kind = type(part)
        if part is None or kind in (bool, int, float, str) or isinstance(part, (enum.Enum, datetime.tzinfo)):
            found.append((kind.__name__, repr(part)))
            continue
        if kind is tuple:
            found.append(len(part))
            waiting += reversed(part)
            continue
        if id(part) in seen:
            found.append(seen[id(part)][0])
            continue
        seen[id(part)] = len(seen), part
        found.append((kind.__module__.replace("oxiport_", ""), kind.__qualname__))
        inner = []
        if isinstance(part, dict):
            inner += [each for pair in dict.items(part) for each in pair]
        elif isinstance(part, list):
            inner += list.__iter__(part)
        elif isinstance(part, set):
            inner += sorted(part, key=lambda key: key.key)
        else:
            basic = next(cls for cls in kind.__mro__ if cls.__module__ in ("builtins", "datetime"))
            found.append(None if basic is object else basic.__repr__(part))
        found.append(len(inner))
        inner.append(tuple(vars(part).items()) if hasattr(part, "__dict__") else None)
        waiting += reversed(inner)
    return found


def outcome(work: Callable[[], Any]) -> Any:
    try:
        return "ok", work()
    except Exception as error:
        place = getattr(error, "line", None), getattr(error, "col", None)
        return type(error).__name__, str(error).replace("oxiport_", ""), place, type(error.__cause__).__name__


VIEWS: dict[str, Callable[[ModuleType, Any], Any]] = {
    "tree": lambda library, document: tree(document),
    "text": lambda library, document: document.as_string(),
    "plain": lambda library, document: tree(document.unwrap()),
    "repr": lambda library, document: repr(document),
    "sorted": lambda library, document: library.dumps(document, sort_keys=True),
    "copy": lambda library, document: tree(copy.deepcopy(document)),
    "pickle": lambda library, document: tree(pickle.loads(pickle.dumps(document))),
}


def compare(original: ModuleType, one: Any, other: Any, info: Any, names: Any = tuple(VIEWS)) -> None:
    for name in names:
        view = VIEWS[name]
        expected = outcome(lambda view=view: view(original, one))
        assert outcome(lambda view=view: view(port, other)) == expected, (name, info)
    for view, work in (("text", _fast._library.write), ("plain", _fast._library.unwrap)):
        result = outcome(lambda work=work: work(other))
        if result != ("ok", None):
            made = ("ok", tree(result[1])) if view == "plain" and result[0] == "ok" else result
            assert made == outcome(lambda view=view: VIEWS[view](original, one)), (view, info)


@pytest.mark.parametrize("kind", ["document", "example", "headers"])
def test_random_documents(original: ModuleType, kind: str):
    count = 0
    for seed in range(1200):
        maker = Maker(seed)
        text = getattr(maker, kind)()
        one, other = outcome(lambda text=text: original.parse(text)), outcome(lambda text=text: port.parse(text))
        if one[0] != "ok" or other[0] != "ok":
            assert other == one, text
            continue
        count += _fast.parse(text) is not None
        compare(original, one[1], other[1], text)
        done = []
        for _ in range(maker.random.randrange(4)):
            name, change = maker.change(one[1])
            done.append(name)
            results = [
                outcome(lambda library=library, document=document, change=change: change(library, document) and None)
                for library, document in ((original, one[1]), (port, other[1]))
            ]
            assert results[0] == results[1], (text, done)
            compare(original, one[1], other[1], (text, done), ("tree", "text", "plain"))
    assert count > 100


def test_random_dictionaries(original: ModuleType):
    count = 0
    for seed in range(5000):
        maker = Maker(seed)
        data = {maker.one("abcdef"): maker.plain() for _ in range(maker.random.randrange(6))}
        for is_sorted in (False, True):
            expected = outcome(lambda data=data, is_sorted=is_sorted: original.dumps(data, sort_keys=is_sorted))
            assert outcome(lambda data=data, is_sorted=is_sorted: port.dumps(data, sort_keys=is_sorted)) == expected, (
                data
            )
            count += expected[0] == "ok" and _fast.dumps(data, is_sorted) is not None
    assert count > 2000
