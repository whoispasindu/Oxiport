"""What the original tests do not cover: which code does the work, odd objects, limits, and changes."""

from __future__ import annotations

import _thread
import copy
import datetime
import gc
import io
import pickle
import sys
import threading
import time
import weakref
from collections import OrderedDict

import pytest

import oxiport_tomlkit as port
from oxiport_tomlkit import _fast, _utils, container, items, parser
from oxiport_tomlkit.exceptions import KeyAlreadyPresent, NonExistentKey, ParseError

TEXT = """# A comment
title = "x"   # why
"a b".c = 0x1F
empty = {}

[owner]
born = 1979-05-27T07:32:00-08:00
list = [
  1, 2.50, # two
  'three',
]
point = {x = 1, y = {z = true}}

[[fruit]]
name = "apple"
  [fruit.size]
  cm = +7
[[fruit]]

[tool.a]
b = 1
[other]
[tool.c]
d = inf
"""
DATA = {
    "a": 1,
    "t": {"b": [1, "x", {"c": 1.5, "d": True}], "u": {"e": "\x00\n"}},
    "l": [{"f": datetime.date(2020, 1, 2)}, {"g": []}],
    "z": (1, 2),
}


def parts(document: port.TOMLDocument) -> list[object]:
    """All objects of a document."""
    found, waiting = {}, [document]
    while waiting:
        part = waiting.pop()
        if id(part) not in found:
            found[id(part)] = part
            waiting += gc.get_referents(part) if type(part).__module__.startswith("oxiport_tomlkit") else []
            waiting += part if type(part) in (list, tuple) else part.values() if type(part) is dict else []
    return list(found.values())


@pytest.mark.parametrize("text", [TEXT, TEXT.replace("\n", "\r\n"), "", "\n", "a = 1", TEXT.encode()])
def test_rust_does_the_work(text):
    document = _fast.parse(text)
    assert type(document) is port.TOMLDocument
    plain = text.decode() if isinstance(text, bytes) else text
    assert _fast._library.write(document) == plain == document.as_string() == port.dumps(document)
    assert _fast._library.unwrap(document) == document.unwrap() == port.parse(text)
    assert document._parsed is False


def test_rust_writes_large_documents_and_dictionaries():
    document = port.parse(TEXT)
    assert _fast.as_string(document) == TEXT
    assert _fast.unwrap(document) == document
    assert _fast.as_string(port.parse("a = 1")) is None
    for text in ("a = 1\n" + "[[p]]\n" * 20, "a = [" + "1, " * 20 + "]"):
        assert _fast.as_string(port.parse(text)) == text
    assert _fast.dumps(DATA, False) == port.dumps(DATA) == port.item(DATA).as_string()


def test_files():
    assert port.load(io.StringIO(TEXT)) == port.loads(TEXT) == port.load(io.BytesIO(TEXT.encode()))
    file = io.StringIO()
    port.dump(DATA, file)
    assert file.getvalue() == port.dumps(DATA)


def test_python_does_what_rust_does_not_know():
    class Text(str):
        pass

    for text in (Text("a = 1"), bytearray(b"a = 1"), "a = 1\ra = 1", "a = '\ud800'", b"\xff", 5, "a = 1\na = 2"):
        assert _fast.parse(text) is None
    for data in (OrderedDict(a=1), {1: 2}, {"a": Text("b")}, {"a": None}, {"a": "\ud800"}, {"a": port.item(1)}):
        assert _fast.dumps(data, False) is None
    assert _fast.dumps({"a": 1}, 1) is None
    assert port.dumps(OrderedDict(b=1, a=2), sort_keys=True) == "a = 2\nb = 1\n"
    assert port.parse("a = '\ud800'")["a"] == "\ud800"
    with pytest.raises(ParseError):
        port.parse(5)


