"""Differential tests comparing oxiport_exifread against exifread."""

from __future__ import annotations

import io
import logging
import math
import struct
from fractions import Fraction
from pathlib import Path
from typing import Any

import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

import oxiport_exifread as port

try:
    from .samples import SAMPLES
except ImportError:
    from samples import SAMPLES

original = pytest.importorskip("exifread")
original_heic = pytest.importorskip("exifread.core.heic")

RESOURCES_DIR = Path(__file__).resolve().parent / "upstream" / "resources"
RESOURCE_FILES = (
    sorted(p for p in RESOURCES_DIR.rglob("*") if p.is_file() and not p.name.startswith("."))
    if RESOURCES_DIR.is_dir()
    else []
)

STOP_TAGS = (port.DEFAULT_STOP_TAG, "Orientation", "ColorSpace", "Make", "")
MATRIX_SAMPLES = (
    "tiff_le",
    "tiff_be",
    "jpeg_jfif",
    "makernote_canon_le",
    "makernote_nikon_type2_labeled_le",
    "jpeg_no_exif",
)


class _LogCollector(logging.Handler):
    def __init__(self) -> None:
        super().__init__(logging.WARNING)
        self.records: list[tuple[int, str]] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.records.append((record.levelno, record.getMessage()))


def _describe_value(value: Any) -> Any:
    if isinstance(value, Fraction):
        return (type(value).__name__, value.numerator, value.denominator)
    if isinstance(value, list):
        return ("list", [_describe_value(item) for item in value])
    if isinstance(value, tuple):
        return ("tuple", tuple(_describe_value(item) for item in value))
    if isinstance(value, float):
        if math.isnan(value):
            return ("float", "nan")
        return ("float", struct.pack("!d", value))
    if isinstance(value, (bool, int, str, bytes, type(None))):
        return (type(value).__name__, value)
    return (type(value).__name__, repr(value))


def _describe_entry(value: Any) -> Any:
    if hasattr(value, "field_type") and hasattr(value, "printable"):
        return (
            type(value).__name__,
            value.printable,
            value.tag,
            int(value.field_type),
            _describe_value(value.values),
            value.field_offset,
            value.field_length,
            value.prefer_printable,
        )
    return _describe_value(value)


def outcome(module: Any, data: bytes, **options: Any) -> tuple[Any, list[tuple[int, str]], int]:
    """Run one module on fresh state: the original keeps HEIC boxes from earlier files."""
    original_heic.Box.subs = {}
    logger = logging.getLogger("exifread")
    collector = _LogCollector()
    old_level = logger.level
    old_propagate = logger.propagate
    logger.addHandler(collector)
    logger.propagate = False
    if old_level == logging.NOTSET or old_level > logging.WARNING:
        logger.setLevel(logging.WARNING)
    fh = io.BytesIO(data)
    try:
        try:
            tags = module.process_file(fh, **options)
        except Exception as exc:
            payload: Any = ("error", type(exc).__name__, str(exc))
        else:
            payload = ("ok", [(key, _describe_entry(val)) for key, val in tags.items()])
        position = fh.tell()
    finally:
        logger.removeHandler(collector)
        logger.setLevel(old_level)
        logger.propagate = old_propagate
    return payload, collector.records, position


def _sanitize_mutated(buf: bytearray) -> bytes:
    limit = len(buf)
    for idx in range(max(0, limit - 7)):
        pair = buf[idx : idx + 2]
        if pair in (b"\x7c\x92", b"\x0d\x00") and buf[idx + 3] == 0 and 1 <= buf[idx + 2] <= 13:
            count = struct.unpack_from("<I", buf, idx + 4)[0]
            if count >= 5000:
                struct.pack_into("<I", buf, idx + 4, count % 5000)
        elif pair in (b"\x92\x7c", b"\x00\x0d") and buf[idx + 2] == 0 and 1 <= buf[idx + 3] <= 13:
            count = struct.unpack_from(">I", buf, idx + 4)[0]
            if count >= 5000:
                struct.pack_into(">I", buf, idx + 4, count % 5000)
    for idx in range(max(0, limit - 15)):
        if buf[idx : idx + 4] == b"\x00\x00\x00\x01":
            size64 = struct.unpack_from(">Q", buf, idx + 8)[0]
            if size64 < 16:
                struct.pack_into(">Q", buf, idx + 8, 16)
    return bytes(buf)


