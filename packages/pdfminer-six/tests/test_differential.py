"""Compare public results, object graphs, errors, and side effects."""

from __future__ import annotations

import io
from types import SimpleNamespace

import pytest
from pdfwriter import paragraph, pdf

import oxiport_pdfminer as port
import oxiport_pdfminer.high_level


def snapshot(value, seen=None):
    """Record attribute order and repeated references without process-specific IDs."""
    if seen is None:
        seen = {}
    name = type(value).__name__
    if isinstance(value, float):
        return name, value.hex()
    if value is None or isinstance(value, (int, str, bytes)):
        return name, value
    if isinstance(value, tuple):
        return name, tuple(snapshot(v, seen) for v in value)
    if id(value) in seen:
        return "ref", seen[id(value)]
    seen[id(value)] = len(seen)
    if isinstance(value, list):
        return name, tuple(snapshot(v, seen) for v in value)
    if hasattr(value, "bbox") and name.startswith("LT"):
        assert all(a is b for a, b in zip(value.bbox, (value.x0, value.y0, value.x1, value.y1)))
    if name == "LTChar":
        assert value.size is value.width or value.size is value.height
    attrs = value if isinstance(value, dict) else vars(value)
    return name, tuple((snapshot(k, seen), snapshot(v, seen)) for k, v in attrs.items())


def exception(error):
    if error is None:
        return None
    return (
        type(error).__name__,
        str(error),
        exception(error.__cause__),
        exception(error.__context__),
        error.__suppress_context__,
    )


def extract(module, data, options, mode):
    fp = io.BytesIO(data)
    out = io.BytesIO()
    try:
        params = None if options is None else module.layout.LAParams(**options)
        if mode == "text":
            result = module.high_level.extract_text(fp, laparams=params)
        elif mode == "page":
            result = list(module.high_level.extract_pages(fp, laparams=params))
        else:
            result = module.high_level.extract_text_to_fp(
                fp, out, laparams=params, output_type=mode.removeprefix("fp-")
            )
    except Exception as error:
        state = exception(error)
    else:
        state = snapshot(result)
    return state, fp.tell(), fp.closed, out.getvalue()


def render(module, seq, matrix=(1, 0, 0, 1, 10, 20), changes=None, setup=None):
    rs = module.pdfinterp.PDFResourceManager()
    ts = module.pdfinterp.PDFTextState()
    ts.font = module.pdffont.PDFType1Font(rs, {"BaseFont": module.psparser.LIT("Helvetica")})
    ts.fontsize = 12
    ts.matrix = matrix
    vars(ts).update(changes or {})
    gs = module.pdfinterp.PDFGraphicState()
    dev = module.converter.PDFPageAggregator(rs, laparams=module.layout.LAParams())
    dev.set_ctm((1, 0, 0, 1, 0, 0))
    page = SimpleNamespace(mediabox=(0, 0, 600, 800))
    dev.begin_page(page, dev.ctm)
    if setup:
        setup(dev, ts)
    failure = None
    try:
        dev.render_string(ts, seq, gs.ncs, gs)
        dev.end_page(page)
    except Exception as error:
        failure = exception(error)
    return snapshot((seq, ts.linematrix, dev.cur_item, gs)), failure


@pytest.mark.parametrize("mode", ["text", "page", "fp-text", "xml", "html", "hocr"])
@pytest.mark.parametrize("options", [None, {"boxes_flow": None}, {"detect_vertical": True, "all_texts": True}])
def test_pdf(original, mode, options):
    for data in (
        paragraph(4),
        pdf(b"BT /F1 10 Tf 50 180 Td [(Look) -260 (here)] TJ ET", figure=True, depth=1),
        pdf(b"BT /F1 12 Tf 120 680 Td <00414e2d0042> Tj ET", vertical=True),
        pdf(b"BT /F1 10 Tf 1 .25 -.1 1 -100 500 Tm (ab) Tj ET"),
        pdf(b"BT /F1 9 Tf 10 10 Td (   ) Tj ET"),
        b"invalid",
        paragraph()[:160],
    ):
        assert extract(original, data, options, mode) == extract(port, data, options, mode)


@pytest.mark.parametrize("matrix", [(1, 0, 0, 1, 0, 0), (0, 1, -1, 0, 14.0, 27.0), (1.1, -0.14, 0.3, 0.95, 15, 42)])
@pytest.mark.parametrize("size", [0, 10, 13.75, -5])
def test_text_state(original, matrix, size):
    seq = [b"Go", 8, b" now", -20.0, b"!"]
    changes = {"fontsize": size, "rise": 2, "wordspace": 1, "charspace": 0.25}
    assert render(original, seq, matrix, changes) == render(port, seq, matrix, changes)
