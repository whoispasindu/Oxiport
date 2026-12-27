"""Port-specific tests for oxiport_exifread."""

from __future__ import annotations

import contextlib
import copy
import io
import logging
import pickle
import struct
import subprocess
import sys
import tempfile
import time
import typing
from importlib.metadata import version

import pytest

import oxiport_exifread as port
from oxiport_exifread import _live
from oxiport_exifread.core.heic import BadSize
from oxiport_exifread.tags import exif as exif_tags_module
from oxiport_exifread.utils import Ratio, get_gps_coords

try:
    from .samples import SAMPLES, build_tiff, wrap_jpeg
except ImportError:
    from samples import SAMPLES, build_tiff, wrap_jpeg


class _DebugCapture(logging.Handler):
    def __init__(self) -> None:
        super().__init__(logging.DEBUG)
        self.records: list[logging.LogRecord] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.records.append(record)


def test_version():
    assert port.__version__ == port.__upstream_version__ == "3.5.1"
    assert port.__oxiport_version__ == version("oxiport-exifread")


def test_works_without_original():
    sample_hex = SAMPLES["jpeg_jfif"].hex()
    code = (
        "import io, sys; "
        "sys.modules['exifread'] = None; "
        "import oxiport_exifread as p; "
        f"raw = bytes.fromhex({sample_hex!r}); "
        "tags_rust = p.process_file(io.BytesIO(raw)); "
        "tags_fallback = p.process_file(io.BytesIO(raw), debug=True); "
        "assert 'Image Make' in tags_rust and 'EXIF ExposureTime' in tags_rust; "
        "assert list(tags_rust) == list(tags_fallback); "
        "print(len(tags_rust))"
    )
    output = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True).stdout
    assert int(output) > 0


@pytest.mark.parametrize("name", sorted(SAMPLES))
def test_rust_handles_every_sample(name):
    data = SAMPLES[name]
    raw_result = port._read_in_rust(io.BytesIO(data), port.DEFAULT_STOP_TAG, True, False, True, True, True, False)
    assert raw_result is not None
    builtin_result = port._read_in_rust(io.BytesIO(data), port.DEFAULT_STOP_TAG, True, False, True, True, True, True)
    assert builtin_result is not None


def test_fallback_for_debug_logging():
    data = SAMPLES["jpeg_jfif"]
    expected = port.process_file(io.BytesIO(data))
    logger = logging.getLogger("exifread")
    handler = _DebugCapture()
    old_level = logger.level
    old_propagate = logger.propagate
    logger.addHandler(handler)
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    try:
        tags = port.process_file(io.BytesIO(data))
    finally:
        logger.removeHandler(handler)
        logger.setLevel(old_level)
        logger.propagate = old_propagate
    assert list(tags) == list(expected)
    assert any(record.levelno == logging.DEBUG for record in handler.records)


def test_fallback_for_unknown_file_object():
    data = SAMPLES["jpeg_jfif"]
    expected = port.process_file(io.BytesIO(data))

    class CustomReader:
        def __init__(self, payload: bytes) -> None:
            self._inner = io.BytesIO(payload)

        def read(self, size: int = -1) -> bytes:
            return self._inner.read(size)

        def seek(self, offset: int, whence: int = 0) -> int:
            return self._inner.seek(offset, whence)

        def tell(self) -> int:
            return self._inner.tell()

    probe = CustomReader(data)
    assert port._read_in_rust(probe, port.DEFAULT_STOP_TAG, True, False, True, True, True, False) is None
    tags = port.process_file(CustomReader(data))
    assert list(tags) == list(expected)
    assert tags["Image Make"].printable == expected["Image Make"].printable


def test_fallback_for_bytesio_subclass():
    data = SAMPLES["jpeg_jfif"]
    expected = port.process_file(io.BytesIO(data))

    class TrackingBytesIO(io.BytesIO):
        def __init__(self, payload: bytes) -> None:
            super().__init__(payload)
            self.reads = 0

        def read(self, size: int | None = -1) -> bytes:
            self.reads += 1
            return super().read(size)

    probe = TrackingBytesIO(data)
    assert port._read_in_rust(probe, port.DEFAULT_STOP_TAG, True, False, True, True, True, False) is None
    handle = TrackingBytesIO(data)
    tags = port.process_file(handle)
    assert handle.reads > 0
    assert list(tags) == list(expected)
    assert tags["Image Make"].printable == expected["Image Make"].printable


