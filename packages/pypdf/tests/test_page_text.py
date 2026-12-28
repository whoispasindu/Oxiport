"""Compare whole-page extraction with pypdf on small, self-contained PDFs."""

from __future__ import annotations

import builtins
import importlib
import inspect
import io
import sys
import typing
from contextlib import suppress

import pytest

import oxiport_pypdf as port
from oxiport_pypdf import _fast
from oxiport_pypdf._text_extraction._text_extractor import TextExtraction


def stream(data, attrs=b""):
    return b"<<%s/Length %d>>stream\n" % (attrs, len(data)) + data + b"\nendstream"


def pdf(content):
    cmap = b"3 beginbfchar\n<0041> <05D0>\n<0042> <00660069>\n<0043> <05D1>\nendbfchar"
    objects = [
        b"<</Type/Catalog/Pages 2 0 R>>",
        b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]/Resources 5 0 R/Contents 4 0 R>>",
        stream(content),
        b"<</Font<</F 6 0 R/T 7 0 R/S 10 0 R/U 11 0 R>>/XObject<</X 9 0 R>>>>",
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>",
        b"<</Type/Font/Subtype/Type0/BaseFont/Test/Encoding/Identity-H/ToUnicode 8 0 R"
        b"/DescendantFonts[<</Type/Font/Subtype/CIDFontType2/BaseFont/Test/DW 500/W[65[450 500 650]]>>]>>",
        stream(cmap),
        stream(b"BT /F 8 Tf (form) Tj ET", b"/Type/XObject/Subtype/Form/Resources 5 0 R/BBox[0 0 50 50]"),
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/ToUnicode 8 0 R>>",
        b"<</Type/Font/Subtype/Type1/BaseFont/X/Encoding<</Differences[65/afii62760/eacute]>>>>",
    ]
    data = io.BytesIO(b"")
    data.write(b"%PDF-1.7\n")
    offsets = []
    for number, obj in enumerate(objects, 1):
        offsets.append(data.tell())
        data.write(b"%d 0 obj\n" % number + obj + b"\nendobj\n")
    start = data.tell()
    data.write(b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1))
    for pos in offsets:
        data.write(b"%010d 00000 n \n" % pos)
    data.write(b"trailer<</Root 1 0 R/Size %d>>\nstartxref\n%d\n%%%%EOF" % (len(objects) + 1, start))
    return data.getvalue()


def page(lib, content):
    return lib.PdfReader(io.BytesIO(pdf(content))).pages[0]


PROGRAMS = [
    b"BT /F 12 Tf 10 80 Td (hello) Tj 35 0 Td (world) Tj ET",
    b"BT /F 12 Tf 12 TL (a) Tj (b) ' 1 2 (c) \" T* (d) Tj ET",
    b"/F 7 Tf 80 Tz 1 Tc 5 Tw [(x y) -260 /N null true [1] (z)] TJ",
    b"/P <</MCID 0/A [true false null <</K(abc)>>]>> BDC (\\200) Tj EMC",
    b"/F 10 Tf (a) Tj 0 -10 TD /F 5 Tf (b) Tj T* (c) Tj",
    b"/F 10 Tf (a) Tj 0 8 Td 0 -8 Td (b) Tj 22 0 Td (c) Tj",
    b"q /F 10 Tf (a) Tj q /T 6 Tf 50 Tz 2 Tc 4 Tw 7 TL 0 1 -1 0 10 20 cm <0041> Tj Q (z) Tj Q Q",
    b"/T 10 Tf <0041004300420020004400410042> Tj <0043> Tj /Name Tj",
    b"/T 10 Tf 3 Tc 10 Tw <D83DDE000020> Tj 22 0 Td <0042> Tj",
    b"/S 12 Tf (ABC) Tj /F 12 Tf (ABC) Tj",
    b"/U 12 Tf (CAB) Tj 80 0 Td [(A) 20 (B)] TJ",
    b"/F 10 Tf (x) Tj /Missing /Size Tf (z) Tj Tf (a) Tj",
    b"1 0 0 1 0 cm 4 3 Tm /Name Tj Tj TD (x) Tj 12 0 Td (y) Tj",
    b"0 1 -1 0 0 0 Tm (a) Tj 1 0 0 1 0 0 Tm (b) Tj",
    b"(a) Tj /X Do (b) Tj /X Do /Missing Do Do 1 2",
    b"/X Do /T 12 Tf <D800> Tj",
    b"/F (12) Tf (x) Tj (1) 0 0 1 0 0 Tm (y) Tj",
    b"%comment\r\n/F 12 Tf (a) Tj /A#20B gs (b) Tj",
    b"/F 12 Tf (a) Tj /P <</A 1/A 2>> BDC (b) Tj",
    b"BT /F 12 Tf 0 0 Td (z) Tj /F 0 Tf [(a) 0 (b)] TJ",
]


