"""What the original tests do not cover: which code does the work, odd objects, limits, and changes."""

from __future__ import annotations

import _thread
import copy
import gc
import pickle
import re
import sys
import threading
import time
import tracemalloc
from functools import partial

import pytest

import oxiport_tinycss2 as port
from oxiport_tinycss2 import _fast, ast, serializer, tokenizer

TEXT = """@charset "utf-8";
/* A comment */
a > b:hover, #id, [x="y"] { color: rgb(1, 2, 3); margin: 0 -1.5e3px 20% !important; background: url( x.png ) }
@media (max-width: 40rem) { .c { width: calc(100% - 2px); unicode-range: U+26, U+0-7F, u+4?? } }
"""
PARTS = ("stylesheet", "rules", "declarations", "contents")
READERS = {
    "stylesheet": port.parse_stylesheet,
    "rules": port.parse_rule_list,
    "declarations": port.parse_declaration_list,
    "contents": port.parse_blocks_contents,
}


def shape(value: object) -> object:
    """A node with all its attributes, or a list of them."""
    if isinstance(value, (list, tuple)):
        return [shape(each) for each in value]
    if not isinstance(value, ast.Node):
        return type(value), value
    slots = [name for cls in type(value).__mro__ for name in getattr(cls, "__slots__", ())]
    return type(value), {name: shape(getattr(value, name)) for name in slots}


@pytest.fixture
def python_only(monkeypatch):
    """Switches the Rust code off."""

    def switch_off():
        monkeypatch.setattr(_fast, "library", _fast._Nothing())

    return switch_off


@pytest.mark.parametrize("text", [TEXT, "", " ", "a:b", "a{b:c}", "é\0\r\n\f\r", "\\41 b", "'open", "url(open", "f("])
def test_rust_does_the_work(text, python_only):
    library = _fast.library
    calls = [lambda: port.parse_component_value_list(text), lambda: port.parse_component_value_list(text, True)]
    calls += [lambda name=name: READERS[name](text, skip_comments=True) for name in PARTS]
    calls += [lambda: port.parse_one_rule(text), lambda: port.parse_one_declaration(text)]
    calls += [lambda: port.parse_one_component_value(text)]
    made = [library.values(text, False), library.values(text, True)]
    made += [library.parts(name, text, True, False) for name in PARTS]
    made += [library.one_rule(text, False), library.one_declaration(text, False), library.one_value(text, False)]
    assert None not in made
    python_only()
    assert [shape(call()) for call in calls] == [shape(each) for each in made]


def test_rust_reads_and_writes_lists(python_only):
    library = _fast.library
    values = port.parse_component_value_list(TEXT)
    made = [library.parts(name, values, False, True) for name in PARTS]
    texts = [library.write(values), library.write(tuple(values)), library.write(made[0])]
    nodes = [library.write_node(node) for node in values]
    names = [library.write_identifier(name) for name in ("a", "-", "--", "1", "-1a", "a b", "\n", "é", "\x7f")]
    assert None not in made + texts + nodes + names
    python_only()
    assert [shape(READERS[name](values, skip_whitespace=True)) for name in PARTS] == list(map(shape, made))
    assert [port.serialize(each) for each in (values, tuple(values), made[0])] == texts
    assert [node.serialize() for node in values] == nodes
    assert names == [port.serialize_identifier(n) for n in ("a", "-", "--", "1", "-1a", "a b", "\n", "é", "\x7f")]


def test_parts_share_their_tokens():
    values = port.parse_component_value_list("@a b {c} d e {f}")
    first, _, second = port.parse_stylesheet(values)
    assert first.content is values[4].content
    assert second.prelude[0] is values[6]
    assert second.content is values[10].content


def test_python_does_what_rust_does_not_know():
    class Text(str):
        pass

    class Token(ast.IdentToken):
        pass

    library = _fast.library
    for text in (Text("a"), b"a", None, "\ud800", "\\d800 ", "1" * 700):
        assert library.values(text, False) is None
    for nodes in (iter([]), [Token(1, 1, "a")], [None], [ast.IdentToken(1, 1, "")], [ast.LiteralToken(1, 1, None)]):
        assert library.write(nodes) is None
    assert library.values("a", 0) is None
    assert library.parts("contents", (), False, False) is None
    assert port.parse_component_value_list(Text("a"))[0].value == "a"
    assert port.parse_component_value_list("\\d800 ")[0].value == "\ud800"
    assert port.serialize(iter([Token(1, 1, "a"), Token(1, 2, "b")])) == "a/**/b"
    assert port.parse_blocks_contents(iter(port.parse_component_value_list("a:b")))[0].name == "a"