def test_accepts_named_temporary_file():
    data = SAMPLES["jpeg_jfif"]
    expected = port.process_file(io.BytesIO(data))
    with tempfile.NamedTemporaryFile(mode="w+b") as fh:
        fh.write(data)
        fh.flush()
        fh.seek(0)
        tags = port.process_file(fh)
    assert list(tags) == list(expected)
    assert tags["Image Make"].printable == expected["Image Make"].printable


@pytest.mark.parametrize("max_size", (65536, 16))
def test_accepts_spooled_temporary_file(max_size):
    data = SAMPLES["jpeg_jfif"]
    expected = port.process_file(io.BytesIO(data))
    with tempfile.SpooledTemporaryFile(max_size=max_size, mode="w+b") as fh:
        fh.write(data)
        fh.seek(0)
        tags = port.process_file(fh)
    assert list(tags) == list(expected)
    assert tags["Image Make"].printable == expected["Image Make"].printable


def test_accepts_unbuffered_file(tmp_path):
    data = SAMPLES["jpeg_jfif"]
    expected = port.process_file(io.BytesIO(data))
    path = tmp_path / "sample.jpg"
    path.write_bytes(data)
    with open(path, "rb", buffering=0) as fh:
        rust_tags = port._read_in_rust(fh, port.DEFAULT_STOP_TAG, True, False, True, True, True, False)
        assert rust_tags is not None
        tags = port.process_file(fh)
    assert list(tags) == list(expected)
    assert tags["Image Make"].printable == expected["Image Make"].printable


def test_added_exif_tags_entry_is_used():
    custom_tag_id = 0xBEEF
    data = build_tiff("I", extra_image_entries=[(custom_tag_id, 3, [7])])
    exif_tags_module.EXIF_TAGS[custom_tag_id] = ("CustomOxiTag", {7: "Lucky"})
    try:
        tags = port.process_file(io.BytesIO(data))
        assert "Image CustomOxiTag" in tags
        assert tags["Image CustomOxiTag"].printable == "Lucky"
    finally:
        exif_tags_module.EXIF_TAGS.pop(custom_tag_id, None)
    tags_after = port.process_file(io.BytesIO(data))
    assert "Image CustomOxiTag" not in tags_after
    assert "Image Tag 0xBEEF" in tags_after


@pytest.mark.parametrize("clone", [copy.copy, copy.deepcopy, lambda value: pickle.loads(pickle.dumps(value))])
def test_pickling_and_copying_tags_and_ratios(clone):
    tags = port.process_file(io.BytesIO(SAMPLES["tiff_le"]))
    for key in ("Image Make", "Image Orientation", "EXIF ExposureTime", "EXIF ExposureBiasValue"):
        tag = tags[key]
        cloned = clone(tag)
        assert type(cloned) is type(tag)
        assert cloned.printable == tag.printable
        assert cloned.tag == tag.tag
        assert int(cloned.field_type) == int(tag.field_type)
        assert cloned.values == tag.values
        assert cloned.field_offset == tag.field_offset
        assert cloned.field_length == tag.field_length
        assert cloned.prefer_printable == tag.prefer_printable

    ratio = Ratio(3, 4)
    cloned_ratio = clone(ratio)
    assert isinstance(cloned_ratio, Ratio)
    assert (cloned_ratio.num, cloned_ratio.den) == (3, 4)
    assert cloned_ratio.decimal() == pytest.approx(0.75)

    zero_ratio = Ratio(0, 0)
    if clone in (copy.copy, copy.deepcopy):
        cloned_zero = clone(zero_ratio)
        assert isinstance(cloned_zero, Ratio)
        assert (cloned_zero.numerator, cloned_zero.denominator) == (0, 0)


@pytest.mark.parametrize("builtin_types", (False, True))
def test_get_gps_coords(builtin_types):
    tags = port.process_file(io.BytesIO(SAMPLES["tiff_le"]), builtin_types=builtin_types)
    coords = get_gps_coords(tags)
    assert coords is not None
    lat, lng = coords
    assert lat == pytest.approx(37 + 46 / 60 + 29.64 / 3600)
    assert lng == pytest.approx(-(122 + 25 / 60 + 9.84 / 3600))


def test_get_gps_coords_missing():
    tags = port.process_file(io.BytesIO(SAMPLES["jpeg_no_exif"]))
    assert get_gps_coords(tags) is None


