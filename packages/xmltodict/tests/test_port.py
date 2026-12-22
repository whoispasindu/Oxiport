"""Checks of the port that need no original: paths into Rust, odd arguments and hostile input."""

from __future__ import annotations

import io
from collections import OrderedDict, defaultdict
from datetime import date, datetime
from decimal import Decimal
from xml.parsers.expat import ExpatError

import pytest

import oxiport_xmltodict as port
from oxiport_xmltodict import _core

XML = '<a id="1"><b>x</b><b>y</b><c k="v">text</c><!-- note --></a>'
TREE = {"a": {"@id": "1", "b": ["x", "y"], "c": {"@k": "v", "#text": "text"}}}


@pytest.fixture
def answers(monkeypatch):
    """Notes for each call whether Rust gave the answer."""
    answers = []

    class Spy:
        __version__ = _core.__version__

        @staticmethod
        def parse(*arguments):
            result = _core.parse(*arguments)
            answers.append(result is not NotImplemented)
            return result

        @staticmethod
        def unparse(*arguments):
            result = _core.unparse(*arguments)
            answers.append(result is not NotImplemented)
            return result

    monkeypatch.setitem(vars(port), "_core", Spy)
    return answers


@pytest.mark.parametrize(
    "document",
    [
        XML,
        XML.encode(),
        b"\xef\xbb\xbf" + XML.encode(),
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n' + XML,
        '<?xml version="1.0" encoding="latin-1"?>\n' + XML,
        '<!DOCTYPE a PUBLIC "-//X//Y" "http://example.com/a.dtd">' + XML,
        "<?style sheet?>" + XML + "\n<!-- end -->\n",
        io.BytesIO(XML.encode()),
    ],
)
def test_rust_reads_ordinary_documents(answers, document):
    assert port.parse(document) == TREE
    assert answers == [True]


@pytest.mark.parametrize(
    "options",
    [
        {"attr_prefix": "!", "cdata_key": "t", "strip_whitespace": False, "cdata_separator": "|"},
        {"force_list": ("c",), "force_cdata": True, "process_comments": True, "comment_key": "note"},
        {"force_list": lambda path, key, value: key == "c"},
        {"dict_constructor": OrderedDict, "xml_attribs": False},
        {"process_namespaces": True, "namespaces": defaultdict(lambda: None)},
        {"postprocessor": lambda path, key, value: (key, value)},
        {"item_depth": 2, "item_callback": lambda path, item: True},
    ],
)
def test_rust_knows_the_options(answers, options):
    port.parse(XML, **options)
    assert answers == [True]


@pytest.mark.parametrize(
    "options",
    [{}, {"pretty": True, "indent": 2, "newl": "\r\n"}, {"short_empty_elements": True, "full_document": False}],
)
@pytest.mark.parametrize("output", [None, io.StringIO, io.BytesIO])
def test_rust_writes_ordinary_dictionaries(answers, options, output):
    tree = {"a": {"@n": 1, "b": [None, True, 2.5, b"x"], "c": OrderedDict(d=date(2026, 1, 2), e=Decimal("1.50"))}}
    port.unparse(tree, **({"output": output()} if output else {}), **options)
    assert answers == [True]


def test_file_position_after_a_mistake():
    document = io.BytesIO(b"??<a></b>" + b" " * 5000)
    document.seek(2)
    with pytest.raises(ExpatError, match="mismatched tag: line 1, column 5"):
        port.parse(document)
    assert document.tell() == 2050


def test_text_files(tmp_path):
    path = tmp_path / "a.xml"
    with path.open("w", encoding="utf-8", newline="") as file:
        port.unparse({"a": "é\n"}, file)
    assert path.read_bytes() == '<?xml version="1.0" encoding="utf-8"?>\n<a>é\n</a>'.encode()
    with path.open("rb") as file:
        assert port.parse(file, strip_whitespace=False) == {"a": "é\n"}
        assert file.read() == b""
    with path.open("w", encoding="ascii") as file, pytest.raises(UnicodeEncodeError) as caught:
        port.unparse({"a": {"b": "x", "c": "é"}}, file)
    assert caught.value.object == "é"


def test_callbacks_run_only_once_and_not_before_a_mistake_is_found():
    seen = []

    def note(path, key, value):
        seen.append(key)
        return key, value

    assert port.parse("<a><b>1</b></a>", postprocessor=note) == {"a": {"b": "1"}}
    assert seen == ["b", "a"]
    seen.clear()
    with pytest.raises(ExpatError):
        port.parse("<a><b>1</b><c>2</c>", postprocessor=note)
    assert seen == ["b", "c"]


