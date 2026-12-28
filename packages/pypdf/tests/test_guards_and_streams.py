"""Tests of the port alone, without the original library installed."""

from __future__ import annotations

import base64
import builtins
import contextlib
import importlib
import io
import re
import threading
import time
import typing
import zlib

import pytest

import oxiport_pypdf as port
from oxiport_pypdf import _fast, _text_extraction, _utils, filters
from oxiport_pypdf._codecs import _codecs, _predictors
from oxiport_pypdf.errors import LimitReachedError
from oxiport_pypdf.generic import (
    ArrayObject,
    ByteStringObject,
    ContentStream,
    DecodedStreamObject,
    DictionaryObject,
    FloatObject,
    NameObject,
    NumberObject,
    TextStringObject,
)
from oxiport_pypdf.generic import _base as generic_base
from oxiport_pypdf.generic import _data_structures as generic_ds
from oxiport_pypdf.generic import _utils as generic_utils
from oxiport_pypdf.generic._font import Font


def test_monkeypatch_guards(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks that replacing watched names disables the corresponding fast path."""
    monkeypatch.setattr(filters.ASCII85Decode, "_CHUNK_SIZE", 5)
    assert _fast.library.ascii85_decode(b"<~~>", 1024) is None
    monkeypatch.undo()
    assert _fast.library.ascii85_decode(b"<~~>", 1024) == b""

    monkeypatch.setattr(filters, "_LzwCodec", _codecs.LzwCodec)
    assert _fast.library.lzw_decode(b"\x80@@", 1024) == b""
    monkeypatch.setattr(filters, "_LzwCodec", lambda max_output_length=0: _codecs.LzwCodec(max_output_length))
    assert _fast.library.lzw_decode(b"\x80@@", 1024) is None
    monkeypatch.undo()
    assert _fast.library.lzw_decode(b"\x80@@", 1024) == b""

    monkeypatch.setattr(NameObject, "delimiter_pattern", re.compile(rb"\s+"))
    assert _fast.library.parse_content_stream(b"BT ET", 0, [], [], 100, (None, None)) is None
    monkeypatch.undo()
    assert _fast.library.parse_content_stream(b"BT ET", 0, [], [], 100, (None, None)) is not None

    monkeypatch.setattr(generic_utils, "__BACKSLASH_CODE__", 91)
    assert _fast.library.read_string_from_stream(io.BytesIO(b"(hi)")) is None
    assert _fast.library.parse_content_stream(b"(hi) Tj", 0, [], [], 100, (None, None)) is None
    monkeypatch.undo()
    assert _fast.library.read_string_from_stream(io.BytesIO(b"(hi)")) == b"hi"

    monkeypatch.setattr(_utils, "skip_over_comment", lambda s: None)
    assert _fast.library.skip_over_comments(io.BytesIO(b"% a\n1"), None) is None
    monkeypatch.undo()
    assert _fast.library.skip_over_comments(io.BytesIO(b"% a\n1"), None) is True

    ident = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    crlf_args = (
        ("a", ""),
        ((ident, ident), (ident, ident), (ident, ident)),
        (0,),
        (12.0, 0.0, 3.0, 12.0),
        None,
        False,
    )
    monkeypatch.setattr(_text_extraction, "orient", lambda m: 0)
    assert _fast.library.text_crlf_space_check(*crlf_args) is None
    monkeypatch.undo()
    assert _fast.library.text_crlf_space_check(*crlf_args) is not None


def test_builtins_imports_docs_and_hints_keep_fast_paths(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks that builtins._, submodule imports, __doc__ and get_type_hints do not disable Rust."""
    monkeypatch.setattr(builtins, "_", "prompt", raising=False)
    importlib.import_module("json.tool")
    importlib.import_module("oxiport_pypdf.xmp")
    importlib.import_module("oxiport_pypdf.pagerange")
    importlib.import_module("oxiport_pypdf._text_extraction._layout_mode")

    for target in (
        port,
        filters,
        _utils,
        generic_utils,
        generic_base,
        generic_ds,
        _text_extraction,
        _codecs,
        _predictors,
        filters.ASCIIHexDecode,
        filters.ASCII85Decode,
        filters.RunLengthDecode,
        filters.LZWDecode,
        filters.LZWDecode.Decoder,
        _codecs.LzwCodec,
        _predictors.Predictor,
        ContentStream,
        ArrayObject,
        FloatObject,
        NameObject,
        NumberObject,
        ByteStringObject,
        TextStringObject,
    ):
        _ = target.__doc__
        for value in vars(target).values():
            _ = getattr(value, "__doc__", None)
            if callable(value):
                with contextlib.suppress(Exception):
                    typing.get_type_hints(value)

    assert _fast.library.lzw_decode(b"\x80@@", 1024) == b""
    assert _fast.library.run_length_decode(b"\x80", 1024) == b""
    assert _fast.library.ascii85_decode(b"~>", 1024) == b""
    assert _fast.library.png_decode(b"\x00\x01\x02", 2, 3) == b"\x01\x02"
    assert _fast.library.tiff_decode(b"\x01\x02", 2, 2) == b"\x01\x03"
    assert _fast.library.read_string_from_stream(io.BytesIO(b"(ok)")) == b"ok"
    assert _fast.library.skip_over_comment(io.BytesIO(b"% hi\n")) is True
    assert _fast.library.skip_over_comments(io.BytesIO(b"% hi\n1"), None) is True
    assert _fast.library.parse_content_stream(b"BT ET", 0, [], [], 100, (None, None)) is not None
    ident = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    crlf_args = (
        ("ok", ""),
        ((ident, ident), (ident, ident), (ident, ident)),
        (0,),
        (12.0, 0.0, 3.0, 12.0),
        None,
        False,
    )
    assert _fast.library.text_crlf_space_check(*crlf_args) is not None


def test_pdf_writer_reader_roundtrip_with_filters() -> None:
    """Checks an in-memory PDF exercising Flate+PNG predictor, LZW, ASCII85, ASCIIHex and RLE."""
    payload = b"BT /F1 12 Tf (Hello (PDF) \\101) Tj <4243> Tj ET"
    writer = port.PdfWriter()
    page = writer.add_blank_page(width=200, height=200)

    def make_stream(data: bytes, filter_name: str, decode_parms: DictionaryObject | None = None) -> DecodedStreamObject:
        obj = DecodedStreamObject()
        obj.set_data(data)
        obj[NameObject("/Filter")] = NameObject(filter_name)
        if decode_parms is not None:
            obj[NameObject("/DecodeParms")] = decode_parms
        return obj

    lzw_bytes = _codecs.LzwCodec().encode(payload)
    a85_bytes = base64.a85encode(payload, adobe=True)
    ahx_bytes = payload.hex().encode() + b">"
    rle_bytes = bytes([len(payload) - 1]) + payload + b"\x80"
    png_sub = bytes((payload[i] - payload[i - 1]) % 256 for i in range(1, len(payload)))
    png_row = b"\x01" + bytes([payload[0]]) + png_sub
    flate_png = zlib.compress(png_row)
    png_parms = DictionaryObject(
        {NameObject("/Predictor"): NumberObject(15), NameObject("/Columns"): NumberObject(len(payload))}
    )

    page[NameObject("/TestLZW")] = writer._add_object(make_stream(lzw_bytes, "/LZWDecode"))
    page[NameObject("/TestA85")] = writer._add_object(make_stream(a85_bytes, "/ASCII85Decode"))
    page[NameObject("/TestAHx")] = writer._add_object(make_stream(ahx_bytes, "/ASCIIHexDecode"))
    page[NameObject("/TestRLE")] = writer._add_object(make_stream(rle_bytes, "/RunLengthDecode"))
    page[NameObject("/TestPNG")] = writer._add_object(make_stream(flate_png, "/FlateDecode", png_parms))

    buf = io.BytesIO()
    writer.write(buf)
    buf.seek(0)
    reader = port.PdfReader(buf)
    out_page = reader.pages[0]
    for key in ("/TestLZW", "/TestA85", "/TestAHx", "/TestRLE", "/TestPNG"):
        assert out_page[key].get_object().get_data() == payload


def test_threads_detached_filters_scanners_and_content() -> None:
    """Checks concurrent filter decoding, scanning, content parsing and text helpers across 8 threads."""
    raw = (b"The quick brown fox jumps over the lazy dog. " * 200)[:8192]
    lzw_data = _codecs.LzwCodec().encode(raw)
    a85_data = base64.a85encode(raw, adobe=True)
    ahx_data = raw.hex().encode() + b">"
    rle_data = (b"\x81A" * 64) + b"\x80"
    png_data = (b"\x01" + b"\x01" * 64) * 80
    tiff_data = (b"\x01" * 64) * 80
    content_bytes = b"BT /F1 12 Tf 1 0 0 1 10 20 Tm [(Hello) -20 (World)] TJ ET\n" * 20

    expected_png = _predictors.Predictor._decode_png_prediction(png_data, 64, 65)
    expected_tiff = _fast.library.tiff_decode(tiff_data, 64, 64)
    font = Font(name="F", encoding={i: chr(i) for i in range(256)})
    ident = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    errors: list[Exception] = []

    def work() -> None:
        try:
            for _ in range(5):
                assert filters.LZWDecode.decode(lzw_data) == raw
                assert filters.ASCII85Decode.decode(a85_data) == raw
                assert filters.ASCIIHexDecode.decode(ahx_data) == raw
                assert filters.RunLengthDecode.decode(rle_data) == b"A" * (64 * 128)
                assert _predictors.Predictor._decode_png_prediction(png_data, 64, 65) == expected_png
                assert _fast.library.tiff_decode(tiff_data, 64, 64) == expected_tiff
                s = io.BytesIO(b"(hello world)<4142>")
                assert generic_utils.read_string_from_stream(s) == "hello world"
                assert generic_utils.read_hex_string_from_stream(s) == "AB"
                src = DecodedStreamObject()
                src.set_data(content_bytes)
                cs = ContentStream(src, None, "bytes")
                assert len(cs.operations) == 100
                got = _text_extraction.get_display_str("", ident, ident, None, font, "Hi", 12.0, False, None)
                assert got == ("Hi", False, "")
        except Exception as err:
            errors.append(err)

    threads = [threading.Thread(target=work) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert errors == []


def test_large_stream_scanner_no_full_copy_and_filter_bombs() -> None:
    """Checks short tokens in a 5 MB BytesIO are fast and decompression bombs respect limits."""
    big = io.BytesIO(b"(hi)<41>% c\n" + b"X" * (5 * 1024 * 1024))
    start = time.perf_counter()
    for _ in range(500):
        big.seek(0)
        assert generic_utils.read_string_from_stream(big) == "hi"
        assert generic_utils.read_hex_string_from_stream(big) == "A"
        _utils.skip_over_comment(big)
    assert time.perf_counter() - start < 2.0

    rle_bomb = b"\x81A" * 10_000 + b"\x80"
    with port.apply_configuration(run_length_maximum_output_length=1000), pytest.raises(LimitReachedError):
        filters.RunLengthDecode.decode(rle_bomb)

    a85_bomb = b"<~" + b"z" * 10_000 + b"~>"
    with port.apply_configuration(ascii85_maximum_output_length=1000), pytest.raises(LimitReachedError):
        filters.ASCII85Decode.decode(a85_bomb)
