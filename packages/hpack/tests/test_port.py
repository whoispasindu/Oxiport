"""Exercise the native paths and the original Python fallback."""

import copy
import logging
import pickle
from collections import deque

import pytest

import oxiport_hpack as port
from oxiport_hpack import (
    _fast,
    hpack,
    huffman,
    huffman_constants,
    huffman_table,
    table,
)

REQUEST_HEADERS = [
    (":method", "GET"),
    (":scheme", "https"),
    (":path", "/"),
    (":authority", "www.example.com"),
]
REQUEST_BLOCK = b"\x82\x87\x84\x41\x8c\xf1\xe3\xc2\xe5\xf2:k\xa0\xab\x90\xf4\xff"


def test_versions_and_python_objects():
    assert port.__version__ == "4.2.0"
    assert port.__oxiport_version__ == "0.1.0"
    assert port.Encoder.__module__ == "oxiport_hpack.hpack"
    assert port.Decoder.__module__ == "oxiport_hpack.hpack"
    assert port.HeaderTuple.__module__ == "oxiport_hpack.struct"
    encoder = port.Encoder()
    assert list(vars(encoder)) == ["header_table", "huffman_coder", "table_size_changes"]
    assert isinstance(encoder.header_table.dynamic_entries, deque)
    decoder = port.Decoder()
    assert list(vars(decoder)) == ["header_table", "max_header_list_size", "max_allowed_table_size"]
    encoder.encode(REQUEST_HEADERS)
    for copied in (copy.copy(encoder), copy.deepcopy(encoder), pickle.loads(pickle.dumps(encoder))):
        assert list(copied.header_table.dynamic_entries) == [(b":authority", b"www.example.com")]


def test_huffman_native_encode_and_decode():
    coder = huffman.HuffmanEncoder(
        huffman_constants.REQUEST_CODES,
        huffman_constants.REQUEST_CODES_LENGTH,
    )
    plain = b"www.example.com"
    encoded = b"\xf1\xe3\xc2\xe5\xf2:k\xa0\xab\x90\xf4\xff"
    assert _fast.library.encode_huffman(coder, plain) == encoded
    assert _fast.library.encode_huffman(coder, b"") == b""
    assert _fast.library.decode_huffman(encoded) == plain
    assert _fast.library.decode_huffman(b"") == b""
    assert _fast.library.decode_huffman(b"\xff") is None
    with pytest.raises(port.HPACKDecodingError, match="Incomplete Huffman string"):
        huffman_table.decode_huffman(b"\xff")
    with pytest.raises(port.HPACKDecodingError, match="Invalid Huffman string"):
        huffman_table.decode_huffman(b"\x5f\xff\xff\xff\xff")


def test_huffman_declines_non_default_or_subclasses():
    class MyBytes(bytes):
        pass

    coder = huffman.HuffmanEncoder(
        huffman_constants.REQUEST_CODES,
        huffman_constants.REQUEST_CODES_LENGTH,
    )
    assert _fast.library.decode_huffman(MyBytes(b"\xa8\xeb\x10d\x9c\xbf")) is None
    assert _fast.library.encode_huffman(coder, MyBytes(b"no-cache")) is None
    custom_coder = huffman.HuffmanEncoder(
        list(huffman_constants.REQUEST_CODES),
        list(huffman_constants.REQUEST_CODES_LENGTH),
    )
    assert _fast.library.encode_huffman(custom_coder, b"no-cache") is None
    assert custom_coder.encode(b"no-cache") == b"\xa8\xeb\x10d\x9c\xbf"


def test_decode_native_and_object_identities():
    decoder = port.Decoder()
    first = _fast.library.decode(decoder, REQUEST_BLOCK, True)
    assert first is not None
    assert first == [
        (b":method", b"GET"),
        (b":scheme", b"https"),
        (b":path", b"/"),
        (b":authority", b"www.example.com"),
    ]
    assert type(first[0]) is port.HeaderTuple
    assert first[0][0] is table.HeaderTable.STATIC_TABLE[1][0]
    assert first[0][1] is table.HeaderTable.STATIC_TABLE[1][1]
    assert first[3][0] is table.HeaderTable.STATIC_TABLE[0][0]
    entry_name, entry_val = decoder.header_table.dynamic_entries[0]
    assert first[3][0] is entry_name
    assert first[3][1] is entry_val

    second = _fast.library.decode(decoder, b"\xbe", True)
    assert second is not None
    assert second[0][0] is entry_name
    assert second[0][1] is entry_val


