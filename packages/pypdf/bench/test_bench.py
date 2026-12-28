"""Time the same generated PDFs and streams in the port and the original library."""

from __future__ import annotations

import base64
import importlib
import io
import random

import pytest

import oxiport_pypdf as port

original = pytest.importorskip("pypdf")
LINE = b"[(The quick)-350(brown fox jumps)-350(over the lazy dog)]TJ T*\n"
TEXT = b"".join(random.Random(7).choices([b"BT ", b"ET ", b"0.5 ", b"12 ", b"(word) Tj ", b"/F1 "], k=20_000))


@pytest.fixture(params=["original", "port"])
def module(request):
    package = port if request.param == "port" else original
    for name in ("filters", "_cmap", "_codecs._codecs", "_codecs._predictors"):
        importlib.import_module(f"{package.__name__}.{name}")
    return package


def document(objects):
    """Join numbered objects into a PDF file. The first one is the catalog."""
    out, places = bytearray(b"%PDF-1.7\n"), []
    for number, body in enumerate(objects, 1):
        places.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    start = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    out += b"".join(b"%010d 00000 n \n" % place for place in places)
    return bytes(out + b"trailer\n<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % (len(objects) + 1, start))


def page_file(content, extra=0):
    font = b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>"
    page = (
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>/Annots 6 0 R>>"
    )
    stream = b"<</Length %d>>\nstream\n%s\nendstream" % (len(content), content)
    note = b"<</Type/Annot/Subtype/Link/Rect[72 700.5 210 712]/Border[0 0 0]/P 3 0 R/A<</S/URI/URI(https://example.com/%d)>>>>"
    notes = [note % number for number in range(extra)]
    links = b"[" + b" ".join(b"%d 0 R" % (7 + number) for number in range(extra)) + b"]"
    pages = b"<</Type/Pages/Kids[3 0 R]/Count 1>>"
    return document([b"<</Type/Catalog/Pages 2 0 R>>", pages, page, stream, font, links, *notes])


def lines(count):
    return b"BT /F1 11 Tf 13 TL 72 740 Td\n" + LINE * count + b"ET"


@pytest.mark.parametrize("rows", [1, 50, 500])
def test_text(module, benchmark, rows):
    page = module.PdfReader(io.BytesIO(page_file(lines(rows)))).pages[0]
    assert page.extract_text().count("brown fox") == rows
    benchmark(page.extract_text)


@pytest.mark.parametrize("kind", ["visitor", "layout"])
def test_text_in_python(module, benchmark, kind):
    page = module.PdfReader(io.BytesIO(page_file(lines(50)))).pages[0]
    options = {"visitor_text": lambda *_: None} if kind == "visitor" else {"extraction_mode": "layout"}
    benchmark(lambda: page.extract_text(**options))


@pytest.mark.parametrize("extra", [0, 2000])
def test_open(module, benchmark, extra):
    data = page_file(lines(1), extra)

    def read():
        reader = module.PdfReader(io.BytesIO(data))
        return [reader.get_object(number) for number in range(1, extra + 7)]

    benchmark(read)


@pytest.mark.parametrize("extra", [0, 2000])
def test_copy(module, benchmark, extra):
    data = page_file(lines(1), extra)

    def copy():
        out = io.BytesIO()
        module.PdfWriter(clone_from=io.BytesIO(data)).write(out)
        return out.getvalue()

    benchmark(copy)


def test_operations(module, benchmark):
    source = module.generic.DecodedStreamObject()
    source.set_data(TEXT)
    benchmark(lambda: module.generic.ContentStream(source, None).operations)


@pytest.mark.parametrize("size", [100_000])
@pytest.mark.parametrize("name", ["lzw", "ascii85", "ascii_hex", "run_length", "png", "tiff"])
def test_filter(module, benchmark, name, size):
    raw = (TEXT * 2)[:size]
    filters, predictor = module.filters, module._codecs._predictors.Predictor
    key, number = module.generic.NameObject, module.generic.NumberObject
    tiff = predictor({key("/Predictor"): number(2), key("/Columns"): number(100)})
    rows = b"".join(bytes([1 + at // 100 % 4]) + raw[at : at + 100] for at in range(0, size, 100))
    runs = b"".join(b"\x09" + raw[at : at + 10] for at in range(0, size, 10)) + b"\x80"
    lzw = original._codecs._codecs.LzwCodec().encode(raw) if name == "lzw" else b""
    a85, digits = base64.a85encode(raw) + b"~>", raw.hex().encode() + b">"
    calls = {
        "lzw": lambda: filters.LZWDecode.decode(lzw),
        "ascii85": lambda: filters.ASCII85Decode.decode(a85),
        "ascii_hex": lambda: filters.ASCIIHexDecode.decode(digits),
        "run_length": lambda: filters.RunLengthDecode.decode(runs),
        "png": lambda: predictor._decode_png_prediction(rows, 100, 101),
        "tiff": lambda: tiff.decode(raw),
    }
    assert len(calls[name]()) == size
    benchmark(calls[name])


@pytest.mark.parametrize("size", [1, 5000])
def test_character_range(module, benchmark, size):
    line = b"0000 %04X 0000" % (size - 1)
    benchmark(lambda: module._cmap.parse_bfrange(line, {}, [], None))


@pytest.mark.parametrize("raw", [b"[]", b"[0 0 %x\n612 792]"], ids=["empty", "comment"])
def test_small_array(module, benchmark, raw):
    read = module.generic._data_structures.read_object
    benchmark(lambda: read(io.BytesIO(raw), None))
