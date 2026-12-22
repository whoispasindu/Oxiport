"""Tests specific to the oxiport-json5 port, without json5 installed."""

from __future__ import annotations

import copy
import math
from concurrent.futures import ThreadPoolExecutor

import pytest

import oxiport_json5 as json5
from oxiport_json5 import lib


def test_lone_surrogates_from_escapes() -> None:
    assert json5.loads(r'"\ud800"') == "\ud800"
    assert json5.loads(r'"\udfff"') == "\udfff"
    assert json5.dumps("\ud800") == r'"\ud800"'
    assert json5.dumps("\udfff") == r'"\udfff"'


def test_surrogate_pair_not_joined() -> None:
    value = json5.loads(r'"\ud83d\ude00"')
    assert value == "\ud83d\ude00"
    assert len(value) == 2
    assert [ord(ch) for ch in value] == [0xD83D, 0xDE00]
    assert json5.dumps(value) == r'"\ud83d\ude00"'


def test_non_ascii_error_positions() -> None:
    assert json5.parse('"café" x') == (None, '<string>:1 Unexpected "x" at column 8', 7)
    assert json5.parse('["é",\n"中"!') == (None, '<string>:2 Unexpected "!" at column 4', 9)


def test_non_ascii_valid_positions_and_start() -> None:
    assert json5.parse('  "é😀"  x', consume_trailing=False) == ("é😀", None, 6)
    assert json5.parse("é😀 42", start=3) == (42, None, 5)


def test_parse_sequence_with_start() -> None:
    text = '0 false null "hi" [1, 2] {a: 3}'
    values: list[object] = []
    pos = 0
    while pos < len(text):
        value, err, pos = json5.parse(text, start=pos, consume_trailing=False)
        assert err is None
        values.append(value)
    assert values == [0, False, None, "hi", [1, 2], {"a": 3}]
    assert pos == len(text)


def test_parse_window_over_4096() -> None:
    long_str = "a" * 5000
    text = f'"{long_str}" rest'
    assert json5.parse(text, consume_trailing=False) == (long_str, None, 5002)


def test_parse_window_over_32768_and_error() -> None:
    huge_str = "x" * 40000
    assert json5.parse(f'"{huge_str}" rest', consume_trailing=False) == (huge_str, None, 40002)
    spaces = " " * 5000 + "!"
    assert json5.parse(spaces, consume_trailing=False) == (None, '<string>:1 Unexpected "!" at column 5001', 5000)


def test_object_pairs_hook_wins_and_order() -> None:
    events: list[tuple[str, object]] = []

    def pairs_hook(pairs: list[tuple[str, object]]) -> dict[str, object]:
        events.append(("pairs", list(pairs)))
        return dict(pairs)

    def obj_hook(obj: dict[str, object]) -> dict[str, object]:
        events.append(("obj", obj))
        return obj

    result = json5.loads("{a: {b: 1}, c: 2}", object_pairs_hook=pairs_hook, object_hook=obj_hook)
    assert result == {"a": {"b": 1}, "c": 2}
    assert events == [("pairs", [("b", 1)]), ("pairs", [("a", {"b": 1}), ("c", 2)])]

    events.clear()
    json5.loads("{a: {b: 1}, c: 2}", object_hook=obj_hook)
    assert events == [("obj", {"b": 1}), ("obj", {"a": {"b": 1}, "c": 2})]


def test_number_hooks_normalised_args() -> None:
    calls: list[tuple[str, tuple[object, ...], dict[str, object]]] = []

    def record(kind: str):
        def hook(*args: object, **kwargs: object) -> str:
            calls.append((kind, args, kwargs))
            return f"{kind}:{args[0]}"

        return hook

    result = json5.loads(
        "[+10, -0XaB, +1E5, -Infinity, +NaN]",
        parse_int=record("int"),
        parse_float=record("float"),
        parse_constant=record("const"),
    )
    assert result == ["int:10", "int:-0xaB", "float:1e5", "const:-Infinity", "const:NaN"]
    assert calls == [
        ("int", ("10",), {}),
        ("int", ("-0xaB",), {"base": 16}),
        ("float", ("1e5",), {}),
        ("const", ("-Infinity",), {}),
        ("const", ("NaN",), {}),
    ]


