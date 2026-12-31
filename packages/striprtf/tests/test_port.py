"""Exercise the native Rust paths and the original Python fallback."""

import pytest

import oxiport_striprtf as port
from oxiport_striprtf import _fast, striprtf
from oxiport_striprtf.striprtf import remove_pict_groups, rtf_to_text


def test_versions():
    assert port.__version__ == "0.0.35"
    assert port.__oxiport_version__ == "0.1.0"


def test_basic_native_conversion():
    sample = r"{\rtf1\ansi Hello {\b World}!\par}"
    assert _fast.library.convert(sample, "cp1252", "strict", True) == "Hello World!\n"
    assert rtf_to_text(sample) == "Hello World!\n"


def test_tables_special_chars_and_destinations():
    doc = (
        r"{\rtf1\ansi{\*\generator Test}"
        r"A\~B\-C\_D\\E\{F\}G\tab H\emdash I\endash J\bullet K\line "
        "L\\\nM\\\rN"
        r"\par cell1\cell cell2\cell\row{\pict 00112233}}"
    )
    expected = "A\xa0B\xadC\u2011D\\E{F}G\tH\u2014I\u2013J\u2022K\nL\nM\rN\ncell1|cell2|\n"
    assert _fast.library.convert(doc, "cp1252", "strict", True) == expected
    assert rtf_to_text(doc) == expected


def test_unicode_surrogates_and_uc_skips():
    doc = r"{\rtf1\ansi \u8364? \u-10179?\u-8704? \uc2\u65\'e9xZ \uc-1\u66? \uc0\u67? \u?}"
    expected = "€ \ud83d\ude00 AZ B? C? ?"
    assert _fast.library.convert(doc, "cp1252", "strict", True) == expected
    assert rtf_to_text(doc) == expected
    assert len("\ud83d\ude00") == 2


def test_encodings_fonttbl_and_ansicpg():
    doc = (
        r"{\rtf1\ansi\ansicpg1252"
        r"{\fonttbl{\f0\fcharset204 Cyr;}{\f00\fcharset128 JP;}{\f1\fcharset999 Def;}}"
        r"\'e9 \f0\'ef\'f0\'e8\'e2\'e5\'f2 \f00\'82\'a0 \f1\'e9 "
        r"{\*\ansicpg1251}\f2\'e0 \ansicpg99999\'c3\'a9 \ansicpg \'c3\'a9}"
    )
    expected = "é привет あ é \u0430 é é"
    assert _fast.library.convert(doc, "cp1252", "strict", True) == expected
    assert rtf_to_text(doc) == expected


def test_errors_modes_and_decode_failure_fallback():
    bad = r"{\rtf1\'ff}"
    assert _fast.library.convert(bad, "utf-8", "ignore", True) == ""
    assert _fast.library.convert(bad, "utf-8", "replace", True) == "\ufffd"
    assert _fast.library.convert(bad, "utf-8", "strict", True) is None
    with pytest.raises(UnicodeDecodeError) as exc_info:
        rtf_to_text(bad, encoding="utf-8", errors="strict")
    assert exc_info.value.__context__ is None


def test_trailing_text_unmatched_braces_and_unflushed_hex():
    assert rtf_to_text(r"{\rtf1 hi}TRAILING") == "hi"
    assert rtf_to_text(r"LEAD{\rtf1 hi}TAIL") == "LEADhi"
    assert rtf_to_text(r"}hidden{still hidden}") == ""
    assert rtf_to_text(r"{\rtf1 \'e9") == ""
    assert rtf_to_text("{\\rtf1 \\'e9\n") == "é"
    assert rtf_to_text("plain \\") == "plain \\"


def test_remove_pict_groups_native_and_fallback():
    plain = r"{\rtf1\ansi no binary picture}"
    assert remove_pict_groups(plain) is plain
    assert _fast.library.remove_pict_groups(plain) is plain

    with_bin = r"{\rtf1 A{\pict\bin3é€}ignored}B}"
    assert _fast.library.remove_pict_groups(with_bin) == r"{\rtf1 A{B}"
    assert remove_pict_groups(with_bin) == r"{\rtf1 A{B}"

    bad_bin = r"{\rtf1{\pict\bin abc}}"
    assert _fast.library.remove_pict_groups(bad_bin) is None
    with pytest.raises(ValueError) as exc_info:
        remove_pict_groups(bad_bin)
    assert exc_info.value.__context__ is None


