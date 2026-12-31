"""Compare node graphs, tokens, printing and errors with graphql-core."""

import random
from enum import Enum
from pathlib import Path

import pytest

import oxiport_graphql as port
from oxiport_graphql import _fast

FIXTURES = Path(__file__).parent / "upstream" / "fixtures"


def shape(value):
    if isinstance(value, Enum):
        return type(value).__name__, value.name
    if isinstance(value, (tuple, list)):
        return type(value).__name__, tuple(map(shape, value))
    if type(value).__name__ == "Location":
        return value.start, value.end, value.start_token.kind.name, value.end_token.kind.name
    if hasattr(value, "kind"):
        return type(value).__name__, tuple((key, shape(item)) for key, item in vars(value).items())
    return type(value).__name__, value


def chain(node):
    if node.loc is None:
        return None
    token = node.loc.start_token
    while token.prev is not None:
        token = token.prev
    result = []
    while token is not None:
        result.append((token.kind.name, token.value, token.start, token.end, token.line, token.column))
        if token.next is not None:
            assert token.next.prev is token
        token = token.next
    return result


def outcome(lib, method, source, **options):
    try:
        result = getattr(lib, method)(source, **options)
    except Exception as error:
        return type(error).__name__, str(error), repr(error.__context__), repr(error.__cause__)
    if isinstance(result, str):
        return result
    printed = tuple(lib.print_ast(result, depth) for depth in (None, -1, 0, 1, 3))
    return shape(result), chain(result), printed


def compare(original, method, source, **options):
    assert outcome(port, method, source, **options) == outcome(original, method, source, **options)


@pytest.mark.parametrize("name", ["kitchen_sink", "schema_kitchen_sink"])
def test_documents(original, name):
    source = (FIXTURES / f"{name}.graphql").read_text(encoding="utf-8")
    for bare in (True, False):
        compare(original, "parse", source, no_location=bare, experimental_fragment_arguments=True)
        doc = _fast.library.parse("document", source, bare, None, True, True, None, None, None)
        assert doc is not None
        assert _fast.library.print_ast(doc, None) == original.print_ast(
            original.parse(source, experimental_fragment_arguments=True)
        )
    compare(original, "strip_ignored_characters", source)


def value(rng, depth=0):
    if depth < 3 and rng.randrange(3) == 0:
        left, right = rng.choice([("[", "]"), ("{", "}")])
        prefix = "a: " if left == "{" else ""
        items = [prefix + value(rng, depth + 1) for _ in range(rng.randrange(5))]
        return left + ", ".join(items) + right
    return rng.choice(
        [
            "$var",
            "true",
            "null",
            "RED",
            str(rng.randint(-500, 500)),
            "0.12E-8",
            r'"\u{1F4A1}\uD83D\uDE00"',
            '"é' + "😀" * rng.randrange(84) + '"',
            '"""\r  abc\r\n   def\n"""',
            r'"""a\"""b"""',
        ]
    )


@pytest.mark.parametrize("seed", [5, 173, 803])
def test_random_input(original, seed):
    rng = random.Random(seed)
    for _ in range(60):
        item = value(rng)
        compare(original, "parse_value", item)
        compare(original, "parse_const_value", item)
        gap = rng.choice([" ", "# hi😀\r", "\r\n,", "\ufeff", "\t"])
        source = gap.join(["query", "A($var:Int)", "{", f"f(arg:{item})", "...on X{a}", "}"])
        if rng.randrange(2):
            at = rng.randrange(len(source) + 1)
            source = source[:at] + rng.choice(["#", ".", "\ud800", "}", "0", "'"]) + source[at:]
        compare(original, "parse", source)
        compare(original, "parse", source, max_tokens=rng.randrange(50), max_comments=rng.randrange(4))
        compare(original, "strip_ignored_characters", source)
        depth = rng.randrange(10)
        compare(original, "parse_type", "[" * depth + "ID!" + rng.choice(["]", "]!"]) * depth)


def test_random_string_printing(original):
    rng = random.Random(302)
    for _ in range(150):
        text = "".join(rng.choices('a \t\r\n\0\x1c\x7f\x9f\\"é😀', k=rng.randrange(110)))
        for block in (False, True):
            left = port.StringValueNode(value=text, block=block)
            right = original.StringValueNode(value=text, block=block)
            assert _fast.library.print_ast(left, 0) == original.print_ast(right, 0)
