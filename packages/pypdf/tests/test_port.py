"""Tests of the port alone, without the original library installed."""

from __future__ import annotations

import base64
import io
import re
from pathlib import Path

import pytest

import oxiport_pypdf as port
from oxiport_pypdf import _fast, _utils, filters
from oxiport_pypdf._codecs import _codecs, _predictors
from oxiport_pypdf.errors import LimitReachedError, PdfReadError, PdfStreamError
from oxiport_pypdf.generic import (
    NumberObject,
)
from oxiport_pypdf.generic import _utils as generic_utils

PYPROJECT = Path(__file__).resolve().parents[1] / "pyproject.toml"


class BytesSubclass(bytes):
    pass


class BytesIOSubclass(io.BytesIO):
    pass


class LzwDecoderSubclass(filters.LZWDecode.Decoder):
    pass


def _project_version() -> str:
    text = PYPROJECT.read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    assert match is not None
    return match.group(1)


def test_metadata_attributes() -> None:
    """Checks original and port version attributes."""
    assert port.__version__ == "7.4.2"
    assert port.__oxiport_version__ == _project_version()


def test_rust_handles_ordinary_filters() -> None:
    """Checks that every filter fast path accepts ordinary bytes inputs."""
    codec = _codecs.LzwCodec()
    lzw_data = codec.encode(b"Hello, World! " * 20)
    assert _fast.library.lzw_decode(lzw_data, 75_000_000) == b"Hello, World! " * 20
    assert filters.LZWDecode.decode(lzw_data) == b"Hello, World! " * 20
    assert _fast.library.run_length_decode(b"\x02ABC\xfeZ\x80", 1024) == b"ABCZZZ"
    a85 = base64.a85encode(b"Hello, ASCII85!\x00\x00\x00\x00", adobe=True)
    assert _fast.library.ascii85_decode(a85, 1024) == b"Hello, ASCII85!\x00\x00\x00\x00"

    png_raw = b"\x01\x0a\x14\x1e\x1e\x1e\x1e\x02\x01\x01\x01\x01\x01\x01"
    png_expected = b"\x0a\x14\x1e\x28\x32\x3c\x0b\x15\x1f\x29\x33\x3d"
    assert _fast.library.png_decode(png_raw, 2, 7) == png_expected
    assert _fast.library.png_decode(png_raw, NumberObject(2), 7) == png_expected

    tiff_raw = b"\x0a\x14\x1e\x1e\x1e\x1e\x0b\x15\x1f\x1e\x1e\x1e"
    assert _fast.library.tiff_decode(tiff_raw, 2, 6) == png_expected
    assert _fast.library.tiff_decode(tiff_raw, NumberObject(2), 6) == png_expected


def test_lzw_codec_populates_internal_state() -> None:
    """Checks direct LzwCodec.decode runs Python and populates internal attributes."""
    codec = _codecs.LzwCodec()
    encoded = codec.encode(b"Hello, World!")
    assert codec.decode(encoded) == b"Hello, World!"
    assert codec._byte_pointer > 0
    assert codec._table_index > 258
    assert len(codec.decoding_table) == 4096


def test_rust_handles_ordinary_scanners_and_text_helpers() -> None:
    """Checks stream scanners, content parser and text helpers accept ordinary inputs."""
    s = io.BytesIO(b"(hello (nested) \\101\\n)tail")
    assert _fast.library.read_string_from_stream(s) == b"hello (nested) A\n"
    assert s.read() == b"tail"

    s = io.BytesIO(b"% comment\nrest")
    assert _fast.library.skip_over_comment(s) is True
    assert s.read() == b"rest"

    s = io.BytesIO(b"% c1\n \t% c2\r\n42")
    assert _fast.library.skip_over_comments(s, None) is True
    assert s.read() == b"42"

    ops: list[tuple[list[object], bytes]] = []
    res = _fast.library.parse_content_stream(b"BT /F1 12 Tf [(Hi) -10 <41>] TJ ET", 0, [], ops, 100, ("bytes", None))
    assert res is not None
    assert res[0] == len(b"BT /F1 12 Tf [(Hi) -10 <41>] TJ ET")
    assert len(ops) == 4

    ident = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    crlf = _fast.library.text_crlf_space_check(
        ("Hi", ""),
        ((ident, ident), (ident, ident), (ident, ident)),
        (0, 90, 180, 270),
        (12.0, 0.0, 3.0, 12.0),
        None,
        False,
    )
    assert crlf is not None
    assert crlf[0] == "Hi"


def test_filters_decline_unusual_and_fallback() -> None:
    """Checks that filters decline subclasses, warnings, errors and limits to Python."""
    with pytest.raises(PdfStreamError):
        filters.ASCIIHexDecode.decode(b"41ZZ>")

    assert _fast.library.run_length_decode(BytesSubclass(b"\x80"), 10) is None
    assert _fast.library.run_length_decode(b"\x80", True) is None
    assert _fast.library.run_length_decode(b"\x80\n", 10) is None
    assert _fast.library.run_length_decode(b"\x81A\x80", 10) is None
    with pytest.raises(LimitReachedError), port.apply_configuration(run_length_maximum_output_length=10):
        filters.RunLengthDecode.decode(b"\x81A\x80")

    assert _fast.library.ascii85_decode(BytesSubclass(b"~>"), 10) is None
    assert _fast.library.ascii85_decode(b"<~u~>", 10) is None
    assert _fast.library.ascii85_decode(b"12345", 10) is None
    with pytest.raises(PdfStreamError):
        filters.ASCII85Decode.decode(b"<~u~>")

    assert _fast.library.lzw_decode(BytesSubclass(b"\x80@@"), 1024) is None
    assert _fast.library.lzw_decode(b"\x80@@", True) is None
    assert LzwDecoderSubclass(b"\x80@@").decode() == b""

    assert _fast.library.png_decode(b"\x00\x01", 2, 3) is None
    assert _fast.library.png_decode(b"\x00\x01", 8, 2) is None
    assert _fast.library.png_decode(b"\x05\x01\x02", 2, 3) is None
    with pytest.raises(PdfReadError):
        _predictors.Predictor._decode_png_prediction(b"\x05\x01\x02", 2, 3)

    assert _fast.library.tiff_decode(b"\x01\x02", 8, 2) is None
    assert _fast.library.tiff_decode(b"\x01\x02", True, 2) is None


def test_scanners_and_text_helpers_decline_unusual() -> None:
    """Checks that declining scanners leave cursor unchanged and text helpers decline subclasses."""
    sub = BytesIOSubclass(b"(hello)")
    assert _fast.library.read_string_from_stream(sub) is None
    assert sub.tell() == 0
    assert generic_utils.read_string_from_stream(sub) == "hello"

    for payload, fn in (
        (b"(unterminated", _fast.library.read_string_from_stream),
        (b"(\\y)", _fast.library.read_string_from_stream),
        (b"% unterminated", _fast.library.skip_over_comment),
    ):
        stream = io.BytesIO(b"pre" + payload)
        stream.seek(3)
        assert fn(stream) is None
        assert stream.tell() == 3

    stream = io.BytesIO(b"pre% c1\n% c2\n42")
    stream.seek(3)
    assert _fast.library.skip_over_comments(stream, 1) is None
    assert stream.tell() == 3
    with pytest.raises(LimitReachedError):
        _utils.skip_over_comments(stream, limit=1)
    assert stream.tell() == 8