def test_hook_value_error_becomes_parse_error() -> None:
    def bad_int(text: str) -> int:
        raise ValueError(f"bad:{text}")

    assert json5.parse("123 x", consume_trailing=False, parse_int=bad_int) == (None, "bad:123", 3)


def test_hook_key_error_propagates() -> None:
    def bad_hook(obj: dict[str, object]) -> dict[str, object]:
        raise KeyError(obj["missing"])

    with pytest.raises(KeyError, match="missing"):
        json5.parse("{a: 1}", object_hook=bad_hook)


def test_nested_150_loads() -> None:
    value = json5.loads("[" * 150 + "1" + "]" * 150)
    depth = 0
    while isinstance(value, list):
        depth += 1
        value = value[0]
    assert depth == 150
    assert value == 1


def test_nested_100000_raises_recursion_error() -> None:
    with pytest.raises(RecursionError):
        json5.loads("[" * 100000 + "]" * 100000)


def test_circular_list() -> None:
    items: list[object] = [1]
    items.append(items)
    with pytest.raises(ValueError, match="Circular reference detected."):
        json5.dumps(items)
    with pytest.raises(RecursionError):
        json5.dumps(items, check_circular=False)


def test_shared_non_circular_list() -> None:
    shared = [1, 2]
    assert json5.dumps([shared, shared]) == "[[1, 2], [1, 2]]"


def test_list_mutated_during_default() -> None:
    items: list[object] = [object(), 2]
    called = False

    def default(obj: object) -> int:
        nonlocal called
        del obj
        if not called:
            called = True
            items.append(3)
        return 1

    assert json5.dumps(items, default=default) == "[1, 2, 3]"


def test_skipkeys() -> None:
    data: dict[object, object] = {(1, 2): 1, "a": 2, (3, 4): 3}
    with pytest.raises(TypeError):
        json5.dumps(data)
    assert json5.dumps(data, skipkeys=True) == "{a: 2}"
    assert json5.dumps({(1, 2): 1}, skipkeys=True) == "{}"


def test_basic_type_subclasses() -> None:
    class MyStr(str):
        pass

    class MyInt(int):
        def __repr__(self) -> str:
            raise AssertionError("int.__repr__ must be used")

    class MyFloat(float):
        def __repr__(self) -> str:
            raise AssertionError("float.__repr__ must be used")

    assert json5.dumps([MyStr("hi"), MyInt(7), MyFloat(1.5)]) == '["hi", 7, 1.5]'


def test_container_subclasses() -> None:
    class MyDict(dict):
        pass

    class MyList(list):
        pass

    assert json5.dumps(MyDict({"a": MyList([1, 2])})) == "{a: [1, 2]}"


def test_encoder_subclass_override() -> None:
    class Hex(int):
        def __repr__(self) -> str:
            return hex(self)

    class CustomEncoder(json5.JSON5Encoder):
        def encode(self, obj: object, seen: set[int], level: int, *, as_key: bool) -> str:
            if isinstance(obj, Hex):
                return repr(obj)
            return super().encode(obj, seen, level, as_key=as_key)

    assert json5.dumps([20, Hex(20)], cls=CustomEncoder) == "[20, 0x14]"


def test_monkeypatch_encoder_method(monkeypatch: pytest.MonkeyPatch) -> None:
    def hex_int(self: json5.JSON5Encoder, obj: int, *, as_key: bool) -> str:
        del self
        text = hex(obj)
        return f'"{text}"' if as_key else text

    monkeypatch.setattr(json5.JSON5Encoder, "_encode_int", hex_int)
    assert json5.dumps({"n": 26}) == "{n: 0x1a}"