def test_read_errors_propagate():
    class ImmediateFailure:
        def read(self, size: int = -1) -> bytes:
            raise OSError("disk read failed")

        def seek(self, offset: int, whence: int = 0) -> int:
            return 0

        def tell(self) -> int:
            return 0

    with pytest.raises(OSError, match="disk read failed"):
        port.process_file(ImmediateFailure())

    class MidReadFailure:
        def __init__(self, payload: bytes) -> None:
            self._inner = io.BytesIO(payload)
            self._calls = 0

        def read(self, size: int = -1) -> bytes:
            self._calls += 1
            if self._calls > 2:
                raise OSError("mid-stream failure")
            return self._inner.read(size)

        def seek(self, offset: int, whence: int = 0) -> int:
            return self._inner.seek(offset, whence)

        def tell(self) -> int:
            return self._inner.tell()

    with pytest.raises(OSError, match="mid-stream failure"):
        port.process_file(MidReadFailure(SAMPLES["tiff_le"]))

    closed = io.BytesIO(SAMPLES["tiff_le"])
    closed.close()
    with pytest.raises(ValueError):
        port.process_file(closed)


def test_auto_seek_false():
    fh = io.BytesIO(SAMPLES["tiff_le"])
    fh.seek(5)
    assert port.process_file(fh, auto_seek=False) == {}
    assert "Image Make" in port.process_file(fh, auto_seek=True)

    prefixed = b"0123456789" + SAMPLES["webp_le"]
    webp_fh = io.BytesIO(prefixed)
    webp_fh.seek(10)
    tags = port.process_file(webp_fh, auto_seek=False)
    assert tags["Image Make"].printable == "OxiCamera"
    assert port.process_file(webp_fh, auto_seek=True) == {}


def test_non_latin_text():
    description = "東京の風景 — café naïve"
    artist = "Ελληνικά / Кириллица"
    data = build_tiff(
        "I",
        extra_image_entries=[
            (0x010E, 2, description),
            (0x013B, 2, artist),
        ],
    )
    rust_tags = port._read_in_rust(io.BytesIO(data), port.DEFAULT_STOP_TAG, True, False, True, True, True, False)
    assert rust_tags is not None
    tags = port.process_file(io.BytesIO(data))
    assert tags["Image ImageDescription"].printable == description
    assert tags["Image Artist"].printable == artist
    builtin = port.process_file(io.BytesIO(data), builtin_types=True)
    assert builtin["Image ImageDescription"] == description
    assert builtin["Image Artist"] == artist


def test_cli_module(tmp_path):
    photo = tmp_path / "photo.jpg"
    photo.write_bytes(SAMPLES["jpeg_jfif"])

    version_run = subprocess.run(
        [sys.executable, "-m", "oxiport_exifread", "--version"],
        capture_output=True,
        text=True,
        check=True,
    )
    assert f"oxiport-exifread Version {port.__version__}" in version_run.stdout

    default_run = subprocess.run(
        [sys.executable, "-m", "oxiport_exifread", str(photo)],
        capture_output=True,
        text=True,
        check=True,
    )
    assert "Image Make" in default_run.stdout
    assert "File has JPEG thumbnail" in default_run.stdout

    builtin_run = subprocess.run(
        [sys.executable, "-m", "oxiport_exifread", "-b", str(photo)],
        capture_output=True,
        text=True,
        check=True,
    )
    assert "Image Make (str):" in builtin_run.stdout

    quick_run = subprocess.run(
        [sys.executable, "-m", "oxiport_exifread", "-q", str(photo)],
        capture_output=True,
        text=True,
        check=True,
    )
    assert "Image Make" in quick_run.stdout
    assert "File has JPEG thumbnail" not in quick_run.stdout


def test_xmp_with_debug_true():
    xmp_payload = (
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/">'
        b'<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/>'
        b"</x:xmpmeta>"
    )
    jpeg_with_xmp = wrap_jpeg(build_tiff("I")) + xmp_payload
    no_debug = port.process_file(io.BytesIO(jpeg_with_xmp), debug=False)
    assert "Image ApplicationNotes" not in no_debug
    with_debug = port.process_file(io.BytesIO(jpeg_with_xmp), debug=True, details=True)
    assert "Image ApplicationNotes" in with_debug
    assert "<x:xmpmeta" in with_debug["Image ApplicationNotes"].printable

    tiff_with_xmp_tag = build_tiff("I", extra_image_entries=[(0x02BC, 1, xmp_payload)])
    tag_debug = port.process_file(io.BytesIO(tiff_with_xmp_tag), debug=True, details=True)
    assert "Image ApplicationNotes" in tag_debug
    assert "<x:xmpmeta" in tag_debug["Image ApplicationNotes"].printable


def test_heic_box_of_size_zero_does_not_hang():
    ftyp = b"\x00\x00\x00\x10ftypheic\x00\x00\x00\x00"
    endless = b"\x00\x00\x00\x01XXXX" + bytes(8)
    meta = b"\x00\x00\x00\x40meta" + bytes(4)
    for data in (ftyp + endless, ftyp + meta + endless + bytes(40)):
        with pytest.raises(BadSize, match="size 0"):
            port.process_file(io.BytesIO(data))


