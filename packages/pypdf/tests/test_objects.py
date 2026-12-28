"""Compare PDF object graphs, stream state and parsing limits."""

from __future__ import annotations

import io
from types import SimpleNamespace

import pytest

import oxiport_pypdf as port
from oxiport_pypdf import _fast
from oxiport_pypdf.generic import _data_structures as ds


def snapshot(value, pdf):
    name = type(value).__name__
    if name == "IndirectObject":
        assert value.pdf is pdf
        return name, value.idnum, value.generation, tuple(vars(value))
    attrs = [(k, snapshot(v, pdf)) for k, v in vars(value).items()] if hasattr(value, "__dict__") else []
    if isinstance(value, dict):
        body = [(snapshot(k, pdf), snapshot(v, pdf)) for k, v in dict.items(value)]
    elif isinstance(value, list):
        body = [snapshot(v, pdf) for v in value]
    elif isinstance(value, float):
        body = value.hex()
    elif isinstance(value, (str, bytes, int, type(None))):
        body = value
    else:
        body = None
    return name, attrs, body


def error(e):
    if e is None:
        return None
    return type(e).__name__, str(e).replace("oxiport_", ""), error(e.__cause__), error(e.__context__)


def read(lib, raw, strict=False, limit=None, encoding=None):
    data = lib.generic._data_structures
    pdf = SimpleNamespace(strict=strict)
    stream = io.BytesIO(b"prefix" + raw)
    stream.seek(6)
    budget = data.StreamParsingBudget(limit) if limit is not None else None
    try:
        obj = data.read_object(stream, pdf, encoding, parsing_budget=budget)
    except Exception as exc:
        result = error(exc)
    else:
        result = snapshot(obj, pdf)
    return result, stream.tell(), budget and budget.remaining_budget


CASES = [
    b"[]end",
    b"<<>>/After",
    b"<</A null/B true/C false/D [1 2 -3.5 +.3 5. -0.0]/E [<</A(a)>>]>>next",
    b"<</Ref 12 0 R/Array[+1 0 R -5 3 R 9 12 R]>>",
    b"[1 0 Rx]end",
    b"[1 0 R]",
    b"[1234567890123456 0 R]",
    b"[<FEFF0041><0001><FFFE4200><efbbbf61><41f><81> (\\101\\n\\(b\\)\\\\)]",
    b"<</A#20B 2/Name#23 /Z#20>>",
    b"<</A /name/B [1 %comment\n 2]>>",
    b"<</A 1/A 2>>",
    b"<<1 2>>",
    b"[1 2 [3 4",
    b"[<</K (a)>>stream\nabc\nendstream]",
    b"<</Length 3>>stream\r\nabc\nendstream tail",
    b"<</Length 4>>stream\nabc\nendstream tail",
    b"<< /A [null (unfinished",
    b"[true falsX 1.2.3 4-5]",
    b"[1 (a\\q) /Bad\xff]",
    b"[<GG>]",
    b"[" * 24 + b"null" + b"]" * 24,
    b"[(" + b"a" * 5000 + b") /K]",
    b"<</A [" + b"1 2 3 4 " * 1300 + b"]>>",
    b"[1 /" + b"A" * 4200 + b"]",
    b"[" + b"9" * 500 + b"]",
]


@pytest.mark.parametrize("raw", CASES)
@pytest.mark.parametrize(
    ("strict", "limit", "encoding"), [(False, None, None), (True, 100000, "bytes"), (False, 3, None)]
)
def test_objects(original, raw, strict, limit, encoding):
    assert read(port, raw, strict, limit, encoding) == read(original, raw, strict, limit, encoding)


def test_commit_only_after_complete_parse():
    pdf = SimpleNamespace(strict=False)
    stream = io.BytesIO(b"[<</X 12 0 R>> true null 3.25] tail")
    budget = ds.StreamParsingBudget(6)
    with stream.getbuffer():
        result = _fast.library.read_object(stream, pdf, None, budget, False)
    assert type(result) is ds.ArrayObject and type(result[0]) is ds.DictionaryObject
    assert result[0].raw_get("/X").pdf is pdf
    assert stream.read() == b" tail"
    assert budget.remaining_budget == 0
    for data in [b"[1 2 <</A 2/A 3>>]", b"[null]", b"[<</A 1>>stream]", b"[" * 40 + b"]" * 40]:
        stream = io.BytesIO(data)
        budget = ds.StreamParsingBudget(0 if data == b"[null]" else 1000)
        before = budget.remaining_budget
        assert _fast.library.read_object(stream, pdf, None, budget, False) is None
        assert (stream.tell(), budget.remaining_budget) == (0, before)


def test_no_nested_retries(monkeypatch):
    real = _fast.library
    calls = []

    class Proxy:
        def read_object(self, *args):
            calls.append(args[0].tell())
            return real.read_object(*args)

        def __getattr__(self, key):
            return getattr(real, key)

    monkeypatch.setattr(_fast, "library", Proxy())
    read(port, b"<</A [" + b"[" * 100 + b"1" + b"]" * 100 + b"]>>")
    assert calls == [8]


def test_replaced_name_reader(monkeypatch):
    def name(stream, pdf):
        stream.read(2)
        return ds.NameObject("/Replaced")

    monkeypatch.setattr(ds.NameObject, "read_from_stream", staticmethod(name))
    result = ds.read_object(io.BytesIO(b"[/A]"), None)
    assert result == ["/Replaced"]


@pytest.mark.parametrize(
    "header",
    [b"1 0 obj\n[", b"00001 03 obj\r\n<<", b"1  0 obj ", b"%abc\n2 3 obj/", b"7 0 obj", b"4 0 objx", b"0 0 obj\0\0/"],
)
def test_headers(original, header):
    def run(lib):
        reader = lib.PdfReader.__new__(lib.PdfReader)
        reader.strict = True
        stream = io.BytesIO(header)
        try:
            result = reader.read_object_header(stream)
        except Exception as exc:
            result = error(exc)
        return result, stream.tell()

    assert run(original) == run(port)


def test_escaped_keys_and_wrapped_reference():
    pdf = SimpleNamespace(strict=True)
    stream = io.BytesIO(b"/A#20B 12 0 R/F /Roboto#20Mono>>next")
    result = _fast.library.read_object(stream, pdf, None, None, True)
    assert list(result) == ["/A B", "/F"]
    assert result["/A B"].pdf is pdf
    assert result["/F"] == "/Roboto Mono"
    assert stream.read() == b"next"
