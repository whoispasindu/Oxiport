"""What the Rust code must leave the way it is in the original: odd input, changed classes and hostile objects."""

from __future__ import annotations

import collections
import copy
import datetime
import decimal
import signal
import subprocess
import sys
import threading
import warnings
from typing import Any

import pytest

import oxiport_jmespath as port
from oxiport_jmespath import _core, _fast, exceptions, functions, lexer, parser, visitor

ITEMS = [{"n": number, "s": f"x{number}", "l": [number]} for number in range(100)]
DATA = {"items": ITEMS, "numbers": list(range(300)), "texts": [item["s"] for item in ITEMS] * 3}
LONG = "items[?n > `50`].{number: n, name: s, first: l[0]}"


@pytest.fixture
def calls(monkeypatch):
    """Counts the jobs that the Rust code finished."""
    finished: list[str] = []
    for name in ("project", "flatten", "call", "parse"):
        inner = getattr(_core, name)

        def counted(*arguments, inner=inner, name=name):
            found = inner(*arguments)
            if found is not _fast.NOT_MINE and found is not None:
                finished.append(name)
            return found

        monkeypatch.setattr(_core, name, counted)
    return finished


@pytest.mark.parametrize(
    ("expression", "job"),
    [
        ("items[*].n", "project"),
        ("items[?n > `5`].s", "project"),
        ("*", None),
        ("items[].l", "flatten"),
        ("numbers[]", "flatten"),
        ("sum(numbers)", "call"),
        ("sort_by(items, &n)", "call"),
        ("max_by(items, &s).n", "call"),
        ("map(&l, items)", "call"),
        ("sort(texts)", "call"),
    ],
)
def test_rust_does_the_long_loops(calls, expression: str, job: str | None):
    port.search(expression, DATA)
    assert job is None or job in calls


def test_long_expressions_are_parsed_in_rust(calls):
    parser.Parser.purge()
    port.compile(LONG)
    assert calls == ["parse"]


@pytest.mark.parametrize(
    "expression",
    [
        LONG,
        "reservations[].instances[?state == 'running'].{id: id, t: tags[?key == 'Name'] | [0].value}",
        'a.b.c[0].d[1:2].e[::-1].f.*.g[] | [0] || `{"a": [1.5, 1000000000000000000000000000]}`',
        "sort_by(people, &age)[-1].name && !contains(@, 'x') == `[NaN]`",
        '[*].[a, "b c", {d: @, e: &f}, (g)(h)] != foo(a b)',
    ],
)
def test_parsed_dictionaries(original, expression: str):
    expected = original.parser.Parser()._do_parse(expression).parsed
    found = _core.parse(expression, lexer.loads)
    assert repr(found) == repr(expected)


@pytest.mark.parametrize(
    "expression",
    [
        "a[?b == `1`]" + " " * 40 + ")",
        "a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.`foo`",
        "a" * 40 + " = b",
        "a" * 40 + " `not json`",
        '"quoted"(' + "a" * 40,
        "(" * 2000 + "a" + ")" * 2000,
        "a" * 40 + "\ud800",
    ],
)
def test_errors_and_warnings(original, expression: str):
    results = []
    for library in (original, port):
        library.parser.Parser.purge()
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            try:
                outcome: object = library.compile(expression).parsed
            except RecursionError:
                outcome = "RecursionError"
            except exceptions.JMESPathError.__base__ as error:
                outcome = type(error).__name__, str(error)
        results.append((repr(outcome), [str(warning.message) for warning in caught]))
    assert results[0] == results[1]


class Odd:
    """Counts how often it is compared."""

    seen = 0

    def __eq__(self, other: object) -> bool:
        Odd.seen += 1
        return False

    __hash__ = None  # type: ignore[assignment]


def test_objects_are_compared_as_often_as_in_the_original(original):
    data = {"a": [{"b": 1}] * 30 + [{"b": Odd()}] + [{"b": 1}] * 30}
    counts = []
    for library in (original, port):
        Odd.seen = 0
        library.search("a[?b == `1`]", data)
        counts.append(Odd.seen)
    assert counts == [1, 1]


