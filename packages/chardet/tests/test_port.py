"""Checks what random comparison with the original does not reach. The original gave every expected value."""

from __future__ import annotations

import copy
import pickle
import threading
import warnings
from typing import Any

import pytest

import oxiport_chardet as chardet
from oxiport_chardet import EncodingEra, UniversalDetector
from oxiport_chardet.pipeline import DetectionResult, orchestrator

RUSSIAN = "Съешь же ещё этих мягких французских булок, да выпей чаю. ".encode("cp1251")
NOTHING = {"encoding": None, "confidence": 0.0, "language": None, "mime_type": "application/octet-stream"}


def found(data: bytes, **options: Any) -> tuple[str | None, str | None]:
    answer = chardet.detect(data, **options)
    return answer["encoding"], answer["mime_type"]


@pytest.mark.parametrize(
    ("data", "expected"),
    [
        (b"", ("utf-8", "text/plain")),
        (b"plain", ("ascii", "text/plain")),
        (b"\x89PNG\r\n\x1a\n", (None, "image/png")),
        (b"PK\x03\x04", (None, "application/zip")),
        (b"\0\1\2\3" * 9, (None, "application/octet-stream")),
        (b'<meta charset="koi8-r">' + RUSSIAN, ("KOI8-R", "text/html")),
        (b"# coding: cp1251\n" + RUSSIAN, ("Windows-1251", "text/x-python")),
        (RUSSIAN, ("Windows-1251", "text/plain")),
        (RUSSIAN * 6000, ("Windows-1251", "text/plain")),
    ],
    ids=["empty", "ascii", "png", "zip", "binary", "html", "python", "russian", "long"],
)
def test_stages(data: bytes, expected: tuple[str | None, str | None]):
    assert found(data) == expected


@pytest.mark.parametrize("tail", [b"\xed\x9f", b"\xe2\x82", b"\xf0\x9f\x98"], ids=bytes.hex)
@pytest.mark.parametrize(
    ("start", "expected"),
    [
        (b"\xef\xbb\xbfhello ", ("UTF-8-SIG", "text/plain")),
        (b'<meta charset="utf-8">', ("utf-8", "text/html")),
        (b"# coding: utf-8\n", ("utf-8", "text/x-python")),
    ],
    ids=["mark", "html", "python"],
)
def test_unfinished_utf8(start: bytes, tail: bytes, expected: tuple[str | None, str | None]):
    assert found(start + tail) == expected
    assert found(start + tail + b"\x80\x80\x80", max_bytes=len(start + tail)) == expected
    for surrogate in (b"\xed\xa0", b"\xed\xbf", b"\xed\xa0\x80"):
        assert found(start + surrogate) != expected


def archive(name: bytes) -> bytes:
    header = bytearray(512)
    header[: len(name)] = name
    header[148:156] = b" " * 8
    header[257:263] = b"ustar\0"
    header[148:156] = b"%06o\0 " % sum(header)
    return bytes(header)


@pytest.mark.parametrize(
    ("data", "expected"),
    [
        (b'@charset "koi8-r";' + RUSSIAN, ("KOI8-R", "text/css")),
        (b"<meta <!-- a > b --> charset=koi8-r>" + RUSSIAN, ("KOI8-R", "text/html")),
        (b"<img alt='<meta charset=koi8-r>'>" + RUSSIAN, ("Windows-1251", "text/plain")),
        (b"<meta charset=utf-7><meta charset=koi8-r>" + RUSSIAN, ("KOI8-R", "text/html")),
        (b"<meta charset=euc-kr>" + "똠방각하".encode("cp949"), ("CP949", "text/html")),
        (b"<meta charset=iso-2022-jp>\x1b$BF|K\\\x1b(B", ("ISO-2022-JP", "text/plain")),
        (b"<meta charset=big5>\x1b$BF|K\\\x1b(B", ("Big5", "text/html")),
        ("text: 日本 и 中文".encode("utf-7"), ("utf-7", "text/plain")),
        (b"Write to user+API@example.com", ("ascii", "text/plain")),
        (b"tilde ~~{<:Ky2;S{#~}", ("ascii", "text/plain")),
        (b"a\0b/c.txt\0" + "é.txt\0日本.txt".encode(), ("utf-8", "text/plain")),
        (b"MZ is how this note begins.", ("ascii", "text/plain")),
        (b"BM is how this note begins.", ("ascii", "text/plain")),
        (b"BM" + bytes(12) + b"\x28\0\0\0" + bytes(9), (None, "image/bmp")),
        (b"PK\x05\x06" + bytes(18), (None, "application/zip")),
        (archive(b"ID3.txt"), (None, "application/x-tar")),
    ],
    ids=[
        "css",
        "comment",
        "quoted",
        "ignored",
        "larger",
        "same-family",
        "other-family",
        "utf-7",
        "address",
        "tildes",
        "names",
        "mz",
        "bm",
        "bitmap",
        "empty-zip",
        "tar",
    ],
)
def test_rules_of_7_8(data: bytes, expected: tuple[str | None, str | None]):
    assert found(data) == expected


