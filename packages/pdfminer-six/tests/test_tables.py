"""Check mappings, cross-references, stream state and guard coverage."""

import builtins
import contextlib
import importlib
import inspect
import io
import pkgutil
import typing

import pytest
from pdfwriter import paragraph, pdf
from test_differential import exception
from test_parsers import state, trace

import oxiport_pdfminer as port
from oxiport_pdfminer import _fast, _parser, arcfour, cmapdb, high_level, pdfdocument, pdfparser, psparser


def inspect_definitions(obj, seen):
    for value in tuple(vars(obj).values()):
        if isinstance(value, (staticmethod, classmethod)):
            value = value.__func__
        if not (inspect.isclass(value) or inspect.isfunction(value)):
            continue
        if value in seen or not value.__module__.startswith(port.__name__):
            continue
        seen.add(value)
        inspect.getdoc(value)
        with contextlib.suppress(NameError, TypeError, AttributeError):
            typing.get_type_hints(value)
        if inspect.isclass(value):
            inspect_definitions(value, seen)


def test_guards_after_imports(monkeypatch):
    monkeypatch.setattr(builtins, "_", lambda x: x, raising=False)
    for name in ("mailbox", "difflib", "xml.dom.minidom"):
        importlib.import_module(name)
    seen = set()
    for item in pkgutil.walk_packages(port.__path__, port.__name__ + "."):
        inspect_definitions(importlib.import_module(item.name), seen)
    for guard in (_fast.guard, _parser._single, _parser._guard, _parser._exec_guard, _parser._xguard, arcfour._guard):
        assert guard.ready()
    names = {"objects", "operations", "render", "analyze", "text", "mappings", "offsets", "arcfour", "schedule_key"}
    answers = set()

    def count(name, func):
        def call(*args):
            made = func(*args)
            if made is not None:
                answers.add(name)
            return made

        return call

    for key in names:
        monkeypatch.setattr(_fast.library, key, count(key, getattr(_fast.library, key)))
    arcfour.Arcfour(b"hello").process(bytes(300))
    data = paragraph(4)
    high_level.extract_text(io.BytesIO(data))
    list(high_level.extract_pages(io.BytesIO(data)))
    cmapdb.CMapParser(cmapdb.FileUnicodeMap(), io.BytesIO(b"beginbfchar <01> <0041> endbfchar ")).run()
    assert answers == names


@pytest.mark.parametrize(
    "block",
    [
        b"beginbfchar <01> <0020> <01> <00A0> <02> <D83DDE03> <03> <D80041> endbfchar",
        b"beginbfrange <00> <ff> <0030> endbfrange",
        b"beginbfrange <01> <03> [<0061> <0062> <0063>] endbfrange",
        b"begincidrange <0041> <005a> 65 endcidrange",
        b"begincidchar 1 <0042> 2 <0043> endcidchar",
        b"beginbfrange <01> <02> <ffffffff> endbfrange",
        b"beginbfrange <0001> <03> <0000> endbfrange",
    ],
)
def test_map(original, block):
    actions = [("nextobject", ())]
    assert list(trace(original, "CMapParser", block, actions)) == list(trace(port, "CMapParser", block, actions))


def test_changed_mapping(monkeypatch):
    monkeypatch.setattr(
        cmapdb.FileUnicodeMap, "add_cid2unichr", lambda self, key, val: self.cid2unichr.update({key: "x"})
    )
    cmap = cmapdb.FileUnicodeMap()
    cmapdb.CMapParser(cmap, io.BytesIO(b"beginbfchar <01> <0041> endbfchar ")).run()
    assert cmap.cid2unichr == {1: "x"}


def xref(module, data):
    table = module.pdfdocument.PDFXRef()
    parser = module.pdfparser.PDFParser(io.BytesIO(data))
    failure = None
    try:
        table.load(parser)
    except Exception as error:
        failure = exception(error)
    return failure, state((table, parser), {}, set())


@pytest.mark.parametrize("eol", [b"\r", b"\n", b"\r\n"])
def test_offsets(original, eol):
    rows = [b"0 501"] + [b"%010d 00000 n " % i for i in range(500)] + [b"bad 1 n ", b"trailer", b"<< /Size 501 >>"]
    data = eol.join(rows)
    for part in (data, data[:4200], data[:-50]):
        assert xref(original, part) == xref(port, part)


def test_patched_offset(monkeypatch):
    monkeypatch.setattr(pdfdocument, "safe_int", lambda x: 7)
    parser = pdfparser.PDFParser(io.BytesIO(b"0 1\n0000000012 00000 n \ntrailer\n<< >>"))
    table = pdfdocument.PDFXRef()
    table.load(parser)
    assert table.offsets == {0: (None, 7, 7)}


def test_cipher_state(original):
    a, b = (m.arcfour.Arcfour(b"sample") for m in (original, port))
    table = b.s
    for data in (b"", b"xx", bytes(range(256)), bytes(4000), b"more"):
        assert a.process(data) == b.process(data)
        assert vars(a) == vars(b)
        assert b.s is table


def test_path_objects(original):
    from test_differential import extract

    data = pdf(b"1 1 m 8 5 l S 2 3 4 5 re f 2 2 m 1 5 6 7 8 9 c S " * 25)
    assert extract(port, data, {}, "page") == extract(original, data, {}, "page")


def test_debug_and_strict(monkeypatch, caplog):
    parser = pdfparser.PDFStreamParser(b"1 ] ")
    parser.fillbuf()
    with caplog.at_level("DEBUG", logger=psparser.log.name):
        assert parser.nextobject() == (0, 1)
    assert "nexttoken:" in caplog.text
    monkeypatch.setattr(port.settings, "STRICT", True)
    with pytest.raises(psparser.PSTypeError):
        parser.nextobject()


def test_cmap_decode_keeps_looking_up_each_character():
    cmap = cmapdb.FileCMap()
    cmap.add_code2cid("a", 1)
    cmap.add_code2cid("bc", 2)
    values = cmap.decode(b"abc")
    assert next(values) == 1
    cmap.add_code2cid("bc", 3)
    assert list(values) == [3]


def test_changed_arcfour_state(original):
    class Value(int):
        def __add__(self, other):
            return 8

    def process(module):
        cipher = module.arcfour.Arcfour(b"abc")
        cipher.s[1] = Value(123)
        return cipher.encrypt(bytes(100)), vars(cipher)

    assert process(original) == process(port)