class Shouting(dict):
    def get(self, key, default=None):
        return "shout"


@pytest.mark.parametrize(
    "value",
    [
        {"a": [Shouting()] * 30},
        {"a": [collections.OrderedDict(b=1)] * 30},
        {"a": [{"b": decimal.Decimal(2)}] * 30},
        {"a": [{"b": datetime.datetime(2020, 1, 1)}] * 30},
        {"a": [{"b": (1, 2)}] * 30},
        {"a": collections.UserList([1] * 30)},
    ],
)
@pytest.mark.parametrize("expression", ["a[*].b", "a[?b > `1`]", "a[?b == b].b", "a[*].b.c", "a[].b"])
def test_other_types(original, value: dict, expression: str):
    results = []
    for library in (original, port):
        try:
            results.append(repr(library.search(expression, value)))
        except TypeError as error:
            results.append(str(error))
    assert results[0] == results[1]


class Lying(list):
    def __len__(self):
        return 10**15


@pytest.mark.parametrize("expression", ["a[*]", "a[]", "sum(a)", "sort_by(a, &@)", "[a[*], a[]]"])
def test_false_lengths(original, expression: str):
    data = {"a": Lying([1] * 270)}
    results = []
    for library in (original, port):
        try:
            results.append(library.search(expression, data))
        except (MemoryError, OverflowError, exceptions.JMESPathError.__base__) as error:
            results.append(type(error).__name__)
    assert results[0] == results[1]


def test_changed_functions_and_methods(monkeypatch):

    def search():
        return port.search("sum(numbers)", DATA)

    monkeypatch.setitem(functions.Functions.FUNCTION_TABLE["sum"], "function", lambda self, value: "changed")
    assert search() == "changed"
    monkeypatch.undo()
    monkeypatch.setattr(visitor.TreeInterpreter, "visit_field", lambda self, node, value: "field")
    assert port.search("[*].n", ITEMS) == ["field"] * 100
    monkeypatch.undo()
    monkeypatch.setitem(visitor.TreeInterpreter.COMPARATOR_FUNC, "gt", lambda x, y: True)
    assert len(port.search("items[?n > `50`]", DATA)) == 100
    monkeypatch.undo()
    monkeypatch.setattr(visitor, "isinstance", lambda value, kind: False, raising=False)
    assert port.search("[*].n", ITEMS) is None
    monkeypatch.undo()
    monkeypatch.setattr(functions, "sum", lambda values: -1, raising=False)
    assert search() == -1


def test_changed_signature(monkeypatch):
    signature = functions.Functions.FUNCTION_TABLE["sum"]["signature"]
    monkeypatch.setitem(signature[0], "types", ["string"])
    with pytest.raises(exceptions.JMESPathTypeError):
        port.search("sum(numbers)", DATA)


def test_own_functions_stay_usable_inside_projections():
    class Mine(functions.Functions):
        @functions.signature({"types": ["number"]})
        def _func_abs(self, value):
            return "mine"

    options = port.Options(custom_functions=Mine())
    assert port.search("numbers[*].abs(@)", DATA, options) == ["mine"] * 300


def test_interpreter_subclass():
    class Loud(visitor.TreeInterpreter):
        def visit_field(self, node, value):
            return "loud"

    parsed = port.compile("[*].n").parsed
    assert Loud().visit(parsed, ITEMS) == ["loud"] * 100


def test_expressions_of_another_search(original):
    def found(library):
        class Mine(library.functions.Functions):
            @library.functions.signature({"types": ["number"]})
            def _func_abs(self, value):
                return "mine"

        def first(expression, **options):
            return library.search(expression, {}, library.Options(**options))

        numbers = [-1] * 30
        ordered = first("&{x: @}", dict_cls=collections.OrderedDict)
        patched = first("&@")
        patched.visit = lambda node, value: -value
        return (
            library.search("map(@[0], @[1])", [first("&abs(@)", custom_functions=Mine()), numbers]),
            type(library.search("map(@[0], @[1])", [ordered, numbers])[0]),
            library.search("min_by(@[1], @[0])", [patched, list(range(30))]),
        )

    assert found(port) == found(original) == (["mine"] * 30, collections.OrderedDict, 29)


