"""Tests for the Rust content stream parser, comparing operations, types and attributes."""

from __future__ import annotations

import logging
import math
from types import ModuleType
from typing import Any

import pytest

import oxiport_pypdf as port
from oxiport_pypdf import _fast
from oxiport_pypdf.errors import LimitReachedError
from oxiport_pypdf.generic import (
    ArrayObject,
    ByteStringObject,
    ContentStream,
    DecodedStreamObject,
    FloatObject,
    NameObject,
    NumberObject,
    TextStringObject,
)


def _describe_obj(obj: Any) -> Any:
    cls = type(obj).__name__
    if cls == "FloatObject":
        val = float(obj)
        return (cls, "nan" if math.isnan(val) else (val, math.copysign(1.0, val)), dict(vars(obj)))
    if cls == "NumberObject":
        return (cls, int(obj), dict(vars(obj)))
    if cls == "NameObject":
        return (cls, str(obj), dict(vars(obj)))
    if cls == "TextStringObject":
        return (
            cls,
            str(obj),
            obj._original_bytes,
            obj.autodetect_pdfdocencoding,
            obj.autodetect_utf16,
            obj.utf16_bom,
            dict(vars(obj)),
        )
    if cls == "ByteStringObject":
        return (cls, bytes(obj), dict(vars(obj)))
    if cls == "ArrayObject":
        return (cls, [_describe_obj(item) for item in obj], dict(vars(obj)))
    if cls == "DictionaryObject":
        return (cls, sorted((_describe_obj(k), _describe_obj(v)) for k, v in obj.items()), dict(vars(obj)))
    if cls == "BooleanObject":
        return (cls, obj.value, dict(vars(obj)))
    if cls == "NullObject":
        return (cls, dict(vars(obj)))
    if isinstance(obj, dict):
        return ("dict", {k: _describe_obj(v) for k, v in obj.items()})
    return (cls, obj)


def _describe_ops(ops: list[tuple[Any, bytes]]) -> list[tuple[Any, bytes]]:
    return [
        ([_describe_obj(x) for x in operands] if isinstance(operands, list) else _describe_obj(operands), operator)
        for operands, operator in ops
    ]


def _parse_with(lib: ModuleType, data: bytes, forced_encoding: Any = None) -> list[tuple[Any, bytes]]:
    stream = lib.generic.DecodedStreamObject()
    stream.set_data(data)
    return lib.generic.ContentStream(stream, None, forced_encoding).operations


def test_parse_stretch_handles_ordinary_tokens_and_fresh_names() -> None:
    """Checks simple tokens, strings, hex strings, TJ arrays and fresh NameObject identity."""
    data = (
        b"BT /F1 12.5 Tf /F1 -0.0 Tf 1 0 0 1 72 .5 Tm "
        b"(Hello (PDF) \\101\\n) Tj <48 65 6c 6c 6f> Tj "
        b"[(A) -120 (B) 1.5 <43> /F1] TJ 123456789012345678901234567890 Tc ET"
    )
    ops: list[tuple[list[Any], bytes]] = []
    res = _fast.library.parse_content_stream(data, 0, [], ops, 1000, (None, None))
    assert res is not None
    pos, leftover, budget = res
    assert pos == len(data)
    assert leftover == []
    assert budget == 1000 - 29

    assert len(ops) == 9
    f1_first = ops[1][0][0]
    f1_second = ops[2][0][0]
    assert type(f1_first) is NameObject and type(f1_second) is NameObject
    assert f1_first == f1_second == "/F1"
    assert f1_first is not f1_second

    neg_zero = ops[2][0][1]
    assert type(neg_zero) is FloatObject
    assert math.copysign(1.0, float(neg_zero)) == -1.0

    tj_arr = ops[6][0][0]
    assert type(tj_arr) is ArrayObject
    assert [type(x) for x in tj_arr] == [
        TextStringObject,
        NumberObject,
        TextStringObject,
        FloatObject,
        TextStringObject,
        NameObject,
    ]
    assert tj_arr[0]._original_bytes == b"A"
    assert tj_arr[0].autodetect_pdfdocencoding is True
    assert tj_arr[0].autodetect_utf16 is False
    assert tj_arr[0].utf16_bom == b""

    big_num = ops[7][0][0]
    assert type(big_num) is NumberObject
    assert int(big_num) == 123456789012345678901234567890


def test_parse_stretch_bytes_encoding_and_pdfdoc_fallback() -> None:
    """Checks forced_encoding='bytes' and PDFDocEncoding invalid bytes producing ByteStringObject."""
    data = b"(Hello) Tj (\x80\xa0) Tj (\x7f\x9f) Tj (\xfe\xff\x00H\x00i) Tj (\xef\xbb\xbfHi) Tj"
    stream = DecodedStreamObject()
    stream.set_data(data)
    ops_bytes = ContentStream(stream, None, "bytes").operations
    assert all(type(op[0][0]) is ByteStringObject for op in ops_bytes)
    assert ops_bytes[0][0][0] == b"Hello"

    stream2 = DecodedStreamObject()
    stream2.set_data(data)
    ops_default = ContentStream(stream2, None, None).operations
    assert type(ops_default[0][0][0]) is TextStringObject
    assert ops_default[1][0][0] == "\u2022\u20ac"
    assert type(ops_default[2][0][0]) is ByteStringObject
    assert ops_default[2][0][0] == b"\x7f\x9f"
    assert type(ops_default[3][0][0]) is TextStringObject
    assert ops_default[3][0][0] == "Hi"
    assert ops_default[3][0][0].autodetect_utf16 is True
    assert ops_default[3][0][0].utf16_bom == b"\xfe\xff"
    assert type(ops_default[4][0][0]) is TextStringObject
    assert ops_default[4][0][0] == "Hi"