def test_hyperlinks_use_python_regex_then_rust_convert():
    doc = r'{\rtf1 {\field{\*\fldinst{HYPERLINK "https://example.com"}}{\fldrslt Example}}\par}'
    assert _fast.library.convert(doc, "cp1252", "strict", True) is None
    assert rtf_to_text(doc) == 'Example("https://example.com")\n'


def test_large_document_uses_detached_phase1():
    body = r"Hello {\b World} \'e9 \u8364?\par " * 1500
    doc = "{\\rtf1\\ansi " + body + "}"
    expected = "Hello World é €\n" * 1500
    assert len(doc) > 32_768
    assert _fast.library.convert(doc, "cp1252", "strict", True) == expected
    assert rtf_to_text(doc) == expected


def test_mutating_lookup_dicts_disables_rust(monkeypatch):
    doc = r"{\rtf1 a\cell b}"
    monkeypatch.setitem(striprtf.specialchars, "cell", "\t")
    assert _fast.library.convert(doc, "cp1252", "strict", True) is None
    assert rtf_to_text(doc) == "a\tb"

    monkeypatch.setitem(striprtf.specialchars, "cell", "|")
    assert _fast.library.convert(doc, "cp1252", "strict", True) == "a|b"

    monkeypatch.setitem(striprtf.charset_map, 0, "utf-8")
    assert _fast.library.convert(doc, "cp1252", "strict", True) is None

    monkeypatch.setitem(striprtf.charset_map, 0, "cp1252")
    monkeypatch.setitem(striprtf.sectionchars, "par", "\r")
    assert _fast.library.convert(doc, "cp1252", "strict", True) is None


@pytest.mark.parametrize(
    "name",
    [
        "PATTERN",
        "HYPERLINKS",
        "FONTTABLE",
        "FONTTABLE_START",
        "BRACE",
        "destinations",
        "specialchars",
        "sectionchars",
        "charset_map",
        "remove_pict_groups",
        "font_table_group",
        "codecs",
        "re",
    ],
)
def test_replaced_module_globals_disable_rust(monkeypatch, name):
    monkeypatch.setattr(striprtf, name, object())
    assert _fast.library.convert(r"{\rtf1 hi}", "cp1252", "strict", True) is None


def test_new_builtin_keeps_rust_and_module_shadow_disables_it(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    assert _fast.library.convert(r"{\rtf1 hi}", "cp1252", "strict", True) == "hi"
    monkeypatch.setattr(striprtf, "chr", lambda n: "X", raising=False)
    assert _fast.library.convert(r"{\rtf1 \u65?}", "cp1252", "strict", True) is None
    assert rtf_to_text(r"{\rtf1 \u65?}") == "X"


def test_declines_unusual_types_surrogates_and_edge_sequences():
    class Sub(str):
        pass

    assert _fast.library.convert(Sub(r"{\rtf1 hi}"), "cp1252", "strict", True) is None
    assert _fast.library.convert(r"{\rtf1 hi}", Sub("cp1252"), "strict", True) is None
    assert _fast.library.convert(r"{\rtf1 hi}", "cp1252", Sub("strict"), True) is None
    assert _fast.library.convert(r"{\rtf1 hi}", "cp1252", "backslashreplace", True) is None
    assert _fast.library.convert("{\\rtf1 \ud800}", "cp1252", "strict", True) is None
    assert _fast.library.convert("{\\rtf1 \\\u0130}", "cp1252", "strict", True) is None
    assert _fast.library.convert("{\\rtf1 \\u\u0660}", "cp1252", "strict", True) is None
    assert _fast.library.convert(r"{\rtf1{\fonttbl\f0\fcharset12;}}", "cp1252", "strict", True) is None
    assert _fast.library.convert(r"{\rtf1\uc x}", "cp1252", "strict", True) is None
    assert _fast.library.convert(r"{\rtf1\u-70000?}", "cp1252", "strict", True) is None
    assert _fast.library.convert(r"{\rtf1\u1114112?}", "cp1252", "strict", True) is None
    assert _fast.library.remove_pict_groups(Sub(r"{\pict\bin1a}")) is None
    assert _fast.library.remove_pict_groups("{\\pict\\bin1\ud800}") is None
    with pytest.raises(TypeError):
        rtf_to_text(r"{\rtf1\uc x}")
    with pytest.raises(ValueError):
        rtf_to_text(r"{\rtf1\u1114112?}")