@pytest.mark.parametrize(
    ("text", "place"),
    [
        ("a = 1\nb = ", (2, 0)),
        ("[a", (1, 0)),
        ("a = 1\n[b]\nc = 1 2", (3, 6)),
        ("a = [1,,2]", (1, 7)),
        ("a = 01", (1, 0)),
    ],
)
def test_errors(text, place):
    with pytest.raises(ParseError) as caught:
        port.parse(text)
    assert (caught.value.line, caught.value.col) == place


def test_keys_that_are_there_twice():
    with pytest.raises(ParseError, match='Key "a" already exists') as caught:
        port.parse("a = 1\na = 2")
    assert isinstance(caught.value.__cause__, KeyAlreadyPresent)


def test_changes_after_reading():
    document = port.parse(TEXT)
    document["owner"]["list"].append(4)
    document["tool"]["c"]["new"] = {"k": "v"}
    document["fruit"].append({"name": "pear"})
    del document["a b"]
    document["owner"]["point"]["y"]["z"] = False
    with pytest.raises(NonExistentKey):
        del document["a b"]
    text = document.as_string()
    assert _fast._library.write(document) == text
    assert port.parse(text).unwrap() == document.unwrap()
    for line in ("point = {x = 1, y = {z = false}}", "[tool.c.new]", 'name = "pear"', "  1, 2.50, # two"):
        assert line in text


def test_copies():
    document = port.parse(TEXT)
    for made in (copy.copy(document), copy.deepcopy(document), pickle.loads(pickle.dumps(document))):
        assert type(made) is port.TOMLDocument
        assert made.as_string() == TEXT
        assert made == document
    other = copy.deepcopy(document)
    other["owner"]["point"]["x"] = 5
    assert document["owner"]["point"]["x"] == 1


def test_objects_have_their_own_white_space():
    document = port.parse("a = 1\nb = 1\n")
    document["a"].trivia.trail = ""
    assert document["b"].trivia.trail == "\n"
    assert vars(document["a"]).keys() == vars(port.parse("a = 0b1\n")["a"]).keys()


def test_an_array_of_tables_in_a_table_that_is_out_of_order():
    document = port.parse("[[a.b]]\nx = 1\n[[a.b]]\nx = 2\n[c]\n[a.d]\n[[c.e]]\n")
    inner = document["a"]._internal_container
    assert [table["x"] for table in dict.__getitem__(inner, "b")] == [1, 2]


def test_white_space_in_a_table_that_is_out_of_order():
    document = port.parse("[a]\n# c\n\n[[a.b.c]]\n[a.b]\n\nx = 1\n[d]\n[a.e]\n")
    numbers = document["a"]._tables_map
    assert {key and key.key: value for key, value in numbers.items()} == {None: [0], "b": [0], "e": [1]}
    document = port.parse("[d.c]\nx = 1\n[d.c.b]\n# c\n\n[[d.c.a]]\n[[d.c.b.c]]\n\n[d.c.b]\n\ny = 1\n")
    numbers = document["d"]["c"]["b"]._tables_map
    assert numbers[None] == [0, 2]


def test_the_first_error_of_tables_that_do_not_fit():
    text = "[[c.d]]\n# c\n[[c.d.b]]\n[[c.d.b]]\n[b]\n[[c.d.b.c]]\n[c.d.b]\n# c\nx8.y = true\n[c.d]\n[[c.d.b.c.a]]\n"
    document = port.parse(text)
    assert _fast._library.unwrap(document) is None
    with pytest.raises(KeyAlreadyPresent, match='"d"'):
        document.unwrap()


@pytest.mark.parametrize(
    ("table", "text"),
    [
        ("{a=1 # c,\n}", "{a=1 # c\n}"),
        ("{# c,,,\n}", "{# c\n}"),
        ("{a=1, # c,d\n}", None),
        ("{a=1, # c,d\nb=2 # e,\n}", None),
    ],
)
def test_comments_with_commas_in_inline_tables(original, table, text):
    many = "".join(f"k{number} = 0\n" for number in range(30))
    found = port.parse(f"{many}x = {table}\n")
    assert _fast.as_string(found) == found.as_string() == original.parse(f"{many}x = {table}\n").as_string()
    assert text is None or found.as_string() == f"{many}x = {text}\n"