def test_parse_stretch_stops_before_unknown_tokens() -> None:
    """Checks Rust stops cleanly before comments, BI, dicts, nested arrays and odd escapes."""
    for sample, stop_byte in (
        (b"BT % comment\nET", b"%"),
        (b"BT BI /W 1 /H 1 /CS /G /BPC 8 ID \x00 EI ET", b"B"),
        (b"BT /Tag <</MCID 0>> BDC ET", b"<"),
        (b"BT [[1 2]] op ET", b"["),
        (b"BT (\\y) Tj ET", b"("),
        (b"BT <41ZZ> Tj ET", b"<"),
    ):
        ops: list[tuple[list[Any], bytes]] = []
        res = _fast.library.parse_content_stream(sample, 0, [], ops, 100, (None, None))
        assert res is not None
        pos, _, _ = res
        assert sample[pos : pos + 1] == stop_byte
        assert len(ops) >= 1


def test_budget_and_array_limits_match_original(original: ModuleType) -> None:
    """Checks budget accounting inside flat arrays and exact LimitReachedError boundaries."""
    data = b"BT [(a) -10 (b)] TJ ET"
    # Tokens: BT(1), array(1) + 3 elements(3) = 4, TJ(1), ET(1) -> total 7.
    for budget in (0, 1, 2, 4, 5, 6, 7, 8):
        orig_ctx = original.apply_configuration(stream_parsing_work_maximum_count=budget)
        port_ctx = port.apply_configuration(stream_parsing_work_maximum_count=budget)
        with orig_ctx, port_ctx:
            orig_err: str | None = None
            port_err: str | None = None
            orig_res = None
            port_res = None
            try:
                orig_res = _describe_ops(_parse_with(original, data))
            except Exception as err:
                orig_err = f"{type(err).__name__}: {err}"
            try:
                port_res = _describe_ops(_parse_with(port, data))
            except Exception as err:
                port_err = f"{type(err).__name__}: {err}"
            assert (orig_err, orig_res) == (port_err, port_res)

    with port.apply_configuration(array_maximum_element_count=2), pytest.raises(LimitReachedError):
        _parse_with(port, data)
    with port.apply_configuration(array_maximum_element_count=3):
        assert len(_parse_with(port, data)) == 3


def test_short_stops_bailout_stays_correct(original: ModuleType) -> None:
    """Checks streams triggering >8 short stops bail out to Python cleanly."""
    chunk = b"/Span <</MCID 1>> BDC (hi) Tj EMC\n"
    data = chunk * 20
    assert _describe_ops(_parse_with(port, data)) == _describe_ops(_parse_with(original, data))
    assert _describe_ops(_parse_with(port, data, "bytes")) == _describe_ops(_parse_with(original, data, "bytes"))


@pytest.mark.parametrize("forced_encoding", [None, "bytes", "latin1"])
@pytest.mark.parametrize(
    "data",
    [
        b"",
        b"   \t\r\n\x00\x0c  ",
        b"BT /F1 12 Tf (Hello) Tj ET",
        b"BT /F1 12.5 Tf [(A) -200 (B\\n\\(C\\)) 0.25 <4445>] TJ ET",
        b"% leading comment\nBT (ok) Tj % mid\nET",
        b"q 1 0 0 1 10 20 cm /P <</MCID 0 /Lang (en)>> BDC (txt) Tj EMC Q",
        b"BT /A#20B 1 Tf [1 [2 3] true false null] op ET",
        b"BT (\\y) Tj (\\777) Tj (\\101) Tj <4 1 4> Tj ET",
        b"BT (a) ' 1 2 (b) \" ET",
        b"BT (\xfe\xff\x00A\x00B) Tj (\xff\xfeA\x00) Tj (\x00A) Tj (A\x00) Tj (\xef\xbb\xbfok) Tj ET",
        b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 ID \xff EI Q",
    ],
)
def test_content_streams_match_original_with_attributes(
    original: ModuleType,
    caplog: pytest.LogCaptureFixture,
    data: bytes,
    forced_encoding: str | None,
) -> None:
    """Compares parsed operations, exact types, attributes and warnings against original pypdf."""
    caplog.clear()
    with caplog.at_level(logging.WARNING):
        expected = _describe_ops(_parse_with(original, data, forced_encoding))
        expected_warnings = list(caplog.messages)

    caplog.clear()
    with caplog.at_level(logging.WARNING):
        actual = _describe_ops(_parse_with(port, data, forced_encoding))
        actual_warnings = list(caplog.messages)

    assert actual == expected
    assert actual_warnings == expected_warnings