def test_decode_never_indexed_and_table_size_updates():
    decoder = port.Decoder()
    block = b"\x3f\x61\x3f\x61\x10\x06secret\x05value"
    headers = _fast.library.decode(decoder, block, False)
    assert headers == [("secret", "value")]
    assert type(headers[0]) is port.NeverIndexedHeaderTuple
    assert decoder.header_table.maxsize == 128
    assert decoder.header_table.resized is False
    assert list(decoder.header_table.dynamic_entries) == []


def test_decode_declines_all_or_nothing_on_errors():
    decoder = port.Decoder()
    decoder.decode(b"\x40\x03one\x03val")
    before_entries = list(decoder.header_table.dynamic_entries)
    before_size = decoder.header_table._current_size
    before_max = decoder.header_table.maxsize

    bad_utf8 = b"\x40\x03two\x03val\x40\x03bad\x02\xff\xfe"
    assert _fast.library.decode(decoder, bad_utf8, False) is None
    assert list(decoder.header_table.dynamic_entries) == before_entries
    assert decoder.header_table._current_size == before_size
    assert decoder.header_table.maxsize == before_max

    with pytest.raises(port.HPACKDecodingError, match="Unable to decode headers as UTF-8"):
        decoder.decode(bad_utf8, raw=False)
    assert len(decoder.header_table.dynamic_entries) == 3


def test_decode_eviction_and_clear_inside_one_block():
    decoder = port.Decoder()
    decoder.header_table_size = 50
    block = b"\x40\x01a\x01b\x40\x01c\x01d\x40\x01e\x01f"
    headers = _fast.library.decode(decoder, block, False)
    assert headers == [("a", "b"), ("c", "d"), ("e", "f")]
    assert list(decoder.header_table.dynamic_entries) == [(b"e", b"f")]
    assert decoder.header_table._current_size == 34

    clear_block = b"\x40\x10" + b"x" * 16 + b"\x10" + b"y" * 16
    headers = _fast.library.decode(decoder, clear_block, False)
    assert headers == [("x" * 16, "y" * 16)]
    assert list(decoder.header_table.dynamic_entries) == []
    assert decoder.header_table._current_size == 0


def test_encode_native_and_dynamic_name_identity():
    encoder = port.Encoder()
    block, rest = _fast.library.encode(encoder, iter(REQUEST_HEADERS), True)
    assert rest is None
    assert block == REQUEST_BLOCK

    name_a = b"x-custom-name"
    name_b = bytes(bytearray(name_a))
    assert name_a == name_b
    assert name_a is not name_b
    encoder2 = port.Encoder()
    encoder2.encode([(name_a, b"first"), (name_b, b"second")], huffman=False)
    newest, oldest = encoder2.header_table.dynamic_entries
    assert oldest[0] is name_a
    assert newest[0] is name_a


def test_encode_partial_fallback_and_generator_exception():
    encoder = port.Encoder()
    headers = iter([("a", "b"), (123, "num"), ("c", "d")])
    block, rest = _fast.library.encode(encoder, headers, False)
    assert block == b"\x40\x01a\x01b"
    assert list(encoder.header_table.dynamic_entries) == [(b"a", b"b")]
    assert list(rest) == [(123, "num"), ("c", "d")]

    encoder2 = port.Encoder()
    out = encoder2.encode([("a", "b"), (123, "num"), ("c", "d")], huffman=False)
    assert port.Decoder().decode(out) == [("a", "b"), ("123", "num"), ("c", "d")]

    failure = RuntimeError("stream failed")

    def broken():
        yield ("first", "one")
        raise failure

    encoder3 = port.Encoder()
    with pytest.raises(RuntimeError) as caught:
        encoder3.encode(broken(), huffman=False)
    assert caught.value is failure
    assert list(encoder3.header_table.dynamic_entries) == [(b"first", b"one")]