def test_added_commas_in_inline_tables(original):
    def change(library, text, comment, comma):
        document = library.parse("".join(f"k{number} = 0\n" for number in range(30)) + text)
        table = document["x"]
        if comment:
            table["a"].comment(comment)
        table.append("b", 2)
        table["b"].trivia.indent = ""
        table.add(library.ws(comma))
        return document.as_string()

    for text in ("x = {a=1}\n", "x = {}\na = 1\n", "x = {a = 1 }\n"):
        for comment in ("c", "c,", "") if "{a" in text else ("",):
            for comma in (",", " ", " , "):
                assert change(port, text, comment, comma) == change(original, text, comment, comma)


def test_objects_of_other_classes():
    class Loud(items.String):
        def as_string(self):
            return "LOUD"

    document = port.parse(TEXT)
    document["title"] = Loud.from_raw("y")
    assert _fast.as_string(document) is None
    assert "title = LOUD" in document.as_string()
    document = port.parse(TEXT)
    document["owner"].display_name = 5
    with pytest.raises(TypeError):
        document.as_string() + 1


def test_objects_without_their_attributes():
    document = port.parse(TEXT)
    del document["title"]._original
    assert _fast._library.write(document) is None
    with pytest.raises(AttributeError, match="_original"):
        document.as_string()
    document = port.parse(TEXT)
    document._body.clear()
    assert _fast._library.unwrap(document) is None
    with pytest.raises(IndexError):
        document.unwrap()


CHANGES = [
    (items.String, "as_string", lambda self: "'new'"),
    (items.Integer, "unwrap", lambda self: 5),
    (items.Trivia, "__eq__", lambda self, other: True),
    (container.Container, "_render_simple_item", lambda self, key, item, prefix=None: "x"),
    (container.OutOfOrderTableProxy, "unwrap", lambda self: 6),
    (parser.Parser, "_parse_value", lambda self: items.item(3)),
    (items, "escape_string", lambda text, sequences=None: text),
    (items, "len", lambda value: 0),
    (parser, "parse_rfc3339", lambda text: None),
    (container, "Null", type("Null", (items.Null,), {})),
]


@pytest.mark.parametrize(("owner", "name", "value"), CHANGES)
def test_changes_to_the_library(monkeypatch, owner, name, value):
    document = port.parse(TEXT)
    assert _fast._is_ready()
    monkeypatch.setattr(owner, name, value, raising=False)
    assert _fast.parse(TEXT) is None
    assert _fast.as_string(document) is None
    assert _fast.unwrap(document) is None
    assert _fast.dumps(DATA, False) is None
    monkeypatch.undo()
    assert _fast._is_ready()
    assert document.as_string() == TEXT


def test_changes_have_an_effect(monkeypatch):
    document = port.parse(TEXT)
    monkeypatch.setattr(items.String, "as_string", lambda self: "'new'")
    assert "title = 'new'" in document.as_string()
    assert port.dumps({"a": "b"}) == "a = 'new'\n"
    monkeypatch.undo()
    monkeypatch.setitem(_utils._compact_escapes, "\n", "\\N")
    assert port.dumps({"a": "\n"}) == 'a = "\\N"\n'


def test_encoders_of_programs():
    def encode(value, _parent=None, _sort_keys=False):
        if isinstance(value, complex):
            return port.string(str(value))
        raise port.exceptions.ConvertError

    port.register_encoder(encode)
    try:
        assert port.dumps({"a": 1j, "b": [2j]}) == 'a = "1j"\nb = ["2j"]\n'
    finally:
        port.unregister_encoder(encode)


