"""Shared comparison helpers and ToUnicode mapping tests."""

from __future__ import annotations

import logging
import math
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_pypdf as port
from oxiport_pypdf import _fast

WS_BYTES = [b"\x00", b"\t", b"\n", b"\x0c", b"\r", b" "]
ESCAPE_KEYS = list(b"nrtbf()/\\ %<>[]#_&$")


def _show_error(err: Exception) -> tuple[Any, ...]:
    msg = str(err).replace("oxiport_pypdf", "pypdf")
    chain = (type(err.__cause__).__name__, type(err.__context__).__name__)
    return (type(err).__name__, msg, chain)


def _show_float(value: float) -> Any:
    if math.isnan(value):
        return ("nan",)
    return (value, math.copysign(1.0, value))


def _show_value(obj: Any) -> Any:
    cls = type(obj).__name__
    if cls == "float":
        return ("float", _show_float(obj))
    if cls == "int":
        return ("int", obj)
    if cls == "bool":
        return ("bool", obj)
    if cls == "str":
        return ("str", obj)
    if cls == "bytes":
        return ("bytes", obj)
    if cls == "list":
        return ("list", [_show_value(x) for x in obj])
    if cls == "tuple":
        return ("tuple", tuple(_show_value(x) for x in obj))
    if cls == "FloatObject":
        return (cls, _show_float(float(obj)), dict(vars(obj)))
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
        )
    if cls == "ByteStringObject":
        return (cls, bytes(obj))
    if cls == "ArrayObject":
        return (cls, [_show_value(x) for x in obj])
    if cls == "DictionaryObject":
        return (cls, sorted((_show_value(k), _show_value(v)) for k, v in obj.items()))
    if cls == "BooleanObject":
        return (cls, obj.value)
    if cls == "NullObject":
        return (cls,)
    return (cls, obj)


def _capture(work: Callable[[], Any], caplog: pytest.LogCaptureFixture) -> tuple[tuple[str, Any], list[str]]:
    caplog.clear()
    with caplog.at_level(logging.WARNING):
        try:
            made = work()
        except Exception as err:
            outcome: tuple[str, Any] = ("error", _show_error(err))
        else:
            outcome = ("ok", made)
    return outcome, list(caplog.messages)


def _assert_same(
    original: ModuleType,
    caplog: pytest.LogCaptureFixture,
    work: Callable[[ModuleType], Any],
) -> None:
    first = _capture(lambda: work(original), caplog)
    second = _capture(lambda: work(port), caplog)
    assert first == second


@pytest.mark.parametrize(
    "kind,lines",
    [
        (
            "parse_bfrange",
            [
                b"0000 FFFF 0000",
                b"00 FF 0010",
                b"D7FF D801 DFFE",
                b"01 02 FFFF",
                b"01 02 004",
                b"0x01 02 0041",
                b"01 02 +041",
                b"01 02 0_41",
                b"01 02 [ 0041 0042 ]",
                b"FF 00 0041",
                b"00 01",
                b"-1 02 01",
            ],
        ),
        (
            "parse_bfchar",
            [
                b"01 0041",
                b"01 01 02 02",
                b"0001 0041  0002 D800 0003 DC00",
                b"00 0041 01 00660069",
                b"00 . 01 D83DDE00",
                b"00 01 FF",
                b"00 FF 01 xx",
                b"0041 01 02 03",
                b"",
            ],
        ),
    ],
)
def test_cmap_lines(original, caplog, kind, lines):
    for line in lines:

        def run(lib, data=line):
            mapping = {-1: 3, "a": "old"}
            codes = [42]
            args = (None,) if kind == "parse_bfrange" else ()
            try:
                result = getattr(lib._cmap, kind)(data, mapping, codes, *args)
            except Exception as exc:
                result = _show_error(exc)
            return result, list(mapping.items()), codes

        _assert_same(original, caplog, run)


def test_cmap_declines_before_mutation(monkeypatch):
    mapping = {"x": "y"}
    codes = [1]
    for line in (b"0000 0002 FFFF", b"01 03 [ 0020 ]", b"-1 02 03", b"0x01 02 0041"):
        assert _fast.library.parse_bfrange(line, mapping, codes) is None
    assert _fast.library.parse_bfchar(b"01 0041 02 zz", mapping, codes) is None
    assert _fast.library.parse_bfchar(b"01 0041 02 0042", mapping, [0] * 99999) is None
    assert _fast.library.parse_bfrange(b"0000 FFFF 0000", mapping, [0] * 40000) is None
    assert mapping == {"x": "y"} and codes == [1]
    assert _fast.library.parse_bfchar(b"41 0042 42 0041", mapping, codes)
    assert _fast.library.parse_bfrange(b"0043 0044 D800", mapping, codes)
    assert mapping["C"] == "\ud800" and codes == [1, 65, 66, 67, 68]
    monkeypatch.setattr(port._cmap, "MAPPING_DICTIONARY_SIZE_LIMIT", 1)
    assert _fast.library.parse_bfrange(b"00 01 0000", mapping, codes) is None
    with pytest.raises(port.errors.LimitReachedError):
        port._cmap.parse_bfchar(b"01 0041 02 0042", mapping, codes)


def test_cmap_subclasses():
    class Line(bytes):
        pass

    class Mapping(dict):
        pass

    class Entries(list):
        pass

    for fn, line in [(_fast.library.parse_bfchar, b"01 0020 02 0021"), (_fast.library.parse_bfrange, b"01 02 0020")]:
        for data, mapping, entries in [(Line(line), {}, []), (line, Mapping(), []), (line, {}, Entries())]:
            assert fn(data, mapping, entries) is None
            assert not entries and not mapping
