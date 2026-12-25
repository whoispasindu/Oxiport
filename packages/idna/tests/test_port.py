"""The rules of the port: when the Rust code works, and when the original code has to."""

from __future__ import annotations

import array
import bisect

import pytest

import oxiport_idna
import oxiport_idna.core
import oxiport_idna.idnadata
import oxiport_idna.intranges
import oxiport_idna.uts46data

core = oxiport_idna.core
MUNICH = "m\u00fcnchen.example"


def library():
    return core._fast.library


def rust(name: str, *arguments: object) -> object:
    return getattr(library(), name)(*arguments)


@pytest.mark.parametrize(
    ("name", "arguments", "expected"),
    [
        ("encode", ("www.example.com", False, False, False, False), b"www.example.com"),
        ("encode", (MUNICH, False, False, False, False), b"xn--mnchen-3ya.example"),
        ("encode", ("M\u00dcNCHEN.Example", False, True, True, False), b"xn--mnchen-3ya.example"),
        ("decode", (b"xn--mnchen-3ya.example", False, False, False, False), MUNICH),
        ("alabel", ("m\u00fcnchen",), b"xn--mnchen-3ya"),
        ("ulabel", (bytearray(b"XN--MNCHEN-3YA"),), "m\u00fcnchen"),
        ("check_label", ("\u05e9\u05dc\u05d5\u05dd",), True),
        ("check_bidi", ("abc", False), True),
        ("check_bidi", ("\u05d0\u05d1", True), True),
        ("uts46_remap", ("\u041f.Example", True, False), "\u043f.example"),
    ],
)
def test_rust_does_the_work(name: str, arguments: tuple, expected: object):
    assert rust(name, *arguments) == expected


class Text(str):
    pass


@pytest.mark.parametrize(
    "arguments",
    [
        ("a..b", False, False, False, False),
        (MUNICH, 0, False, False, False),
        (MUNICH, False, False, False, True),
        (Text(MUNICH), False, False, False, False),
        (memoryview(b"example"), False, False, False, False),
        (MUNICH.encode(), False, False, False, False),
        ("a\ud800", False, False, False, False),
    ],
)
def test_rust_leaves_the_rest(arguments: tuple):
    assert rust("encode", *arguments) is None


def test_results_are_shared_like_in_the_original():
    name = "".join(["m\u00fcnchen"])
    assert oxiport_idna.decode(name) is name
    assert oxiport_idna.ulabel(name) is name
    assert oxiport_idna.uts46_remap(name) is name


@pytest.mark.parametrize(
    ("module", "name"),
    [
        (core, "alabel"),
        (core, "check_label"),
        (core, "check_nfc"),
        (core, "valid_label_length"),
        (core, "_punycode"),
        (core, "_max_input_length"),
        (core, "_unicode_dots_re"),
        (core, "intranges_contain"),
        (oxiport_idna.intranges, "_decode_range"),
        (oxiport_idna.intranges, "bisect"),
    ],
)
def test_replaced_names_are_noticed(monkeypatch: pytest.MonkeyPatch, module, name: str):
    arguments = ("M\u00dcNCHEN.example", False, False, False, False)
    lower = (MUNICH, False, False, False, False)
    assert rust("encode", *lower) is not None
    original = getattr(module, name)
    monkeypatch.setattr(module, name, lambda *given, **named: original(*given, **named))
    assert rust("encode", *lower) is None
    monkeypatch.undo()
    assert rust("encode", *lower) is not None
    assert rust("encode", *arguments) is None


@pytest.mark.parametrize("name", ["bidirectional", "category", "normalize", "combining", "name"])
def test_replaced_unicodedata_is_noticed(monkeypatch: pytest.MonkeyPatch, name: str):
    original = getattr(core.unicodedata, name)
    monkeypatch.setattr(core.unicodedata, name, lambda *given: original(*given))
    assert rust("check_label", "m\u00fcnchen") is None
    assert rust("encode", "example", False, False, False, False) == b"example"


def test_new_name_is_noticed(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(core, "len", lambda value: 0, raising=False)
    assert rust("encode", "example", False, False, False, False) is None
    monkeypatch.undo()
    assert rust("encode", "example", False, False, False, False) == b"example"


@pytest.mark.parametrize(
    ("table", "key"),
    [("codepoint_classes", "PVALID"), ("joining_types", "D"), ("scripts", "Greek")],
)
def test_changed_tables_are_noticed(monkeypatch: pytest.MonkeyPatch, table: str, key: str):
    monkeypatch.setitem(getattr(oxiport_idna.idnadata, table), key, ())
    assert rust("check_label", "m\u00fcnchen") is None


def test_changed_table_changes_the_result(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setitem(oxiport_idna.idnadata.codepoint_classes, "PVALID", ())
    with pytest.raises(oxiport_idna.InvalidCodepoint):
        oxiport_idna.check_label("m\u00fcnchen")


def test_array_changed_in_place_is_noticed():
    starts = oxiport_idna.uts46data.uts46_starts
    name = "\u043f\u0440"
    assert rust("uts46_remap", name, True, False) == name
    first = bisect.bisect_right(starts, ord(name[0])) - 1
    for place in (first, first + 1, len(starts)):
        saved = starts[:]
        starts[place:] = array.array(starts.typecode, [ord(name[0]) + place - first, *starts[place + 1 :]])
        try:
            assert rust("uts46_remap", name, True, False) is None
            assert rust("uts46_remap", "\u00fc", True, False) == "\u00fc"
        finally:
            starts[:] = saved
    assert rust("uts46_remap", name, True, False) == name


def test_replaced_uts46_table_is_noticed(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(oxiport_idna.uts46data, "uts46_statuses", b"X" * 20000)
    assert rust("uts46_remap", "\u00fc", True, False) is None
    with pytest.raises(oxiport_idna.InvalidCodepoint):
        oxiport_idna.uts46_remap("\u00fc")


@pytest.mark.parametrize(
    "character",
    ["\u0378", "\U00031350", "\U0002ebf0", "\u0cf3"],
    ids=ascii,
)
def test_code_points_that_versions_disagree_about_are_left_to_python(character: str):
    assert rust("check_label", "a" + character) is None


def test_warning_points_at_the_caller():
    with pytest.warns(DeprecationWarning) as seen:
        oxiport_idna.encode("example", transitional=True)
    assert seen[0].filename == __file__


@pytest.mark.parametrize("unit", ["a.", "\u00fc", "\u200c", "\u30fb", "\ufdfa", "xn--"])
def test_long_input_is_turned_down_at_once(unit: str):
    name = unit * 100_000
    for call in (oxiport_idna.encode, oxiport_idna.decode, oxiport_idna.uts46_remap, oxiport_idna.check_label):
        with pytest.raises(oxiport_idna.IDNAError):
            call(name)


def test_threads():
    from concurrent.futures import ThreadPoolExecutor

    with ThreadPoolExecutor(8) as pool:
        results = set(pool.map(oxiport_idna.encode, [MUNICH] * 2000))
    assert results == {b"xn--mnchen-3ya.example"}