def test_many_empty_heic_extents_are_fast():
    items = b"".join(struct.pack(">HHH", index, 0, 65_535) for index in range(65_535))
    iloc = struct.pack(">I4sIBBH", 16 + len(items), b"iloc", 0, 0, 0, 65_535) + items
    iinf = struct.pack(">I4sIH", 14, b"iinf", 0, 0)
    body = bytes(4) + iinf + iloc
    data = b"\x00\x00\x00\x10ftypheic\x00\x00\x00\x00" + struct.pack(">I4s", 8 + len(body), b"meta") + body
    start = time.perf_counter()
    assert port.process_file(io.BytesIO(data)) == {}
    assert time.perf_counter() - start < 5


def test_recursion_error_is_not_retried(monkeypatch):
    calls = []

    def read_again(values):
        calls.append(1)
        return str(len(port.process_file(io.BytesIO(SAMPLES["tiff_le"]))))

    monkeypatch.setitem(exif_tags_module.EXIF_TAGS, 0x0112, ("Orientation", read_again))
    with pytest.raises(RecursionError):
        port.process_file(io.BytesIO(SAMPLES["tiff_le"]))
    assert len(calls) < 2 * sys.getrecursionlimit()


def test_many_warnings_are_all_logged(caplog):
    text = b"A" * 12_000
    data = struct.pack("<2sHIHHHII", b"II", 42, 8, 1, 0x014A, 2, len(text), 22) + text
    with caplog.at_level(logging.WARNING, logger="exifread"):
        port.process_file(io.BytesIO(data))
    assert len(caplog.records) == len(text)


def test_added_function_runs_once(monkeypatch):
    calls = []

    def fail_once(values):
        calls.append(values)
        if len(calls) == 1:
            raise RuntimeError("first call fails")
        return "recovered"

    monkeypatch.setitem(exif_tags_module.EXIF_TAGS, 0x010F, ("Make", fail_once))
    with pytest.raises(RuntimeError, match="first call fails"):
        port.process_file(io.BytesIO(SAMPLES["tiff_le"]))
    assert len(calls) == 1


def test_added_function_may_change_values(monkeypatch):
    empty_ifd, exif_ifd = 26, 32
    data = struct.pack("<2sHIHHHIII", b"II", 42, 8, 1, 0x8769, 4, 1, empty_ifd, 0) + struct.pack("<HI", 0, 0)
    data += struct.pack("<HHHI4sI", 1, 0x9000, 7, 4, b"0230", 0)

    def redirect(values):
        values[0] = exif_ifd
        return "moved"

    monkeypatch.setitem(exif_tags_module.EXIF_TAGS, 0x8769, ("ExifOffset", redirect))
    assert port.process_file(io.BytesIO(data))["EXIF ExifVersion"].printable == "0230"


def test_fallback_for_custom_raw_file():
    class CustomRaw(io.RawIOBase):
        def __init__(self):
            self.inner = io.BytesIO(SAMPLES["tiff_le"])

        def readable(self):
            return True

        def seekable(self):
            return True

        def readinto(self, buffer):
            return self.inner.readinto(buffer)

        def seek(self, offset, whence=0):
            return self.inner.seek(offset, whence)

    fh = io.BufferedReader(CustomRaw())
    assert port._read_in_rust(fh, port.DEFAULT_STOP_TAG, True, False, True, True, True, False) is None
    assert "Image Make" in port.process_file(fh)


def test_copies_do_not_look_like_changes_to_the_library():
    tags = port.process_file(io.BytesIO(SAMPLES["tiff_le"]))
    copy.copy(next(iter(tags.values())))
    assert not _live.is_changed()


def look_at_types() -> None:
    """Read hints and docstrings as tools do, for which Python adds names to modules and classes."""
    for name, module in list(sys.modules.items()):
        if name.partition(".")[0] == "oxiport_exifread":
            for value in (module, *vars(module).values()):
                if value is module or isinstance(value, type):
                    with contextlib.suppress(Exception):
                        typing.get_type_hints(value)
                    getattr(value, "__doc__", None)


def slow_check(*arguments: object) -> bool:
    raise AssertionError("checked again")


def test_looking_at_types_is_no_change(monkeypatch):
    look_at_types()
    assert not _live.is_changed()
    monkeypatch.setattr(_live, "_is_same", slow_check)
    assert not _live.is_changed()