def test_ordered_dictionary_with_its_own_method(original):
    item = collections.OrderedDict(a=1)
    item.get = lambda key, default=None: "own"
    for library in (original, port):
        assert library.search("[*].a", [item] * 30) == ["own"] * 30


def test_changed_method_cache():
    class Changing(functions.Functions):
        @functions.signature({"types": ["expref"]})
        def _func_change(self, expression):
            expression.interpreter._method_cache["field"] = lambda node, value: "changed"

    options = port.Options(custom_functions=Changing())
    assert port.search("[change(&a), @[*].n]", ITEMS, options) == [None, ["changed"] * 100]


def test_ordered_results():
    options = port.Options(dict_cls=collections.OrderedDict)
    found = port.search("items[*].{b: n, a: s}", DATA, options)
    assert type(found[0]) is collections.OrderedDict
    assert list(found[0]) == ["b", "a"]


def test_the_parsed_dictionary_is_read_every_time():
    parsed = parser.Parser().parse("items[*].s")
    assert parsed.search(DATA)[0] == "x0"
    changed = parser.ParsedResult(parsed.expression, copy.deepcopy(parsed.parsed))
    assert changed.search(DATA)[0] == "x0"
    changed.parsed["children"][1]["value"] = "n"
    assert changed.search(DATA)[0] == 0


def test_results_are_the_same_objects(original):
    for library in (original, port):
        assert library.search("sort_by(a, &@)", {"a": []}) == []
        found = library.search("items[*]", DATA)
        assert found is not ITEMS
        assert found[0] is ITEMS[0]
        assert library.search("to_array(items)", DATA) is ITEMS


def test_dictionary_changed_while_nothing_else_runs():
    data = {"a": {str(number): number for number in range(1000)}}
    assert port.search("a.*", data) == list(range(1000))


DEEP = """
import importlib, sys, threading

def nested(depth):
    value = []
    for _ in range(depth):
        value = [value]
    return value

def run():
    try:
        library.search(sys.argv[3], {"a": [nested(100_000)] * 30, "b": [nested(90)] * 30})
    except RecursionError:
        pass
    print("done")

library = importlib.import_module(sys.argv[1])
threading.stack_size(int(sys.argv[2]))
thread = threading.Thread(target=run)
thread.start()
thread.join()
"""


@pytest.mark.parametrize("size", [0, 256 * 1024])
@pytest.mark.parametrize(
    "expression",
    [
        "a[*]",
        "b[?@ == @]",
        "a" + "[*]" * 60,
        "b[*]." + "[" * 60 + "@" + "]" * 60,
        "b[*]" + " | [0]" * 400,
        "b[?" + "!" * 90 + "@]",
    ],
    ids=["elements", "comparison", "projections", "lists", "pipes", "negations"],
)
def test_deep_input_on_small_threads(original: Any, expression: str, size: int):
    """Python itself runs out of a small stack in some versions, so the original has to survive first."""

    def survives(library: Any) -> bool:
        command = [sys.executable, "-c", DEEP, library.__name__, str(size), expression]
        result = subprocess.run(command, capture_output=True, check=False)
        return result.returncode == 0 and result.stdout.split() == [b"done"]

    if not survives(original):
        pytest.skip("the original does not survive this")
    assert survives(port)


def test_an_error_from_a_signal_is_not_lost():
    if not hasattr(signal, "raise_signal"):
        pytest.skip("No way to send a signal")

    class Stop(Exception):
        pass

    def handler(*_):
        raise Stop

    data = {"a": [{"b": list(range(1000))}] * 3000}
    previous = signal.signal(signal.SIGINT, handler)
    timer = threading.Timer(0.05, signal.raise_signal, (signal.SIGINT,))
    try:
        with pytest.raises(Stop):
            timer.start()
            for _ in range(1000):
                port.search("a[*].b[*]", data)
    finally:
        timer.cancel()
        signal.signal(signal.SIGINT, previous)
