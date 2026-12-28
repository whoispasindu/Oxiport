"""Random comparison of filters with upstream pypdf."""

from __future__ import annotations

import base64
import random
from types import ModuleType

import pytest

from oxiport_pypdf import _fast
from packages.pypdf.tests.test_differential import WS_BYTES, _assert_same


@pytest.mark.parametrize("seed", range(4))
def test_lzw_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares LZWDecode.decode on encoded, mutated, truncated and limit-bound streams."""
    rng = random.Random(seed)
    rust_hits = 0
    for _ in range(30):
        size = rng.choice([0, 1, 5, 32, 200, 1500])
        alphabet = rng.choice([2, 8, 256])
        plain = bytes(rng.randrange(alphabet) for _ in range(size))
        encoded = original._codecs._codecs.LzwCodec().encode(plain)
        roll = rng.random()
        if roll < 0.15 and encoded:
            encoded = encoded[: rng.randrange(len(encoded))]
        elif roll < 0.25 and encoded:
            mut = bytearray(encoded)
            mut[rng.randrange(len(mut))] ^= rng.randrange(1, 256)
            encoded = bytes(mut)
        limit = rng.choice([75_000_000, max(0, size - 1), size])
        if _fast.library.lzw_decode(encoded, limit) is not None:
            rust_hits += 1

        def run(lib: ModuleType, e: bytes = encoded, lim: int = limit) -> bytes:
            with lib.apply_configuration(lzw_maximum_output_length=lim):
                return lib.filters.LZWDecode.decode(e)

        _assert_same(original, caplog, run)
    assert rust_hits > 10


@pytest.mark.parametrize("seed", range(4))
def test_ascii_hex_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares ASCIIHexDecode.decode on random valid, whitespaced, odd, invalid and str inputs."""
    rng = random.Random(seed + 10)
    hex_chars = b"0123456789abcdefABCDEF"
    for _ in range(40):
        parts = [bytes([rng.choice(hex_chars)]) for _ in range(rng.randrange(0, 60))]
        for _ in range(rng.randrange(0, 10)):
            parts.insert(rng.randrange(len(parts) + 1), rng.choice(WS_BYTES))
        if rng.random() < 0.15:
            parts.insert(rng.randrange(len(parts) + 1), rng.choice([b"G", b"\x0b", b"!", b"\xff"]))
        if rng.random() < 0.85:
            parts.append(b">")
            if rng.random() < 0.3:
                parts.append(b"trailing!@#")
        data: bytes | str = b"".join(parts)
        if rng.random() < 0.1:
            data = data.decode("latin1")
        _assert_same(original, caplog, lambda lib, d=data: lib.filters.ASCIIHexDecode.decode(d))


@pytest.mark.parametrize("seed", range(4))
def test_run_length_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares RunLengthDecode.decode on random runs, warnings, truncation and limits."""
    rng = random.Random(seed + 20)
    rust_hits = 0
    for _ in range(40):
        out = bytearray()
        for _ in range(rng.randrange(0, 12)):
            if rng.random() < 0.5:
                n = rng.randrange(1, 20)
                out.append(n - 1)
                out.extend(rng.randrange(256) for _ in range(n))
            else:
                n = rng.randrange(2, 20)
                out.append(257 - n)
                out.append(rng.randrange(256))
        roll = rng.random()
        if roll < 0.7:
            out.append(128)
        elif roll < 0.8:
            out.extend(b"\x80\n")
        elif roll < 0.9:
            out.extend(b"\x80extra")
        elif roll < 0.95:
            out.append(255)
        data = bytes(out)
        limit = rng.choice([10_000, 10, 50])
        if _fast.library.run_length_decode(data, limit) is not None:
            rust_hits += 1

        def run(lib: ModuleType, d: bytes = data, lim: int = limit) -> bytes:
            with lib.apply_configuration(run_length_maximum_output_length=lim):
                return lib.filters.RunLengthDecode.decode(d)

        _assert_same(original, caplog, run)
    assert rust_hits > 10


@pytest.mark.parametrize("seed", range(4))
def test_ascii85_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares ASCII85Decode.decode on valid, whitespace, z-runs, missing EOD and bad bytes."""
    rng = random.Random(seed + 30)
    rust_hits = 0
    for _ in range(40):
        raw = bytes(0 if rng.random() < 0.25 else rng.randrange(256) for _ in range(rng.randrange(0, 80)))
        encoded = base64.a85encode(raw, adobe=True)
        if rng.random() < 0.3:
            encoded = encoded[2:]
        if rng.random() < 0.25:
            idx = rng.randrange(len(encoded) + 1)
            encoded = encoded[:idx] + rng.choice(WS_BYTES) + encoded[idx:]
        roll = rng.random()
        if roll < 0.12:
            encoded = encoded[:-2]
        elif roll < 0.2:
            encoded = encoded[:-1] + b"\n>"
        elif roll < 0.28:
            encoded = b"<~u~>"
        elif roll < 0.35:
            encoded = b"<~12z45~>"
        elif roll < 0.42:
            encoded = b"<~v~>"
        data: bytes | str = encoded.decode("latin1") if rng.random() < 0.1 else encoded
        limit = rng.choice([10_000, 16, 40])
        if type(data) is bytes and _fast.library.ascii85_decode(data, limit) is not None:
            rust_hits += 1

        def run(lib: ModuleType, d: bytes | str = data, lim: int = limit) -> bytes:
            with lib.apply_configuration(ascii85_maximum_output_length=lim):
                return lib.filters.ASCII85Decode.decode(d)

        _assert_same(original, caplog, run)
    assert rust_hits > 10