@pytest.mark.parametrize("program", PROGRAMS)
@pytest.mark.parametrize("angles", [(0, 90, 180, 270), (90, 180)])
def test_extract(original, program, angles):
    assert page(port, program).extract_text(angles) == page(original, program).extract_text(angles)


def test_long_text_with_visitor(original):
    program = b"BT /U 9 Tf 9 TL " + b"(CAB) Tj 60 0 Td (B) Tj -60 -12 Td " * 30 + b"ET"
    seen = {port: [], original: []}
    texts = [
        page(lib, program).extract_text(visitor_text=lambda text, *_, out=out: out.append(text))
        for lib, out in seen.items()
    ]
    assert texts[0] == texts[1]
    assert seen[port] == seen[original]


class Count:
    def __init__(self):
        self.library = _fast.library
        self.answers = []

    def extract_page(self, *args):
        result = self.library.extract_page(*args)
        self.answers.append(result)
        return result

    def __getattr__(self, name):
        return getattr(self.library, name)


def test_ordinary_pages_use_rust(monkeypatch):
    monkeypatch.setattr(builtins, "_", 42, raising=False)
    importlib.import_module("fractions")
    for name, module in list(sys.modules.items()):
        if module is None or not name.startswith("oxiport_pypdf"):
            continue
        for obj in list(vars(module).values()):
            if not (inspect.isclass(obj) or inspect.isfunction(obj)) or obj.__module__ != name:
                continue
            for item in [obj, *(vars(obj).values() if inspect.isclass(obj) else ())]:
                if callable(item):
                    _ = item.__doc__
                    with suppress(Exception):
                        typing.get_type_hints(item)
    assert _fast.library.read_object(io.BytesIO(b"[1 2]"), None, None, None, False) is not None
    assert _fast.library.parse_bfchar(b"01 0020 02 0041", {}, [])
    counter = Count()
    monkeypatch.setattr(_fast, "library", counter)
    for program in PROGRAMS[:14]:
        counter.answers.clear()
        result = page(port, program).extract_text()
        assert counter.answers and counter.answers[-1] == result, program


def test_replaced_handler(monkeypatch):
    def show(self, operands):
        self.text += "changed"
        return 0.0

    monkeypatch.setattr(TextExtraction, "_handle_tj_operation", show)
    assert page(port, b"(abc) Tj").extract_text() == "changed"


def test_form_before_fallback(monkeypatch):
    calls = []

    def form(**kw):
        calls.append(kw["operands"][0])
        return "form"

    instance = page(port, b"/X Do /Y Do /T 9 Tf <D800> Tj /Z Do")
    monkeypatch.setattr(instance, "_extract_text__xform", form)
    assert instance.extract_text() == "form\nform\ud800\nform"
    assert calls == ["/X", "/Y", "/Z"]
    assert all(type(n) is port.generic.NameObject for n in calls)


def test_form_memory_error(monkeypatch):
    def form(**kw):
        raise MemoryError

    instance = page(port, b"/X Do")
    monkeypatch.setattr(instance, "_extract_text__xform", form)
    with pytest.raises(MemoryError):
        instance.extract_text()


def test_visitors(original, monkeypatch):
    counter = Count()
    monkeypatch.setattr(_fast, "library", counter)

    def run(lib):
        calls = []

        def visitor(name):
            def record(*args):
                calls.append((name, tuple(repr(v) if not isinstance(v, dict) else tuple(v) for v in args)))

            return record

        result = page(lib, PROGRAMS[1] + b" /X Do").extract_text(
            visitor_text=visitor("text"),
            visitor_operand_before=visitor("before"),
            visitor_operand_after=visitor("after"),
        )
        return result, calls

    assert run(port) == run(original)
    assert not counter.answers


def test_existing_stream_still_parses(monkeypatch):
    instance = page(port, b"BT (source) Tj ET")
    contents = port.generic.ContentStream(instance["/Contents"], instance.pdf, "bytes")
    instance[port.generic.NameObject("/Contents")] = contents
    counter = Count()
    monkeypatch.setattr(_fast, "library", counter)
    assert instance.extract_text() == "source"
    assert contents._operations and not counter.answers


def test_replaced_stream_factory(monkeypatch):
    def replacement(obj, pdf, content_key, *, has_visitor):
        return None

    monkeypatch.setattr(port._text_extraction, "_get_content_stream_for_text", replacement)
    assert page(port, b"(source) Tj").extract_text() == ""