NESTED = {
    "arrays": lambda count: "a = " + "[" * count + "]" * count,
    "tables": lambda count: "a = " + "{a = " * count + "1" + "}" * count,
    "keys": lambda count: ".".join("a" * count) + " = 1",
    "headers": lambda count: "[" + ".".join("a" * count) + "]\nb = 1",
    "all": lambda count: f"[[{'.'.join('a' * count)}]]\n{'.'.join('b' * count)} = {'[' * count}{']' * count}",
}


@pytest.mark.parametrize("name", NESTED)
def test_deep_nesting(name):
    for count in (10, 39, 40, 41, 60):
        text = NESTED[name](count)
        document = port.parse(text)
        assert document.as_string() == text
        plain = document.unwrap()
        assert port.dumps(plain) == port.item(plain).as_string()
    assert _fast.parse(NESTED[name](10)) is not None


@pytest.mark.parametrize("name", ["arrays", "tables"])
def test_too_deep_nesting(name):
    with pytest.raises((RecursionError, ParseError)):
        port.parse(NESTED[name](3000))
    data: object = 1
    for _ in range(3000):
        data = [data] if name == "arrays" else {"a": data}
    with pytest.raises(RecursionError):
        port.dumps({"a": data})


def test_dictionaries_that_contain_themselves():
    data: dict[str, object] = {}
    data["a"] = data
    with pytest.raises(RecursionError):
        port.dumps(data)


def test_little_room_on_the_stack():
    def use(count):
        return use(count - 1) if count else _fast.parse(TEXT)

    assert use(10) is not None
    depth = len(__import__("inspect").stack())
    assert use(sys.getrecursionlimit() - depth - 100) is None


def test_threads_with_a_small_stack():
    results = []

    def work():
        for name in NESTED:
            document = _fast._library.parse(NESTED[name](12))
            plain = _fast._library.unwrap(document)
            results.append((_fast._library.write(document), _fast._library.write_plain(plain, True)))

    size = threading.stack_size(256 * 1024)
    try:
        threads = [threading.Thread(target=work) for _ in range(4)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
    finally:
        threading.stack_size(size)
    assert len(results) == 4 * len(NESTED)
    assert None not in [text for pair in results for text in pair]


def test_threads_that_change_a_document():
    document = port.parse(TEXT)
    done = threading.Event()

    def change():
        while not done.is_set():
            document["extra"] = port.item([1, 2])
            document["owner"]["list"].append(1)
            document["owner"]["list"].pop()
            document.remove("extra")

    thread = threading.Thread(target=change)
    thread.start()
    try:
        for _ in range(300):
            for work in (_fast._library.write, _fast._library.unwrap):
                try:
                    work(document)
                except Exception as error:
                    assert type(error).__module__ in ("builtins", "oxiport_tomlkit.exceptions")
    finally:
        done.set()
        thread.join()


def test_objects_are_freed():
    document = port.parse(TEXT)
    kept = [
        weakref.ref(part)
        for part in parts(document)
        if isinstance(part, (items.Table, items.Trivia, container.Container))
    ]
    assert len(kept) > 20
    document.as_string()
    document.unwrap()
    del document
    gc.collect()
    assert not [each for each in kept if each() is not None]


def test_nothing_new_in_objects():
    assert sorted(vars(port.parse("a = 1"))) == sorted(vars(port.document()))
    assert sorted(vars(port.parse("a = 1")["a"])) == sorted(vars(port.integer("1")))
    assert dir(port.TOMLDocument) == dir(container.Container)


TABLES = "[[p]]\nq = [1, 2, 3]\n" * 20_000
DOTTED = "[t]\n" + "".join(f"a.k{number} = {{x = [1, 'b']}}\n" for number in range(3000))
JOBS = {
    "parse a slow document": lambda: lambda: port.parse(DOTTED),
    "parse": lambda: lambda: port.parse(TABLES),
    "as_string": lambda: port.parse(TABLES).as_string,
    "unwrap": lambda: port.parse(TABLES).unwrap,
    "dumps": lambda: lambda: port.dumps({"a": [{"b": [1, 2, 3]}] * 100_000}),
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
    assert port.parse("a = 1") == {"a": 1}
