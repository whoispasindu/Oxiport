"""Benchmarks covering short notes, letters, tables, links, large docs, and pictures."""

import pytest

from oxiport_striprtf import striprtf as port


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("striprtf.striprtf")


def _short_note():
    body = (
        r"{\rtf1\ansi\deff0{\fonttbl{\f0\fcharset0 Arial;}}"
        r"Meeting notes: review the quarterly release plan and confirm the "
        r"deployment window for Friday afternoon. Follow up with Alice and "
        r"Bob about the final test results.\par Thanks, Team.\par}"
    )
    return body


def _letter_14kb():
    para = (
        r"{\b Dear Colleague,} please review the attached caf\'e9 report for "
        r"the Q4 budget of \u8364?12,450 and confirm our r\'e9sum\'e9 notes "
        r"before Friday.\par "
    )
    return r"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0\fcharset0 Times;}}" + para * 90 + "}"


def _table_500_rows():
    row = r"\trowd\cellx1000\cellx2000\cellx3000 Item %d\cell Description %d\cell 42.00\cell\row "
    rows = "".join(row % (i, i) for i in range(500))
    return r"{\rtf1\ansi " + rows + "}"


def _hyperlinks():
    para = (
        r'See {\field{\*\fldinst{HYPERLINK "https://example.com/item/%d"}}'
        r"{\fldrslt item %d}} for details.\par "
    )
    return r"{\rtf1\ansi " + "".join(para % (i, i) for i in range(100)) + "}"


def _document_500kb():
    para = (
        r"This paragraph contains ordinary RTF text with {\b bold} and {\i italic} "
        r"formatting, plus a bullet \bullet  and dash \emdash  to simulate a long "
        r"plain-text medical or legal document without binary attachments.\par "
    )
    return r"{\rtf1\ansi\ansicpg1252 " + para * 2300 + "}"


def _pict_hex_100kb():
    hex_data = ("0123456789abcdef" * 4 + "\n") * 1550
    return r"{\rtf1\ansi Before image.\par{\pict\pngblip " + hex_data + r"}After image.\par}"


def _pict_bin(payload):
    chunk = r"{\pict\bin8000" + payload + r"}"
    return r"{\rtf1\ansi Header.\par " + (chunk + r"Between.\par ") * 8 + r"Footer.\par}"


CASES = {
    "short_note": _short_note(),
    "letter_14kb": _letter_14kb(),
    "table_500_rows": _table_500_rows(),
    "hyperlinks": _hyperlinks(),
    "doc_500kb": _document_500kb(),
    "pict_hex_100kb": _pict_hex_100kb(),
    "pict_bin": _pict_bin("A" * 8000),
    "pict_bin_accents": _pict_bin("AéAA" * 2000),
}


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize("case", list(CASES))
def test_bench(benchmark, original, which, case):
    module = port if which == "port" else original
    doc = CASES[case]
    benchmark(module.rtf_to_text, doc)
