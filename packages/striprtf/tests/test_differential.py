"""Compare outputs and exceptions against striprtf on random and edge-case inputs."""

import random
from pathlib import Path

import pytest

from oxiport_striprtf import striprtf as port

SAMPLES_RTF = Path(__file__).parent / "upstream" / "samples" / "tests" / "rtf"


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


def _run(fn, *args, **kwargs):
    try:
        return ("ok", fn(*args, **kwargs))
    except Exception as exc:
        return ("err", _error_shape(exc))


def _random_rtf(rng):
    pieces = [
        "{",
        "}",
        r"\rtf1",
        r"\ansi",
        r"\b ",
        r"\par ",
        r"\cell ",
        r"\row ",
        r"\tab ",
        r"\line ",
        r"\~",
        r"\-",
        r"\_",
        r"\\",
        r"\{",
        r"\}",
        r"\*",
        "\\\n",
        "\\\r",
        "\n",
        "\r\n",
        "\\",
        r"\'e9",
        r"\'82\'a0",
        r"\'ff",
        r"\'zz",
        r"\'",
        r"\u8364?",
        r"\u-10179?\u-8704?",
        r"\u-65536?",
        r"\u-70000?",
        r"\u1114112?",
        r"\u?",
        r"\uc0 ",
        r"\uc1 ",
        r"\uc2 ",
        r"\uc-1 ",
        r"\uc ",
        r"\f0 ",
        r"\f00 ",
        r"\f1 ",
        r"\f ",
        r"\deff0 ",
        r"\ansicpg1252 ",
        r"\ansicpg1251 ",
        r"\ansicpg99999 ",
        r"\ansicpg ",
        r"{\fonttbl{\f0\fcharset128 MS;}{\f1\fcharset204 Cyr;}{\f00\fcharset0 A;}}",
        r"{\fonttbl\f0\fcharset12;}",
        r"{\colortbl;\red0\green0\blue0;}",
        r"{\pict 0123abcd}",
        r"{\pict\bin3é€}x}",
        r"{\pict\bin}",
        r'{\field{\*\fldinst{HYPERLINK "https://example.com"}}{\fldrslt link}}',
        r'{\FIELD{\*\fldinst{HYPERLINK "https://example.com"}}{\fldrslt LINK}}',
        "{\\f\u0130eld{x}}",
        "\\\u0130",
        "\\abc\u212a",
        "\\u\u0660",
        "\\u-\u0660",
        "\\" + "a" * 35,
        r"\foo-12345678901",
        r"\foo- ",
        "Hello ",
        "café ",
        "日本語",
        "\ud800",
    ]
    body = "".join(rng.choice(pieces) for _ in range(rng.randrange(1, 35)))
    if rng.randrange(2):
        return r"{\rtf1" + body + "}"
    return body


@pytest.mark.parametrize("seed", [1, 17, 42, 99, 2026])
def test_random_rtf(seed, original):
    rng = random.Random(seed)
    encodings = ["cp1252", "utf-8", "cp1251", "latin-1", "unknown_codec"]
    errors_list = ["strict", "ignore", "replace", "backslashreplace"]
    for _ in range(120):
        doc = _random_rtf(rng)
        encoding = rng.choice(encodings)
        errors = rng.choice(errors_list)
        assert _run(port.rtf_to_text, doc, encoding=encoding, errors=errors) == _run(
            original.rtf_to_text, doc, encoding=encoding, errors=errors
        )
        assert _run(port.remove_pict_groups, doc) == _run(original.remove_pict_groups, doc)


@pytest.mark.parametrize(
    ("text", "encoding", "errors"),
    [
        ("", "cp1252", "strict"),
        ("plain text", "cp1252", "strict"),
        (r"{\rtf1 \'e9", "cp1252", "strict"),
        ("{\\rtf1 \\'e9\n", "cp1252", "strict"),
        (r"{\rtf1 \u-10179?\u-8704?}", "cp1252", "strict"),
        (r"{\rtf1{\fonttbl\f0\fcharset12;}a}", "cp1252", "strict"),
        (r"{\rtf1{\fonttbl\f0\fcharset0\nArial;}\f0\'e9}", "cp1252", "strict"),
        (r"{\rtf1{\fonttbl\f0 \f1\fcharset128 MS;}\f0\'82\'a0}", "cp1252", "strict"),
        (r"{\rtf1{\fonttbl\f0\fcharset1234567890123456789 A;}hi}", "cp1252", "strict"),
        ("{\\rtf1{\\pict\\bin\u0662ab}x}", "cp1252", "strict"),
        (r"{\rtf1{\pict\bin9999999999999999999}x}", "cp1252", "strict"),
        (r"{\rtf1\ansicpg1251{\fonttbl{\f0\fcharset999 X;}}\f0\'e0}", "cp1252", "strict"),
        (r"{\rtf1\'ff}", "utf-8", "strict"),
        (r"{\rtf1\'ff}", "utf-8", "ignore"),
        (r"{\rtf1\'ff}", "utf-8", "replace"),
        (r"{\rtf1\'ff}", "utf-8", "backslashreplace"),
        (r"{\rtf1\'e9}", "no_such_encoding", "strict"),
        (r"{\rtf1 hi}", "no_such_encoding", "strict"),
        (None, "cp1252", "strict"),
        (b"{\\rtf1 hi}", "cp1252", "strict"),
    ],
)
def test_edge_cases(text, encoding, errors, original):
    assert _run(port.rtf_to_text, text, encoding=encoding, errors=errors) == _run(
        original.rtf_to_text, text, encoding=encoding, errors=errors
    )


def test_fetched_sample_files(original):
    if not SAMPLES_RTF.is_dir():
        pytest.skip("upstream sample files not fetched")
    for path in sorted(SAMPLES_RTF.glob("*.rtf")):
        raw = path.read_text(encoding="latin-1")
        for errors in ("strict", "ignore", "replace"):
            assert _run(port.rtf_to_text, raw, errors=errors) == _run(original.rtf_to_text, raw, errors=errors)