@pytest.mark.parametrize("seed", range(4))
def test_predictors_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares PNG and TIFF predictors across filters, colors, bit depths and edge cases."""
    rng = random.Random(seed + 40)
    png_hits = 0
    tiff_hits = 0
    for _ in range(30):
        columns = rng.randrange(1, 16)
        colors = rng.choice([1, 2, 3, 4])
        bpc = rng.choice([1, 4, 8, 16])
        rows = rng.randrange(0, 10)
        png_row_len = (columns * colors * bpc + 7) // 8 + 1
        png_data = bytearray()
        for _ in range(rows):
            png_data.append(rng.choice([0, 1, 2, 3, 4, 4, 9] if rng.random() < 0.1 else [0, 1, 2, 3, 4]))
            png_data.extend(rng.randrange(256) for _ in range(png_row_len - 1))
        if rng.random() < 0.15 and png_data:
            png_data.pop()
        png_bytes = bytes(png_data)
        if _fast.library.png_decode(png_bytes, columns, png_row_len) is not None:
            png_hits += 1

        def run_png(lib: ModuleType, d: bytes = png_bytes, c: int = columns, cl: int = colors, b: int = bpc) -> bytes:
            parms = lib.generic.DictionaryObject(
                {
                    lib.generic.NameObject("/Predictor"): lib.generic.NumberObject(15),
                    lib.generic.NameObject("/Columns"): lib.generic.NumberObject(c),
                    lib.generic.NameObject("/Colors"): lib.generic.NumberObject(cl),
                    lib.generic.NameObject("/BitsPerComponent"): lib.generic.NumberObject(b),
                }
            )
            return lib._codecs._predictors.Predictor(parms).decode(d)

        _assert_same(original, caplog, run_png)

        tiff_row_len = png_row_len - 1
        tiff_len = rows * tiff_row_len + (rng.randrange(tiff_row_len) if rng.random() < 0.2 else 0)
        tiff_bytes = bytes(rng.randrange(256) for _ in range(tiff_len))
        if _fast.library.tiff_decode(tiff_bytes, columns, tiff_row_len) is not None:
            tiff_hits += 1

        def run_tiff(lib: ModuleType, d: bytes = tiff_bytes, c: int = columns, cl: int = colors, b: int = bpc) -> bytes:
            parms = lib.generic.DictionaryObject(
                {
                    lib.generic.NameObject("/Predictor"): lib.generic.NumberObject(2),
                    lib.generic.NameObject("/Columns"): lib.generic.NumberObject(c),
                    lib.generic.NameObject("/Colors"): lib.generic.NumberObject(cl),
                    lib.generic.NameObject("/BitsPerComponent"): lib.generic.NumberObject(b),
                }
            )
            return lib._codecs._predictors.Predictor(parms).decode(d)

        _assert_same(original, caplog, run_tiff)
    assert png_hits > 10 and tiff_hits > 10
