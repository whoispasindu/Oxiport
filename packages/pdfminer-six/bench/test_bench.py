"""Measure end-to-end extraction and the work after parsing separately."""

from __future__ import annotations

import importlib
import io
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

import oxiport_pdfminer as port
import oxiport_pdfminer.high_level

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests"))
from pdfwriter import paragraph, pdf

LINE = b"The quick brown fox jumps over the lazy dog. Read this line again."


@pytest.fixture(scope="session")
def original():
    package = pytest.importorskip("pdfminer")
    importlib.import_module("pdfminer.high_level")
    return package


def workloads(module, rows):
    data = paragraph(rows, LINE)
    manager = module.pdfinterp.PDFResourceManager()
    page = SimpleNamespace(mediabox=(0, 0, 612, 792))
    params = module.layout.LAParams()
    gs = module.pdfinterp.PDFGraphicState()
    state = module.pdfinterp.PDFTextState()
    state.font = module.pdffont.PDFType1Font(manager, {"BaseFont": module.psparser.LIT("Helvetica")})
    state.fontsize = 11

    def parse():
        rs = module.pdfinterp.PDFResourceManager()
        interpreter = module.pdfinterp.PDFPageInterpreter(rs, module.pdfdevice.PDFDevice(rs))
        interpreter.process_page(next(module.pdfpage.PDFPage.get_pages(io.BytesIO(data))))

    def render(text=False, finish=True):
        if text:
            dev = module.converter.TextConverter(manager, io.StringIO(), laparams=params)
        else:
            dev = module.converter.PDFPageAggregator(manager, laparams=params)
        dev.set_ctm((1, 0, 0, 1, 0, 0))
        dev.begin_page(page, dev.ctm)
        for i in range(rows):
            state.matrix = (1, 0, 0, 1, 30, 760 - 14 * i)
            state.linematrix = (0, 0)
            dev.render_string(state, [LINE], gs.ncs, gs)
        if finish:
            dev.end_page(page)
        return dev

    raw = render(finish=False).cur_item

    def layout():
        p = module.layout.LTPage(1, raw.bbox)
        p._objs = raw._objs
        p.analyze(params)
        return p

    return _calls(module, data, parse, render, layout)


def _calls(module, data, parse, render, layout):
    return {
        "parse": parse,
        "render_text": lambda: render(True, False),
        "render_pages": lambda: render(False, False),
        "layout": layout,
        "text_after_parsing": lambda: render(True),
        "pages_after_parsing": render,
        "extract_text": lambda: module.high_level.extract_text(io.BytesIO(data)),
        "extract_pages": lambda: list(module.high_level.extract_pages(io.BytesIO(data))),
    }


@pytest.mark.parametrize("implementation", ["original", "port"])
@pytest.mark.parametrize("rows", [1, 12, 50])
@pytest.mark.parametrize(
    "name",
    [
        "parse",
        "render_text",
        "render_pages",
        "layout",
        "text_after_parsing",
        "pages_after_parsing",
        "extract_text",
        "extract_pages",
    ],
)
def test_bench(benchmark, original, implementation, rows, name):
    functions = workloads(port if implementation == "port" else original, rows)
    benchmark(functions[name])


@pytest.mark.parametrize("implementation", ["original", "port"])
@pytest.mark.parametrize("count", [8, 500, 5000])
def test_open(benchmark, original, implementation, count):
    module = port if implementation == "port" else original
    data = pdf(b"", extra=count - 8)

    def open_pdf():
        return module.pdfdocument.PDFDocument(module.pdfparser.PDFParser(io.BytesIO(data)))

    benchmark(open_pdf)


@pytest.mark.parametrize("implementation", ["original", "port"])
@pytest.mark.parametrize("count", [10, 100, 10000])
def test_paths(benchmark, original, implementation, count):
    module = port if implementation == "port" else original
    data = pdf(b"0 0 m 10 10 l S 100 100 30 40 re f\n" * (count // 2))
    benchmark(lambda: list(module.high_level.extract_pages(io.BytesIO(data))))


@pytest.mark.parametrize("implementation", ["original", "port"])
@pytest.mark.parametrize("count", [10, 250, 5000])
def test_to_unicode(benchmark, original, implementation, count):
    module = port if implementation == "port" else original
    entries = b"".join(b"<%04x> <%04x>\n" % (i, i + 32) for i in range(count))
    data = b"beginbfchar\n" + entries + b"endbfchar\n"

    def load():
        table = module.cmapdb.FileUnicodeMap()
        module.cmapdb.CMapParser(table, io.BytesIO(data)).run()
        return table

    benchmark(load)
