"""Compare encoding, decoding, table state, and errors with hpack."""

import random

import pytest

import oxiport_hpack as port
from oxiport_hpack import huffman, huffman_constants, huffman_table


def _error_shape(exc):
    if exc is None:
        return None
    return (
        type(exc).__name__,
        str(exc),
        _error_shape(exc.__cause__),
        _error_shape(exc.__context__),
        exc.__suppress_context__,
    )


def _table_shape(ht):
    return (
        ht._maxsize,
        ht._current_size,
        ht.resized,
        list(ht.dynamic_entries),
    )


def _headers_shape(headers):
    return [(type(h).__name__, tuple(h)) for h in headers]


def _random_headers(rng):
    static_names = [":method", ":scheme", ":path", ":authority", "accept", "cookie", "user-agent", "cache-control"]
    custom_names = ["x-req-id", "x-trace", "x-empty", "x-utf8-π", "custom-key"]
    values = [
        "",
        "GET",
        "POST",
        "/",
        "https",
        "www.example.com",
        "no-cache",
        "session=" + "a" * rng.randrange(0, 80),
        "val-é-日本語",
    ]
    count = rng.randrange(0, 12)
    out = []
    for _ in range(count):
        name = rng.choice(static_names + custom_names)
        value = rng.choice(values)
        if rng.randrange(3) == 0:
            name = name.encode("utf-8")
            value = value.encode("utf-8")
        style = rng.randrange(6)
        if style == 0:
            out.append((name, value))
        elif style == 1:
            out.append((name, value, rng.choice([True, False, None])))
        elif style == 2:
            out.append([name, value])
        elif style == 3:
            out.append(("HT", name, value))
        elif style == 4:
            out.append(("NI", name, value))
        else:
            out.append([name, value, rng.choice([True, False])])
    return out


def _materialize(spec, lib):
    result = []
    for item in spec:
        if isinstance(item, tuple) and len(item) == 3 and item[0] == "HT":
            result.append(lib.HeaderTuple(item[1], item[2]))
        elif isinstance(item, tuple) and len(item) == 3 and item[0] == "NI":
            result.append(lib.NeverIndexedHeaderTuple(item[1], item[2]))
        else:
            result.append(item)
    return result


@pytest.mark.parametrize("seed", [1, 17, 99])
def test_random_huffman_encode_and_decode(seed, original):
    rng = random.Random(seed)
    port_coder = huffman.HuffmanEncoder(
        huffman_constants.REQUEST_CODES,
        huffman_constants.REQUEST_CODES_LENGTH,
    )
    orig_coder = original.huffman.HuffmanEncoder(
        original.huffman_constants.REQUEST_CODES,
        original.huffman_constants.REQUEST_CODES_LENGTH,
    )
    for _ in range(150):
        data = rng.randbytes(rng.randrange(0, 64))
        p_enc = port_coder.encode(data)
        o_enc = orig_coder.encode(data)
        assert p_enc == o_enc
        assert huffman_table.decode_huffman(p_enc) == data
        assert original.huffman_table.decode_huffman(o_enc) == data

        def run_dec(fn, payload=data):
            try:
                return ("ok", fn(payload))
            except Exception as exc:
                return ("err", _error_shape(exc))

        assert run_dec(huffman_table.decode_huffman) == run_dec(original.huffman_table.decode_huffman)


@pytest.mark.parametrize("seed", [3, 42, 108])
def test_random_encode_decode_conversations(seed, original):
    rng = random.Random(seed)
    p_enc, o_enc = port.Encoder(), original.Encoder()
    p_dec, o_dec = port.Decoder(), original.Decoder()
    for _ in range(40):
        if rng.randrange(5) == 0:
            new_size = rng.choice([0, 32, 64, 128, 512, 4096])
            p_enc.header_table_size = new_size
            o_enc.header_table_size = new_size
        spec = _random_headers(rng)
        use_huff = rng.choice([True, False])
        p_block = p_enc.encode(_materialize(spec, port), huffman=use_huff)
        o_block = o_enc.encode(_materialize(spec, original), huffman=use_huff)
        assert p_block == o_block
        assert _table_shape(p_enc.header_table) == _table_shape(o_enc.header_table)

        raw = rng.choice([True, False])
        p_out = p_dec.decode(p_block, raw=raw)
        o_out = o_dec.decode(o_block, raw=raw)
        assert _headers_shape(p_out) == _headers_shape(o_out)
        assert _table_shape(p_dec.header_table) == _table_shape(o_dec.header_table)


@pytest.mark.parametrize("seed", [7, 55])
def test_random_corrupted_blocks(seed, original):
    rng = random.Random(seed)
    for _ in range(120):
        block = rng.randbytes(rng.randrange(0, 32))
        raw = rng.choice([True, False])
        max_list = rng.choice([32, 128, 65536])
        max_table = rng.choice([0, 64, 4096])

        def run(lib, block=block, raw=raw, max_list=max_list, max_table=max_table):
            dec = lib.Decoder(max_header_list_size=max_list)
            dec.max_allowed_table_size = max_table
            try:
                out = dec.decode(block, raw=raw)
                return ("ok", _headers_shape(out), _table_shape(dec.header_table))
            except Exception as exc:
                return ("err", _error_shape(exc), _table_shape(dec.header_table))

        assert run(port) == run(original)


def test_mixed_headers_and_dicts(original):
    cases = [
        {":method": "GET", "x-a": "1", ":path": "/x", "x-b": "2"},
        [(":method", "GET"), (42, "num"), ("x-ok", "yes")],
        [("a", "b", 1), ("c", "d", 0), ("e", "f", None)],
        [("ok", "1"), ("bad", "\ud800")],
    ]
    for headers in cases:

        def run(lib, headers=headers):
            enc = lib.Encoder()
            try:
                return ("ok", enc.encode(headers), _table_shape(enc.header_table))
            except Exception as exc:
                return ("err", _error_shape(exc), _table_shape(enc.header_table))

        assert run(port) == run(original)