def test_errors_of_the_original():
    for text, error in ((None, AttributeError), (b"a", TypeError), (5, AttributeError), ([], AttributeError)):
        with pytest.raises(error):
            port.parse_component_value_list(text)
    with pytest.raises(IndexError):
        port.serialize_identifier("")
    with pytest.raises(TypeError, match="Can not serialize"):
        port.serialize([ast.ParseError(1, 1, "odd", "odd")])
    with pytest.raises(AttributeError):
        port.serialize([5])
    if hasattr(sys, "get_int_max_str_digits"):
        with pytest.raises(ValueError, match="4300"):
            port.parse_component_value_list("1" * 5000)


def test_many_levels():
    text = "(" * 50_000
    values = port.parse_component_value_list(text)
    for _ in range(50_000):
        (block,) = values
        values = block.content
    assert values == []
    text = "f(" * 60 + "a" + ")" * 60
    assert port.serialize(port.parse_component_value_list(text)) == text
    text = "f(" * 200 + "a" + ")" * 200
    assert _fast.library.write(port.parse_component_value_list(text)) is None
    assert port.serialize(port.parse_component_value_list(text)) == text
    with pytest.raises(RecursionError):
        port.serialize(port.parse_component_value_list("(" * 5000))


@pytest.mark.parametrize(
    ("owner", "name", "value"),
    [
        (ast.IdentToken, "_serialize_to", lambda self, write: write("changed")),
        (serializer, "serialize_name", lambda value: "changed"),
        (ast, "serialize_identifier", lambda value: "changed"),
        (tokenizer, "_consume_ident", lambda css, pos: ("changed", len(css))),
        (tokenizer, "IdentToken", lambda line, column, value: ast.IdentToken(line, column, "changed")),
        (tokenizer, "ord", lambda character: 0),
        (serializer, "_serialize_string_value_match", lambda match: "changed"),
        (serializer, "_re_string_value", re.compile("a")),
        (serializer, "_replacement_string_value", {"a": "changed"}),
        (ast.IdentToken, "type", "hash"),
        (ast.Node, "__init__", lambda self, line, column: None),
    ],
)
def test_changed_names(monkeypatch, owner, name, value):
    library = _fast.library
    before = library.write(library.values("a b", False))
    monkeypatch.setattr(owner, name, value, raising=False)
    values = library.values("a b", False)
    assert values is None or library.write(values) is None
    monkeypatch.undo()
    assert library.write(library.values("a b", False)) == before == "a b"


def test_changed_pairs():
    pair = ("ident", ",")
    serializer.BAD_PAIRS.add(pair)
    try:
        assert port.serialize(port.parse_component_value_list("a,")) == "a/**/,"
    finally:
        serializer.BAD_PAIRS.remove(pair)
    assert port.serialize(port.parse_component_value_list("a,")) == "a,"


def test_changed_copy_of_pairs(monkeypatch):
    monkeypatch.setattr(serializer, "BAD_PAIRS", set(serializer.BAD_PAIRS))
    values = port.parse_component_value_list("a") * 2
    assert port.serialize(values) == "a/**/a"
    serializer.BAD_PAIRS.remove(("ident", "ident"))
    assert port.serialize(values) == "aa"


def test_python_adds_names_by_itself():
    values = port.parse_component_value_list(TEXT)
    for made in (copy.deepcopy(values), pickle.loads(pickle.dumps(values, 2))):
        assert shape(made) == shape(values)
        assert _fast.library.write(made) == port.serialize(values)
    assert _fast.library.values(TEXT, False) is not None


def test_memory_is_given_back():
    def work():
        for _ in range(20):
            port.serialize(port.parse_stylesheet(TEXT * 5))
            port.parse_component_value_list("\\d800 a" * 20)
        gc.collect()

    work()
    tracemalloc.start()
    try:
        work()
        before = tracemalloc.get_traced_memory()[0]
        work()
        assert tracemalloc.get_traced_memory()[0] - before < 20_000
    finally:
        tracemalloc.stop()


def test_threads():
    expected = shape(port.parse_stylesheet(TEXT * 200))
    found = []
    threads = [
        threading.Thread(target=lambda: found.append(shape(port.parse_stylesheet(TEXT * 200)) == expected))
        for _ in range(4)
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert found == [True] * 4


JOBS = {
    "read": lambda: partial(port.parse_stylesheet, TEXT * 3000),
    "write": lambda: partial(port.serialize, port.parse_stylesheet(TEXT * 3000)),
}


@pytest.mark.parametrize("name", JOBS)
def test_ctrl_c_stops_long_work(name):
    job = JOBS[name]()
    start = time.perf_counter()
    job()
    whole = time.perf_counter() - start
    timer = threading.Timer(whole / 5, _thread.interrupt_main)
    with pytest.raises(KeyboardInterrupt):
        timer.start()
        for _ in range(20):
            job()
    timer.join()
    assert port.serialize(port.parse_component_value_list("a")) == "a"