def test_no_fallback_encoding():
    nothing = {"encoding": None, "confidence": 0.0, "language": None, "mime_type": "application/octet-stream"}
    options = {"no_match_encoding": None, "empty_input_encoding": None}
    assert chardet.detect(b"", **options) == nothing
    assert chardet.detect(b"\xe9", include_encodings=["ascii"], **options) == nothing


@pytest.mark.parametrize(
    ("data", "error", "message"),
    [
        ("text", TypeError, "string argument without an encoding"),
        (None, TypeError, "cannot convert 'NoneType' object to bytes"),
    ],
)
def test_other_types(data: Any, error: type[Exception], message: str):
    with pytest.raises(error, match=message):
        chardet.detect(data)


def test_types_that_bytes_accepts():
    assert chardet.detect(bytearray(RUSSIAN)) == chardet.detect(memoryview(RUSSIAN)) == chardet.detect(RUSSIAN)
    assert found([65, 66]) == ("ascii", "text/plain")


def test_eras_of_other_types():
    assert chardet.detect(RUSSIAN, encoding_era=1) == chardet.detect(RUSSIAN, encoding_era=EncodingEra.MODERN_WEB)
    with pytest.raises(TypeError, match="unsupported operand"):
        chardet.detect(RUSSIAN, encoding_era="1")


@pytest.mark.parametrize(
    "call",
    [
        lambda **options: chardet.detect(b"", **options),
        lambda **options: chardet.detect_all(b"", **options)[0],
        lambda **options: UniversalDetector(**options).close(),
    ],
    ids=["detect", "detect_all", "detector"],
)
def test_warning_names_the_callers_line(call: Any):
    with pytest.warns(UserWarning, match="empty_input_encoding 'utf-8' is excluded") as raised:
        assert call(include_encodings=["cp1252"]) == NOTHING
    assert [warning.filename for warning in raised] == [__file__]


def test_very_repetitive_text():
    """The compiled original counts wrongly here and says Chinese. Its Python code says Thai."""
    text = "ความรู้คือประทีปส่องทาง " * 60
    assert chardet.detect(text.encode("utf-16"))["language"] == "th"


def test_replaced_functions_are_used(monkeypatch: pytest.MonkeyPatch):
    answer = DetectionResult("koi8-r", 0.5, "ru")
    monkeypatch.setattr(orchestrator, "postprocess_results", lambda *args, **kwargs: [answer])
    assert found(RUSSIAN) == ("KOI8-R", "text/plain")
    monkeypatch.undo()
    assert found(RUSSIAN) == ("Windows-1251", "text/plain")


def test_rust_does_ordinary_work(monkeypatch: pytest.MonkeyPatch):
    def fail(*args: Any, **kwargs: Any) -> None:
        raise AssertionError("the original code ran")

    monkeypatch.setitem(vars(orchestrator), "_run_pipeline_core", fail)
    for data in (b"", b"plain", RUSSIAN, RUSSIAN * 6000, "Größe".encode("utf-16"), "日本語".encode("euc_jp")):
        chardet.detect(data)
        chardet.detect_all(data, encoding_era=EncodingEra.ALL, include_encodings=["utf-8", "cp1252", "euc_jis_2004"])


def test_results_can_be_copied():
    for answer in orchestrator.run_pipeline(RUSSIAN, EncodingEra.ALL):
        assert pickle.loads(pickle.dumps(answer)) == copy.deepcopy(answer) == answer


def test_threads():
    texts = [RUSSIAN * 3000, "これは日本語の文章です。".encode("shift_jis") * 3000, b"plain text " * 20000]
    expected = [chardet.detect_all(text) for text in texts]
    wrong = []

    def work(index: int) -> None:
        for _ in range(20):
            if chardet.detect_all(texts[index % 3]) != expected[index % 3]:
                wrong.append(index)

    threads = [threading.Thread(target=work, args=(index,)) for index in range(6)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert not wrong


def test_no_warnings_from_ordinary_calls():
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        chardet.detect(RUSSIAN, prefer_superset=True)
        chardet.detect_all(RUSSIAN, max_bytes=100)
