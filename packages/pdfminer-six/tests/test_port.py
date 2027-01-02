"""Rendering checks that need only the wheel."""

from __future__ import annotations

import copy
import io
import pickle
from types import SimpleNamespace

import pytest
from pdfwriter import paragraph, pdf

import oxiport_pdfminer as port
from oxiport_pdfminer import _fast, converter, layout, pdffont, pdfinterp, psparser, utils
from oxiport_pdfminer.high_level import extract_pages, extract_text


def test_version():
    assert port.__version__ == "20260107"
    assert port.__oxiport_version__ == "0.1.0"


def test_rust_answers(monkeypatch):
    calls = []

    def listen(name):
        function = getattr(_fast.library, name)

        def count(*args):
            result = function(*args)
            calls.append((name, result is not None))
            return result

        monkeypatch.setattr(_fast.library, name, count)

    for name in ("render", "analyze", "text"):
        listen(name)
    for data in (paragraph(3), pdf(b"BT /F1 12 Tf 60 100 Td <00410042> Tj ET", vertical=True)):
        extract_text(io.BytesIO(data))
        list(extract_pages(io.BytesIO(data)))
    assert calls.count(("render", True)) == 8
    assert calls.count(("text", True)) == 2
    assert calls.count(("analyze", True)) == 2


def device(out, params=None, cls=converter.TextConverter, **kw):
    rs = pdfinterp.PDFResourceManager()
    dev = (
        cls(rs, laparams=params, **kw)
        if issubclass(cls, converter.PDFPageAggregator)
        else cls(rs, out, laparams=params, **kw)
    )
    ts = pdfinterp.PDFTextState()
    ts.font = pdffont.PDFType1Font(rs, {"BaseFont": psparser.LIT("Helvetica")})
    ts.fontsize = 12
    ts.matrix = (1, 0, 0, 1, 12, 30)
    state = pdfinterp.PDFGraphicState()
    dev.set_ctm((1, 0, 0, 1, 0, 0))
    dev.begin_page(SimpleNamespace(mediabox=(0, 0, 100, 100)), dev.ctm)
    return dev, ts, state


class Writer:
    mode = "w"

    def __init__(self):
        self.pieces = []

    def write(self, value):
        self.pieces.append(value)


def test_write_and_inspect():
    out = Writer()
    dev, ts, gs = device(out, layout.LAParams(), showpageno=True)
    dev.render_string(ts, [b"A", -600, b"B"], gs.ncs, gs)
    dev.end_page(None)
    assert out.pieces == ["Page 1\n", "A", " ", "B", "\n", "\n", "\f"]
    page = vars(dev)["cur_item"]
    box = next(iter(page))
    assert box is page.groups[0]
    assert box.get_text() == "A B\n"
    assert next(iter(next(iter(box)))).graphicstate is gs
    assert type(page._objs) is list
    for clone in (copy.deepcopy(page), pickle.loads(pickle.dumps(page))):
        assert clone.groups[0] is clone._objs[0]
        assert clone.groups[0].get_text() == box.get_text()


def test_early_inspection():
    dev, ts, gs = device(io.StringIO())
    dev.render_string(ts, [b"A"], gs.ncs, gs)
    chars = dev.cur_item._objs
    assert chars[0].get_text() == "A"
    dev.render_string(ts, [b"B"], gs.ncs, gs)
    dev.end_page(None)
    assert chars is dev.cur_item._objs
    assert dev.outfp.getvalue() == "AB\f"


def test_changed_font_tables():
    dev, ts, gs = device(io.StringIO())
    ts.font.widths = {65: 1000}
    ts.font.cid2unicode = {65: "A"}
    for i in range(3):
        dev.render_string(ts, [b"A"], gs.ncs, gs)
        ts.font.widths[65] = 2000
        ts.font.cid2unicode[65] = "B"
        if i == 1:
            ts.font.cid2unicode = {65: "C"}
            ts.font.widths = {65: 500}
    dev.end_page(None)
    assert dev.outfp.getvalue() == "ABC\f"
    assert [c.adv for c in dev.cur_item] == [12, 24, 6]


