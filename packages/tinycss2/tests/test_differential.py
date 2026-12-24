"""Compares the port with the original on random CSS."""

from __future__ import annotations

import importlib
import random
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_tinycss2 as port
from oxiport_tinycss2 import _fast

SPLIT = r"""
a b red url( URL( u\72l( ' " \ -- - -x -\ @ @media # #a #1 #\ { } ( ) [ ] {} : ; ! !important !IMPORTANT , . + * | || |=
~= = ~ $ ^ / < <!-- --> <! 0 1 -3 +4 1.5 .5 1. 1e3 1E-3 1e 1e+ -.5 1% 2px 2E 2e- 2e-x 2\65 3-- 007 -0 1e400 & ? % ` >
99999999999999999999 U+ u+1 U+1-2 U+?? u+1? U+123456- U+1234567 u+?-1 \41 \000041 \0 \110000 \d800 \10ffff \\ \é \) f(
calc( important color a:b x:y!important; é 日本 😀 İ K /* */ /**/
"""
SPACED = ["\n", "\r\n", "\r", "\f", "\0", "\t", " ", "  ", "\\\n", "url( ", "\\41 ", "\\ ", "\x7f", "\x01", "\ud800"]
PIECES = [*SPLIT.split(), *SPACED, "! important", "!/**/ important", "a : b;", "/* c */"]
SHEETS = [
    ".a > .b:hover, #id { color: rgb(1,2,3); margin: 0 auto 1.5em !important; background: url(x.png) no-repeat }\n",
    "@media (max-width: 40rem) { .c { width: calc(100% - 2px) } }\n",
    '@import url("a.css");\n',
    "a{b:c;&:hover{d:e}f:g{h:i}j}",
    "@font-face{unicode-range:U+0025-00FF,u+4??;src:url( 'a' )}",
    "--x:{a:b};--y:;p{color:red;;color:RED!important}",
]
ONE = ("parse_one_component_value", "parse_one_declaration", "parse_one_rule")
MANY = ("parse_blocks_contents", "parse_declaration_list", "parse_rule_list", "parse_stylesheet")
VALUES = ("ident", "\\", ";", "whitespace", "declaration", "{", "", "}", "!", "<!--", None, 5)


def shape(value: Any) -> Any:
    """A result with all attributes of all nodes in it."""
    if isinstance(value, (list, tuple)):
        return type(value).__name__, [shape(each) for each in value]
    if type(value).__module__.endswith("tinycss2.ast"):
        slots = [name for cls in type(value).__mro__ for name in getattr(cls, "__slots__", ())]
        return type(value).__name__, [(name, shape(getattr(value, name))) for name in slots], repr(value)
    return type(value).__name__, repr(value).replace("oxiport_", "")


def outcome(work: Callable[..., Any], arguments: tuple[Any, ...], options: dict[str, Any]) -> tuple[Any, ...]:
    try:
        return "ok", work(*arguments, **options)
    except Exception as error:
        return "error", type(error).__name__, str(error)


def compare(info: Any, one: tuple[Any, ...], other: tuple[Any, ...], **options: Any) -> tuple[Any, Any] | None:
    """Calls two functions. Gives both results, if there are any."""
    first, second = (outcome(call[0], call[1:], options) for call in (one, other))
    if first[0] == "error" or second[0] == "error":
        assert first == second, info
        return None
    assert shape(first[1]) == shape(second[1]), info
    return first[1], second[1]


def random_text(source: random.Random) -> str:
    if source.random() < 0.7:
        return "".join(source.choice(PIECES) for _ in range(source.choice([0, 1, 2, 3, 5, 8, 15, 40])))
    text = "".join(source.choice(SHEETS) for _ in range(source.randrange(1, 5)))
    for _ in range(source.randrange(4)):
        at = source.randrange(len(text) + 1)
        text = text[:at] + source.choice(["", source.choice(PIECES)]) + text[at + source.randrange(3) :]
    return text


def lists(one: Any, other: Any) -> list[tuple[list[Any], list[Any]]]:
    """All lists of nodes in two results."""
    found = [(one, other)]
    for first, second in zip(one, other, strict=True):
        for name in ("content", "arguments", "value", "prelude"):
            if isinstance(getattr(first, name, None), list):
                found += lists(getattr(first, name), getattr(second, name))
    return found


def change(source: random.Random, original: ModuleType, one: list[Any], other: list[Any]) -> tuple[Any, Any]:
    """The same small change to two lists."""
    kind = source.random()
    if not one or kind > 0.4:
        return one, other
    one, other = list(one), list(other)
    at = source.randrange(len(one))
    if kind < 0.1:
        del one[at], other[at]
    elif kind < 0.2:
        one.insert(at, one.pop())
        other.insert(at, other.pop())
    elif kind < 0.3:
        value = source.choice(VALUES)
        one.insert(at, original.ast.LiteralToken(1, 2, value))
        other.insert(at, port.ast.LiteralToken(1, 2, value))
    else:
        one, other = tuple(one), tuple(other)
    return one, other


def test_random_css(original: ModuleType):
    done = 0
    for seed in range(12_000):
        source = random.Random(seed)
        text = random_text(source)
        name = source.choice((*ONE, *MANY, "parse_component_value_list"))
        options = {"skip_comments": source.random() < 0.5} if source.random() < 0.5 else {}
        if name in MANY and source.random() < 0.5:
            options["skip_whitespace"] = source.random() < 0.5
        made = compare(
            (seed, name, options),
            (getattr(original, name), text),
            (getattr(port, name), text),
            **options,
        )
        if made is None:
            continue
        done += _fast.library.values(text, False) is not None
        found = lists(*(each if isinstance(each, list) else [each] for each in made))
        for one, other in source.sample(found, min(3, len(found))):
            one, other = change(source, original, one, other)
            again = source.choice(ONE + MANY)
            compare((seed, again), (getattr(original, again), one), (getattr(port, again), other))
            compare(seed, (original.serialize, one), (port.serialize, other))
            if one:
                compare(seed, (one[0].serialize,), (other[0].serialize,))
    assert done > 9000


@pytest.mark.parametrize("name", ["color3", "color4", "color5"])
def test_random_colors(original: ModuleType, name: str):
    one, other = (importlib.import_module(f"{library.__name__}.{name}") for library in (original, port))
    words = ["red", "RED", "#fff", "#12345", "rgb(", "hsl(", "lab(", "color(", "srgb", "1", "50%", ",", "/", ")", " "]
    for seed in range(3000):
        source = random.Random(seed)
        text = "".join(source.choice(words) for _ in range(source.randrange(12)))
        compare((seed, text), (one.parse_color, text), (other.parse_color, text))


def test_random_names(original: ModuleType):
    for seed in range(3000):
        source = random.Random(seed)
        text = "".join(source.choice(PIECES) for _ in range(source.randrange(4)))
        compare(text, (original.serialize_identifier, text), (port.serialize_identifier, text))