def test_encode_generator_mutating_table_mid_stream():
    encoder = port.Encoder()

    def mutating():
        yield ("first", "one")
        encoder.header_table.maxsize = 0
        yield ("second", "two")

    out = encoder.encode(mutating(), huffman=False)
    assert port.Decoder().decode(out) == [("first", "one"), ("second", "two")]
    assert list(encoder.header_table.dynamic_entries) == []


def test_encode_header_shapes_and_empty_huffman():
    encoder = port.Encoder()
    headers = [
        port.HeaderTuple("x-a", ""),
        port.NeverIndexedHeaderTuple("x-b", ""),
        ["x-c", "v", None],
        ("x-d", "v", True),
        ("x-e", "v", False),
    ]
    block, rest = _fast.library.encode(encoder, iter(headers), True)
    assert rest is None
    decoded = port.Decoder().decode(block)
    assert decoded == [("x-a", ""), ("x-b", ""), ("x-c", "v"), ("x-d", "v"), ("x-e", "v")]
    assert type(decoded[0]) is port.HeaderTuple
    assert type(decoded[1]) is port.NeverIndexedHeaderTuple
    assert type(decoded[2]) is port.HeaderTuple
    assert type(decoded[3]) is port.NeverIndexedHeaderTuple
    assert type(decoded[4]) is port.HeaderTuple


def test_bool_not_int_and_lone_surrogates():
    decoder = port.Decoder()
    decoder.max_header_list_size = True
    assert _fast.library.decode(decoder, b"\x82", False) is None

    encoder = port.Encoder()
    with pytest.raises(UnicodeEncodeError):
        encoder.encode([("bad", "\ud800")], huffman=False)


def test_debug_logging_declines_fast_paths(caplog):
    decoder = port.Decoder()
    encoder = port.Encoder()
    with caplog.at_level(logging.DEBUG, logger="hpack"):
        assert _fast.library.decode(decoder, REQUEST_BLOCK, False) is None
        assert _fast.library.encode(encoder, iter(REQUEST_HEADERS), True) is None
        assert decoder.decode(REQUEST_BLOCK) == REQUEST_HEADERS
    assert any("Decoded" in rec.message for rec in caplog.records)


def test_guards_and_instance_shadowing(monkeypatch):
    decoder = port.Decoder()
    encoder = port.Encoder()

    monkeypatch.setattr(hpack, "INDEX_NEVER", b"\x00")
    assert _fast.library.encode(encoder, iter(REQUEST_HEADERS), True) is None
    monkeypatch.undo()

    monkeypatch.setattr(hpack.Decoder, "_decode_indexed", lambda self, data: (port.HeaderTuple(b"k", b"v"), 1))
    assert _fast.library.decode(decoder, b"\x82", False) is None
    assert decoder.decode(b"\x82") == [("k", "v")]
    monkeypatch.undo()

    encoder.add = lambda header, sensitive, huffman=False: b"\x82"
    assert _fast.library.encode(encoder, iter([("x", "y")]), True) is None
    assert encoder.encode([("x", "y")]) == b"\x82"
    del encoder.add
    assert _fast.library.encode(encoder, iter([(":method", "GET")]), True) == (b"\x82", None)


def test_new_builtin_keeps_native_path(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    assert _fast.library.decode_huffman(b"\xa8\xeb\x10d\x9c\xbf") == b"no-cache"
    assert _fast.library.decode(port.Decoder(), b"\x82", False) == [(":method", "GET")]


def test_large_huffman_detach_path():
    coder = huffman.HuffmanEncoder(
        huffman_constants.REQUEST_CODES,
        huffman_constants.REQUEST_CODES_LENGTH,
    )
    payload = b"cookie=value-0123456789; " * 1000
    encoded = _fast.library.encode_huffman(coder, payload)
    assert encoded is not None
    assert _fast.library.decode_huffman(encoded) == payload