@pytest.mark.parametrize(
    "cls,key",
    [
        (layout.LTChar, "__init__"),
        (layout.LTTextLineHorizontal, "add"),
        (layout.LTPage, "group_textlines"),
        (utils, "translate_matrix"),
        (pdffont.PDFFont, "char_width"),
        (converter.TextConverter, "write_text"),
        (converter.PDFLayoutAnalyzer, "render_char"),
    ],
)
def test_patched(monkeypatch, cls, key):
    calls = []
    orig = getattr(cls, key)

    def changed(*args, **kwargs):
        calls.append(1)
        return orig(*args, **kwargs)

    monkeypatch.setattr(cls, key, changed)
    assert extract_text(io.BytesIO(paragraph())) == "Hello world\n\n\f"
    assert calls


def test_delegates_to_subclasses():
    class Device(converter.TextConverter):
        def render_char(self, *args):
            return 7

    dev, ts, gs = device(io.StringIO(), cls=Device)
    dev.render_string(ts, [b"ABC"], gs.ncs, gs)
    assert len(dev.cur_item) == 0
    assert ts.linematrix == (21, 0)


def test_lone_surrogate_and_undefined(caplog):
    dev, ts, gs = device(io.StringIO())
    ts.font.cid2unicode = {65: "\ud800"}
    with caplog.at_level("DEBUG", logger=converter.log.name):
        dev.render_string(ts, [b"ABB"], gs.ncs, gs)
    dev.end_page(None)
    assert dev.outfp.getvalue() == "\ud800(cid:66)(cid:66)\f"
    assert caplog.text.count("undefined:") == 2


def test_unmodified_subclass_and_shared_references(monkeypatch):
    class Device(converter.PDFPageAggregator):
        pass

    answer = _fast.library.render
    calls = []

    def counted(*args):
        made = answer(*args)
        calls.append(made is not None)
        return made

    monkeypatch.setattr(_fast.library, "render", counted)
    dev, ts, gs = device(None, layout.LAParams(), cls=Device)
    dev.render_string(ts, [b"Test"], gs.ncs, gs)
    assert calls == [True]
    first, second, *_ = dev.cur_item
    assert first.graphicstate is second.graphicstate is gs
    assert first.ncs is gs.ncs
    assert first.size is first.height
    assert first.x0 is first.bbox[0]
    assert type(first.matrix[4]) is int
    assert type(second.matrix[4]) is float
    dev.end_page(None)
    assert dev.result is dev.cur_item
    assert first is dev.result._objs[0]._objs[0]._objs[0]


def test_imagewriter():
    images = []
    writer = SimpleNamespace(export_image=images.append)
    dev, ts, gs = device(io.StringIO(), layout.LAParams(all_texts=True), imagewriter=writer)
    dev.begin_figure("Im", (0, 0, 10, 10), dev.ctm)
    dev.render_string(ts, [b"A"], gs.ncs, gs)
    dev.render_image("Im", port.pdftypes.PDFStream({"W": 1, "H": 1}, b"x"))
    dev.end_figure("Im")
    dev.end_page(None)
    assert dev.outfp.getvalue() == "A\n\n\f"
    assert images == [dev.cur_item._objs[0]._objs[-1]]


def test_annotations_and_docstrings(monkeypatch):
    assert _fast.guard.ready()
    vars(layout.LTTextLine)
    getattr(layout.LTPage, "__annotations__", None)
    monkeypatch.setattr(layout.LTChar, "__doc__", "Updated help")
    assert _fast.guard.ready()
    monkeypatch.setattr(layout, "INF", 1)
    assert not _fast.guard.ready()


def test_long_render():
    data = paragraph(1, b"ABC " * 2048)
    assert extract_text(io.BytesIO(data)) == "ABC " * 2048 + "\n\n\f"


def test_decline_after_part_of_string():
    dev, ts, gs = device(io.StringIO())
    ts.font.widths = {65: 1000, 66: 750}
    dev.render_string(ts, [b"A"], gs.ncs, gs)
    with pytest.raises(OverflowError):
        dev.render_string(ts, [b"B", 10**500], gs.ncs, gs)
    assert [c.get_text() for c in dev.cur_item] == ["A", "B"]
    assert ts.linematrix == (12.0, 0)
