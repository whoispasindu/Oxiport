"""Random comparison of streams with upstream pypdf."""

from __future__ import annotations

import io
import random
from types import ModuleType
from typing import Any

import pytest

from oxiport_pypdf import _fast
from packages.pypdf.tests.test_differential import ESCAPE_KEYS, WS_BYTES, _assert_same, _show_value


@pytest.mark.parametrize("seed", range(4))
def test_string_and_comment_scanners_differential(
    original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int
) -> None:
    """Compares string, hex string and comment scanners with cursor positions."""
    rng = random.Random(seed + 50)
    str_hits = 0
    comment_hits = 0
    for _ in range(40):
        body = bytearray(b"(")
        depth = 1
        for _ in range(rng.randrange(0, 40)):
            roll = rng.random()
            if roll < 0.1:
                body.append(ord("("))
                depth += 1
            elif roll < 0.2 and depth > 1:
                body.append(ord(")"))
                depth -= 1
            elif roll < 0.4:
                body.append(ord("\\"))
                sub = rng.random()
                if sub < 0.5:
                    body.append(rng.choice(ESCAPE_KEYS))
                elif sub < 0.75:
                    octal = "".join(str(rng.randrange(8)) for _ in range(rng.randrange(1, 4)))
                    body.extend(octal.encode())
                elif sub < 0.9:
                    body.extend(rng.choice([b"\n", b"\r", b"\r\n", b"\n\r", b"\n\n"]))
                else:
                    body.append(ord("y"))
            else:
                body.append(rng.choice(list(range(32, 127)) + [0x80, 0xFE, 0xFF]))
        if rng.random() < 0.85:
            body.extend(b")" * depth)
        raw_str = b"pre" + bytes(body) + b"tail"
        probe = io.BytesIO(raw_str)
        probe.seek(3)
        if _fast.library.read_string_from_stream(probe) is not None:
            str_hits += 1

        def run_str(lib: ModuleType, data: bytes = raw_str) -> tuple[Any, int]:
            stream = io.BytesIO(data)
            stream.seek(3)
            obj = lib.generic._utils.read_string_from_stream(stream)
            return _show_value(obj), stream.tell()

        _assert_same(original, caplog, run_str)

        hex_parts = [b"<"]
        for _ in range(rng.randrange(0, 70)):
            if rng.random() < 0.15:
                hex_parts.append(rng.choice(WS_BYTES))
            else:
                hex_parts.append(bytes([rng.choice(b"0123456789abcdefABCDEF")]))
        if rng.random() < 0.12:
            hex_parts.append(rng.choice([b"G", b"\x0b"]))
        if rng.random() < 0.85:
            hex_parts.append(b">")
        raw_hex = b"pre" + b"".join(hex_parts) + b"tail"

        def run_hex(lib: ModuleType, data: bytes = raw_hex) -> tuple[Any, int]:
            stream = io.BytesIO(data)
            stream.seek(3)
            obj = lib.generic._utils.read_hex_string_from_stream(stream)
            return _show_value(obj), stream.tell()

        _assert_same(original, caplog, run_hex)

        parts = []
        for _ in range(rng.randrange(0, 5)):
            cbody = bytes(rng.choice(b"abc 123\t%") for _ in range(rng.randrange(0, 30)))
            eol = rng.choice([b"\n", b"\r", b"\r\n"])
            ws = b"".join(rng.choice(WS_BYTES) for _ in range(rng.randrange(0, 5)))
            parts.append(b"%" + cbody + eol + ws)
        if rng.random() < 0.1:
            parts.append(b"% truncated")
        elif rng.random() < 0.7:
            parts.append(b"42 tail")
        cdata = b"pre" + b"".join(parts)
        climit = rng.choice([None, 0, 1, 2, 5])
        cprobe = io.BytesIO(cdata)
        cprobe.seek(3)
        if cdata[3:4] == b"%" and _fast.library.skip_over_comments(cprobe, climit) is not None:
            comment_hits += 1

        def run_comments(lib: ModuleType, data: bytes = cdata, lim: int | None = climit) -> int:
            stream = io.BytesIO(data)
            stream.seek(3)
            lib._utils.skip_over_comments(stream, limit=lim)
            return stream.tell()

        def run_comment(lib: ModuleType, data: bytes = cdata) -> int:
            stream = io.BytesIO(data)
            stream.seek(3)
            lib._utils.skip_over_comment(stream)
            return stream.tell()

        _assert_same(original, caplog, run_comments)
        _assert_same(original, caplog, run_comment)
    assert str_hits > 15 and comment_hits > 5


def _random_content_stream(rng: random.Random) -> bytes:
    pieces = [b"BT"]
    for _ in range(rng.randrange(1, 20)):
        ws = rng.choice([b" ", b"\n", b"\r\n", b"\t", b"\x00 "])
        kind = rng.choice(["num", "float", "name", "str", "hex", "tj", "op", "comment", "dict", "nested"])
        if kind == "num":
            pieces.append(rng.choice([b"0", b"-0", b"+42", b"-120", b"12345678901234567890123"]))
        elif kind == "float":
            pieces.append(rng.choice([b"0.0", b"-0.0", b".5", b"1.", b"-12.75", b"+3.14159"]))
        elif kind == "name":
            pieces.append(rng.choice([b"/F1", b"/GS0", b"/", b"/A#20B", b"/Font_1"]))
        elif kind == "str":
            pieces.append(rng.choice([b"(Hello)", b"(a\\(b\\)\\n)", b"(\\101\\777)", b"(\\y)", b"(\x80\xa0\x7f)"]))
        elif kind == "hex":
            pieces.append(rng.choice([b"<>", b"<48656c6c6f>", b"<4 1 4>", b"<FEFF0041>"]))
        elif kind == "tj":
            pieces.append(b"[(Hi) -120 <4142> 2.5] TJ")
        elif kind == "op":
            pieces.append(rng.choice([b"Tf", b"Td", b"Tm", b"Tj", b"q", b"Q", b"'", b'"']))
        elif kind == "comment":
            pieces.append(b"% random comment\n")
        elif kind == "dict":
            pieces.append(b"/P <</MCID 1>> BDC")
        else:
            pieces.append(b"[1 [2] true false null] op")
        pieces.append(ws)
    pieces.append(b"ET")
    return b"".join(pieces)


@pytest.mark.parametrize("seed", range(4))
def test_content_stream_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares ContentStream.operations on random content streams across encodings and budgets."""
    rng = random.Random(seed + 70)
    rust_hits = 0
    for _ in range(35):
        data = _random_content_stream(rng)
        encoding = rng.choice([None, "bytes", "latin1"])
        budget = rng.choice([2000, 10, 25])
        probe_ops: list[Any] = []
        res = _fast.library.parse_content_stream(data, 0, [], probe_ops, budget, (encoding, None))
        if res is not None and res[0] > 0:
            rust_hits += 1

        def run(lib: ModuleType, raw: bytes = data, enc: str | None = encoding, lim: int = budget) -> Any:
            with lib.apply_configuration(stream_parsing_work_maximum_count=lim):
                s = lib.generic.DecodedStreamObject()
                s.set_data(raw)
                ops = lib.generic.ContentStream(s, None, enc).operations
                return [(_show_value(operands), op) for operands, op in ops]

        _assert_same(original, caplog, run)
    assert rust_hits > 20