def test_quote_styles() -> None:
    more_double = 'a "b" "c" \'d\''
    equal = "a \"b\" 'c'"
    more_single = "a 'b' 'c' \"d\""
    assert json5.dumps(more_double, quote_style=json5.QuoteStyle.ALWAYS_DOUBLE) == '"a \\"b\\" \\"c\\" \'d\'"'
    assert json5.dumps(more_double, quote_style=json5.QuoteStyle.ALWAYS_SINGLE) == "'a \"b\" \"c\" \\'d\\''"
    assert json5.dumps(more_double, quote_style=json5.QuoteStyle.PREFER_DOUBLE) == "'a \"b\" \"c\" \\'d\\''"
    assert json5.dumps(equal, quote_style=json5.QuoteStyle.PREFER_DOUBLE) == '"a \\"b\\" \'c\'"'
    assert json5.dumps(equal, quote_style=json5.QuoteStyle.PREFER_SINGLE) == "'a \"b\" \\'c\\''"
    assert json5.dumps(more_single, quote_style=json5.QuoteStyle.PREFER_SINGLE) == "\"a 'b' 'c' \\\"d\\\"\""


def test_indent_number_bool_and_text() -> None:
    assert json5.dumps([1], indent=None) == "[1]"
    assert json5.dumps([1], indent=0) == "[\n1,\n]"
    assert json5.dumps([1], indent=-2) == "[\n1,\n]"
    assert json5.dumps([1], indent=2) == "[\n  1,\n]"
    assert json5.dumps([1], indent=False) == "[\n1,\n]"
    assert json5.dumps([1], indent=True) == "[\n 1,\n]"
    assert json5.dumps([1], indent="\t") == "[\n\t1,\n]"
    assert json5.dumps([[1]], indent="..") == "[\n..[\n....1,\n..],\n]"


def test_big_integers() -> None:
    big = 10**100
    assert json5.loads(json5.dumps(big)) == big
    assert json5.loads(json5.dumps(-big)) == -big
    hex_digits = "f" * 40
    assert json5.loads(f"0x{hex_digits}") == int(hex_digits, 16)


def test_nan_and_neg_nan_sign() -> None:
    pos = json5.loads("NaN")
    neg = json5.loads("-NaN")
    assert math.isnan(pos) and math.copysign(1.0, pos) == 1.0
    assert math.isnan(neg) and math.copysign(1.0, neg) == -1.0


def test_threads_reading_and_writing() -> None:
    sample = '{a: 1, b: "café", c: [true, null, 0xff], /* comment */ d: 2.5}'

    def work() -> list[tuple[object, object, str]]:
        out: list[tuple[object, object, str]] = []
        for _ in range(50):
            parsed = json5.parse(sample)
            loaded = json5.loads(sample)
            dumped = json5.dumps(loaded, indent=2)
            out.append((parsed, loaded, dumped))
        return out

    expected = work()
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = [future.result() for future in [pool.submit(work) for _ in range(8)]]
    assert results == [expected] * 8


def test_hooks_that_call_back_forever() -> None:
    text = "[" * 200 + "1" + "]" * 200

    def parse_int(_: str) -> object:
        return json5.loads(text, parse_int=parse_int)

    with pytest.raises(RecursionError):
        json5.loads(text, parse_int=parse_int)


def test_default_that_calls_back_forever() -> None:
    value: object = object()
    for _ in range(199):
        value = {"a": value}

    def default(_: object) -> str:
        return json5.dumps(value, default=default)

    with pytest.raises(RecursionError):
        json5.dumps(value, default=default)


def test_nesting_budget_is_given_back() -> None:
    text = "[" * 200 + "]" * 200
    for _ in range(3):
        with pytest.raises(ValueError):
            json5.loads(text + "x")
        assert json5.dumps(json5.loads(text)) == text


def test_duplicate_key_with_surrogate_in_message() -> None:
    class Key(int):
        def __repr__(self) -> str:
            return "\ud800"

    with pytest.raises(ValueError) as error:
        json5.dumps({"1": 1, Key(1): 2}, quote_keys=True, allow_duplicate_keys=False)
    assert str(error.value) == "duplicate key \ud800"


def test_copies_do_not_look_like_changes_to_the_library():
    copy.copy(json5.JSON5Encoder())
    assert lib._encoder_class._contents.are_same()
    assert lib._parser_class._contents.are_same()
