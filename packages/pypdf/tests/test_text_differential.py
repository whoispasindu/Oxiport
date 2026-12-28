"""Random comparison of text with upstream pypdf."""

from __future__ import annotations

import random
from types import ModuleType
from typing import Any

import pytest

from oxiport_pypdf import _fast
from packages.pypdf.tests.test_differential import _assert_same, _show_value


@pytest.mark.parametrize("seed", range(4))
def test_text_helpers_differential(original: ModuleType, caplog: pytest.LogCaptureFixture, seed: int) -> None:
    """Compares mult, orient, crlf_space_check and get_display_str bit-for-bit against original."""
    rng = random.Random(seed + 90)
    scalars: list[int | float] = [
        -100.0,
        -12.5,
        -1e-6,
        -1e-7,
        -0.0,
        0.0,
        1e-7,
        1e-6,
        0.5,
        1.0,
        12.0,
        72.3,
        0,
        1,
        -1,
        5,
        float("nan"),
    ]
    crlf_hits = 0

    for _ in range(40):
        m = [rng.choice(scalars) for _ in range(6)]
        n = [rng.choice(scalars) for _ in range(6)]
        _assert_same(original, caplog, lambda lib, a=m, b=n: _show_value(lib._text_extraction.mult(a, b)))
        _assert_same(original, caplog, lambda lib, a=m: _show_value(lib._text_extraction.orient(a)))

        cm_p = [rng.choice([1.0, 0.0, -1.0, 2.0, 0.5]) for _ in range(6)]
        tm_p = [rng.choice([1.0, 0.0, -1.0, 10.0, 20.5, 100.0]) for _ in range(6)]
        cm_c = [rng.choice([1.0, 0.0, -1.0, 2.0, 0.5]) for _ in range(6)]
        tm_c = [rng.choice([1.0, 0.0, -1.0, 10.0, 20.5, 100.0, 120.0]) for _ in range(6)]
        orientations = rng.choice([(0, 90, 180, 270), (0,), (0, 180)])
        text = rng.choice(["", "Hello", "Hello ", "Line\n"])
        output = rng.choice(["", "Prev", "Prev\n", "Prev "])
        font_size = rng.choice([12.0, 10.0, 8.5, 0.0])
        str_widths = rng.choice([0.0, 5.0, 25.0])
        spacewidth = rng.choice([0.0, 3.0, 4.5])
        str_height = rng.choice([12.0, 10.0, 0.0])
        line_span = rng.choice([None, (5, 10.0, 20.0), (4, 0.0, 50.0)])
        use_visitor = rng.random() < 0.25

        crlf_probe = _fast.library.text_crlf_space_check(
            (text, output),
            ((cm_p, tm_p), (cm_c, tm_c), (cm_p, tm_p)),
            orientations,
            (font_size, str_widths, spacewidth, str_height),
            line_span,
            use_visitor,
        )
        if crlf_probe is not None:
            crlf_hits += 1

        def run_crlf(
            lib: ModuleType,
            t: str = text,
            cp: list[float] = cm_p,
            tp: list[float] = tm_p,
            cc: list[float] = cm_c,
            tc: list[float] = tm_c,
            orients: tuple[int, ...] = orientations,
            out: str = output,
            fs: float = font_size,
            sw: float = str_widths,
            spw: float = spacewidth,
            sh: float = str_height,
            ls: tuple[int, float, float] | None = line_span,
            vis: bool = use_visitor,
        ) -> Any:
            seen: list[Any] = []
            cb = (lambda a, b, c, d, e: seen.append((a, b, c, d, e))) if vis else None
            res = lib._text_extraction.crlf_space_check(
                t, (cp, tp), (cc, tc), (cp, tp), None, orients, out, fs, cb, sw, spw, sh, ls
            )
            return _show_value(res), _show_value(seen)

        _assert_same(original, caplog, run_crlf)

        alphabet = ["A", "b", " ", ":", "-", "1", "\u05d0", "\u05d1", "\u0627", "fi", "\u0627\u0628", ""]
        chars = [rng.choice(alphabet) for _ in range(rng.randrange(0, 12))]
        start_text = rng.choice(["", "Hi ", "\u05d0"])
        rtl_dir = rng.choice([False, True])
        custom = rng.choice([("", "", ""), ("A", "Z", ":")])
        vis_disp = rng.random() < 0.25

        def run_disp(
            lib: ModuleType,
            st: str = start_text,
            ch: list[str] = chars,
            rtl: bool = rtl_dir,
            cust: tuple[str, str, str] = custom,
            vis: bool = vis_disp,
        ) -> Any:
            seen: list[Any] = []
            cb = (lambda a, b, c, d, e: seen.append((a, b, c, d, e))) if vis else None

            class DummyFont:
                def get_unicode_characters(self, _codes: str) -> list[str]:
                    return list(ch)

            lib._text_extraction.set_custom_rtl(cust[0], cust[1], cust[2])
            ident = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
            try:
                res = lib._text_extraction.get_display_str(st, ident, ident, None, DummyFont(), "", 12.0, rtl, cb)
            finally:
                lib._text_extraction.set_custom_rtl("", "", "")
            return _show_value(res), _show_value(seen)

        _assert_same(original, caplog, run_disp)

    assert crlf_hits > 10