def _apply_mutations(
    base: bytes,
    flips: list[tuple[int, int]],
    slices: list[tuple[int, bytes]],
    truncate_to: int | None,
) -> bytes:
    buf = bytearray(base)
    if buf:
        for pos, mask in flips:
            buf[pos % len(buf)] ^= mask
        for pos, replacement in slices:
            start = pos % len(buf)
            end = min(start + len(replacement), len(buf))
            buf[start:end] = replacement[: end - start]
    if truncate_to is not None:
        del buf[truncate_to:]
    return _sanitize_mutated(buf)


@st.composite
def mutated_sample_strategy(draw: st.DrawFn) -> bytes:
    name = draw(st.sampled_from(sorted(SAMPLES)))
    base = SAMPLES[name]
    max_idx = max(0, len(base) - 1)
    flips = draw(st.lists(st.tuples(st.integers(0, max_idx), st.integers(1, 255)), max_size=8))
    slices = draw(st.lists(st.tuples(st.integers(0, max_idx), st.binary(min_size=1, max_size=16)), max_size=4))
    truncate_to = draw(st.one_of(st.none(), st.integers(0, len(base))))
    return _apply_mutations(base, flips, slices, truncate_to)


def test_upstream_version():
    assert getattr(port, "__upstream_version__", port.__version__) == original.__version__


@pytest.mark.parametrize("name", sorted(SAMPLES))
def test_samples_default(name):
    data = SAMPLES[name]
    assert outcome(port, data) == outcome(original, data)


@pytest.mark.parametrize("name", sorted(SAMPLES))
@pytest.mark.parametrize(
    "options",
    [
        {"builtin_types": True},
        {"strict": True},
        {"details": False},
        {"truncate_tags": False},
        {"extract_thumbnail": False},
        {"debug": True},
        {"auto_seek": False},
        {"stop_tag": "Orientation"},
    ],
)
def test_samples_options(name, options):
    data = SAMPLES[name]
    assert outcome(port, data, **options) == outcome(original, data, **options)


@pytest.mark.parametrize("name", MATRIX_SAMPLES)
@pytest.mark.parametrize("details", (True, False))
@pytest.mark.parametrize("strict", (True, False))
@pytest.mark.parametrize("truncate_tags", (True, False))
@pytest.mark.parametrize("extract_thumbnail", (True, False))
@pytest.mark.parametrize("builtin_types", (True, False))
def test_option_matrix(name, details, strict, truncate_tags, extract_thumbnail, builtin_types):
    data = SAMPLES[name]
    options = {
        "details": details,
        "strict": strict,
        "truncate_tags": truncate_tags,
        "extract_thumbnail": extract_thumbnail,
        "builtin_types": builtin_types,
    }
    assert outcome(port, data, **options) == outcome(original, data, **options)


@pytest.mark.parametrize("field_type", [5, 10])
@pytest.mark.parametrize("tag", [0x8769, 0x014A, 0x8825, 0xA005])
def test_offset_with_zero_denominator(tag, field_type):
    """Python versions disagree on whether this raises, so compare instead of naming an error."""
    data = struct.pack("<2sHIHHHIIIII", b"II", 42, 8, 1, tag, field_type, 1, 26, 0, 1, 0)
    assert outcome(port, data) == outcome(original, data)


@settings(deadline=None, max_examples=300)
@given(
    data=mutated_sample_strategy(),
    stop_tag=st.sampled_from(STOP_TAGS),
    details=st.booleans(),
    strict=st.booleans(),
    debug=st.booleans(),
    truncate_tags=st.booleans(),
    auto_seek=st.booleans(),
    extract_thumbnail=st.booleans(),
    builtin_types=st.booleans(),
)
def test_mutated_samples(
    data,
    stop_tag,
    details,
    strict,
    debug,
    truncate_tags,
    auto_seek,
    extract_thumbnail,
    builtin_types,
):
    options = {
        "stop_tag": stop_tag,
        "details": details,
        "strict": strict,
        "debug": debug,
        "truncate_tags": truncate_tags,
        "auto_seek": auto_seek,
        "extract_thumbnail": extract_thumbnail,
        "builtin_types": builtin_types,
    }
    assert outcome(port, data, **options) == outcome(original, data, **options)


@pytest.mark.parametrize("path", RESOURCE_FILES, ids=lambda path: str(path.relative_to(RESOURCES_DIR)))
@pytest.mark.parametrize(
    "options",
    [
        {},
        {"builtin_types": True},
        {"strict": True},
        {"details": False, "extract_thumbnail": False},
    ],
)
def test_upstream_resources(path, options):
    data = path.read_bytes()
    assert outcome(port, data, **options) == outcome(original, data, **options)