def test_text_of_objects_is_asked_once():
    class Loud:
        calls = 0

        def __str__(self):
            self.calls += 1
            return "loud"

    loud = Loud()
    assert port.unparse({"a": {"b": 1, "c": loud}}, full_document=False) == "<a><b>1</b><c>loud</c></a>"
    assert loud.calls == 1


def test_postprocessor_results():
    for result in [5, (1,), (1, 2, 3), ([], 1)]:
        with pytest.raises((TypeError, ValueError)):
            port.parse("<a/>", postprocessor=lambda path, key, value, result=result: result)
    assert port.parse("<a/>", postprocessor=lambda path, key, value: ["k", [1]]) == {"k": [1]}
    document = "<a><b/><b/><b/></a>"
    assert port.parse(document, postprocessor=lambda p, k, v: (k, [1]) if k == "b" else (k, v)) == {
        "a": {"b": [1, [1], [1]]}
    }


def test_changed_path_stays_the_program_s():
    def clear(path, key, value):
        path.clear()
        return key, value

    with pytest.raises(IndexError, match="pop from empty list"):
        port.parse("<a><b/></a>", postprocessor=clear)


def test_long_files_are_left_to_python(monkeypatch, answers):
    monkeypatch.setattr(port._helpers, "LONGEST_IN_MEMORY", 100)
    document = port.unparse({"a": {"b": ["x"] * 50}})
    source, output = io.BytesIO(document.encode()), io.BytesIO()
    port.unparse(port.parse(source), output)
    assert output.getvalue().decode() == document
    assert answers == [True, False, False]


def test_deep_documents():
    depth = 50_000
    tree = port.parse("<a>" * depth + "</a>" * depth)
    for _ in range(depth):
        tree = tree["a"]
    assert tree is None


def test_deep_dictionaries():
    def nest(depth):
        tree = None
        for _ in range(depth):
            tree = {"a": tree}
        return tree

    for depth in (149, 150, 151, 152, 400):
        assert port.unparse(nest(depth), full_document=False) == "<a>" * depth + "</a>" * depth
    with pytest.raises(RecursionError):
        port.unparse(nest(100_000))
    loop = {}
    loop["a"] = loop
    with pytest.raises(RecursionError):
        port.unparse(loop)


def test_many_prefixes_and_attributes():
    count = 2000
    declarations = "".join(f' xmlns:n{i}="u{i}"' for i in range(count))
    document = f"<a{declarations}>" + "".join(f"<n{i}:b/>" for i in range(count)) + "</a>"
    assert port.parse(document, process_namespaces=True)["a"][f"u{count - 1}:b"] is None
    attributes = "".join(f' b{i}="{i}"' for i in range(count))
    assert port.parse(f"<a{attributes}/>")["a"]["@b1999"] == "1999"
    with pytest.raises(ExpatError, match="duplicate attribute"):
        port.parse(f'<a{attributes} b7=""/>')


@pytest.mark.parametrize(
    ("document", "message"),
    [
        ("", "no element found: line 1, column 0"),
        ("<a>&nbsp;</a>", "undefined entity: line 1, column 3"),
        ("<a>\x00</a>", "not well-formed"),
        ('<!DOCTYPE a [<!ENTITY x "y">]><a>&x;</a>', "entities are disabled"),
        ("<a/><b/>", "junk after document element: line 1, column 4"),
        ("<a b='<'/>", "not well-formed"),
        ("<a>&#xFFFF;</a>", "reference to invalid character number"),
    ],
)
def test_mistakes(document, message):
    with pytest.raises((ExpatError, ValueError), match=message):
        port.parse(document)


def test_replaced_parts_are_used(monkeypatch):
    assert port.unparse({"a": 1}, full_document=False) == "<a>1</a>"
    with monkeypatch.context() as patch:
        patch.setattr(port, "_convert_value_to_string", lambda value, **options: "new")
        assert port.unparse({"a": 1}, full_document=False) == "<a>new</a>"
    with monkeypatch.context() as patch:
        patch.setattr(port._XMLGenerator, "comment", lambda self, text: self._write("?"))
        assert port.unparse({"#comment": "x", "a": 1}, full_document=False) == "?<a>1</a>"
    with monkeypatch.context() as patch:
        patch.setattr(port._DictSAXHandler, "comments", lambda self, data: None)
        assert port.parse("<a><!--x--></a>", process_comments=True) == {"a": None}
    assert port.parse("<a><!--x--></a>", process_comments=True) == {"a": {"#comment": "x"}}


def test_dates_with_time_and_own_dictionaries():
    class Own(dict):
        def items(self):
            return [("b", "own")]

    tree = {"a": {"when": datetime(2026, 1, 2, 3), "own": Own(x=1)}}
    expected = "<a><when>2026-01-02 03:00:00</when><own><b>own</b></own></a>"
    assert port.unparse(tree, full_document=False) == expected
