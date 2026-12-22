"""Rare cases in which a program could notice that the work is done another way, checked against the original."""

from __future__ import annotations

import io
from collections import defaultdict
from collections.abc import Callable
from types import ModuleType
from typing import Any
from xml.sax import saxutils

import pytest

import oxiport_xmltodict as port

original = pytest.importorskip("xmltodict")

NAMESPACES = '<a xmlns="u"><b/><b/><b/></a>'


def outcome(call: Callable[..., Any], *arguments: Any, **options: Any) -> Any:
    try:
        return repr(call(*arguments, **options))
    except Exception as error:
        return type(error).__name__, str(error), repr(error.__context__)


def error_contexts(module: ModuleType) -> Any:
    def fail(path, key, value):
        raise ZeroDivisionError

    results = [
        outcome(module.parse, "<a><b/></a>", force_list=fail),
        outcome(module.parse, "<a>x</a>", force_cdata=fail),
    ]
    try:
        raise LookupError("outer")
    except LookupError:
        stop = {"item_depth": 2, "item_callback": lambda path, item: False}
        return [*results, outcome(module.parse, "<a><b/></a>", **stop)[2]]


def too_many_digits(module: ModuleType) -> Any:
    outputs = [io.StringIO(), io.BytesIO()]
    tree = {"a": {"b": 1, "c": 10**5000}}
    return [(outcome(module.unparse, tree, output), output.getvalue()) for output in outputs]


def truth_of_objects(module: ModuleType) -> Any:
    class Once:
        asked = 0

        def __bool__(self):
            self.asked += 1
            return self.asked == 1

        def __call__(self, path, key, value):
            return key.upper(), value

    class Short(str):
        asked = 0

        def __bool__(self):
            Short.asked += 1
            return True

    once = Once()
    result = module.parse('<a x="1" y="2"/>', postprocessor=once)
    short = module.parse(NAMESPACES, process_namespaces=True, namespaces={"u": Short("p")})
    return result, once.asked, short, Short.asked


def comparisons(module: ModuleType) -> Any:
    class Picky:
        asked = 0

        def __eq__(self, other):
            Picky.asked += 1
            if Picky.asked == 4:
                raise RuntimeError("compared")
            return False

        __hash__ = None

    results = [
        outcome(module.parse, document, force_list=[Picky()])
        for document in ["<a><b/></x>", "<a><b/></a>", "<a><b/><c/></a>"]
    ]
    return results, Picky.asked


def namespace_factories(module: ModuleType) -> Any:
    results = []
    for error in [None, KeyError, RuntimeError]:
        calls = []

        def make(error=error, calls=calls):
            calls.append(1)
            if error and (error is KeyError or len(calls) == 1):
                raise error("made")

        short = defaultdict(make)
        for document in [NAMESPACES, NAMESPACES[:-1]]:
            results.append(outcome(module.parse, document, process_namespaces=True, namespaces=short))
        results.append((len(calls), dict(short)))
    return results


def files_with_own_methods(module: ModuleType) -> Any:
    source, output = io.BytesIO(b"<a/>"), io.StringIO()
    read, write, calls = source.read, output.write, []
    source.read = lambda size: calls.append(size) or read(size)
    output.write = lambda text: calls.append(text) or write(text)
    module.unparse(module.parse(source), output)
    return calls


def text_outputs(module: ModuleType) -> Any:
    results = []
    for encoding in ["utf-8", "ascii", "cp1252"]:
        for line_buffering in [True, False]:
            memory = io.BytesIO()
            text = io.TextIOWrapper(memory, encoding=encoding, line_buffering=line_buffering)
            results.append(outcome(module.unparse, {"a": "é\n"}, text, pretty=True, full_document=False))
            results.append(memory.getvalue())
            text.flush()
            results.append(memory.getvalue())
    translated = io.StringIO(newline=None)
    module.unparse({"a": {"b": None}}, translated, pretty=True, newl="\r", indent="\n")
    return [*results, translated.getvalue()]


def odd_choosers(module: ModuleType) -> Any:
    choosers = [["b", 1], [1], {"b": 1, 2: 3}, (), 5, b"b", 0, 1.5, "ab"]
    keys = [[], 5, None, ("b",)]
    results = [outcome(module.parse, "<a><b/></a>", force_list=chooser) for chooser in choosers]
    for key in keys:
        options = {"force_list": {"b"}, "postprocessor": lambda path, name, value, key=key: (key, value)}
        results.append(outcome(module.parse, "<a><b/></a>", **options))
    return results


def standard_library_changes(module: ModuleType) -> Any:
    results = []
    for name in ["escape", "quoteattr"]:
        with pytest.MonkeyPatch.context() as patch:
            patch.setattr(saxutils, name, lambda text, entities=None: "'new'")
            results.append(module.unparse({"a": {"@b": 1, "#text": "t"}}))
    return results


@pytest.mark.parametrize(
    "case",
    [
        error_contexts,
        too_many_digits,
        truth_of_objects,
        comparisons,
        namespace_factories,
        files_with_own_methods,
        text_outputs,
        odd_choosers,
        standard_library_changes,
    ],
)
def test_same_as_the_original(case: Callable[[ModuleType], Any]):
    assert repr(case(port)) == repr(case(original))
