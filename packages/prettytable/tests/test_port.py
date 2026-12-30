"""Tests of the port alone, without the original library installed."""

from __future__ import annotations

import copy
import csv
import datetime
import html
import pickle
import threading
import time
from pathlib import Path
from typing import Any

import pytest
import tomllib
import wcwidth

import oxiport_prettytable as port
from oxiport_prettytable import HRuleStyle, PrettyTable, TableStyle, VRuleStyle, _fast
from oxiport_prettytable.colortable import ColorTable, Themes

PYPROJECT = Path(__file__).resolve().parents[1] / "pyproject.toml"


def sample_table() -> PrettyTable:
    """Builds a small ordinary table with mixed scalar types."""
    table = PrettyTable(["Name", "Count", "Ratio", "Flag", "Note"])
    table.add_rows(
        [
            ["Ada", 10, 1.5, True, None],
            ["Bob", -3, 0.25, False, "ok"],
            ["Cy", 0, 2.0, True, "hi\tthere"],
        ]
    )
    return table


def test_metadata_attributes() -> None:
    """Checks original and port version attributes."""
    data = tomllib.loads(PYPROJECT.read_text(encoding="utf-8"))
    assert port.__oxiport_version__ == data["project"]["version"]
    assert port.__version__ == "3.19.0"


def test_rust_handles_ordinary_calls(fast_calls: list) -> None:
    """Checks that every method of _fast.library accepts ordinary inputs."""
    table = sample_table()
    options = table._get_options({})
    rows = table._get_rows(options)
    dividers = table._get_dividers(options)

    text = _fast.library.text_table(table, options, rows, dividers)
    assert isinstance(text, str) and "Ada" in text
    assert table._widths == [4, 5, 5, 5, 13]
    assert table._hrule == "+------+-------+-------+-------+---------------+"

    assert "<table>" in table.get_html_string()
    assert 'frame="box"' in table.get_html_string(format=True)
    assert r"\begin{tabular}" in table.get_latex_string()
    assert r"\hline" in table.get_latex_string(format=True)
    assert '{| class="wikitable"' in table.get_mediawiki_string()
    assert "Name,Count,Ratio,Flag,Note\r\n" in table.get_csv_string()

    batch = PrettyTable(["A", "B"])
    assert _fast.library.add_rows(batch, [[1, 2], [3, 4]], True) is True
    assert batch.rows == [[1, 2], [3, 4]] and batch.dividers == [False, True]

    assert fast_calls == [
        ("add_rows", True),
        ("text_table", True),
        ("html_body", True),
        ("html_body", True),
        ("latex_body", True),
        ("latex_body", True),
        ("mediawiki_body", True),
        ("csv_body", True),
        ("add_rows", True),
    ]


def test_declines_subclasses_and_colortable() -> None:
    """Checks that ColorTable and user subclasses decline cleanly."""

    class OwnTable(PrettyTable):
        pass

    for cls in (ColorTable, OwnTable):
        table = cls(["A", "B"])
        table.add_row([1, 2])
        options = table._get_options({})
        rows = table._get_rows(options)
        dividers = table._get_dividers(options)
        assert _fast.library.text_table(table, options, rows, dividers) is None
        assert _fast.library.add_rows(table, [[3, 4]], False) is None
        assert "1" in table.get_string()

    colored = ColorTable(["A"], theme=Themes.OCEAN)
    colored.add_row(["x"])
    assert "\x1b[0m" in colored.get_string()


def test_declines_unusual_cells_and_custom_format() -> None:
    """Checks that custom_format, non-ordinary cells, and lone surrogates decline."""

    class OwnStr(str):
        pass

    class OwnInt(int):
        pass

    for bad_cell in (OwnStr("x"), OwnInt(1), datetime.date(2025, 1, 1), "\ud800", [1, 2]):
        table = PrettyTable(["A"])
        table.add_row([bad_cell])
        options = table._get_options({})
        rows = table._get_rows(options)
        dividers = table._get_dividers(options)
        assert _fast.library.text_table(table, options, rows, dividers) is None
        assert isinstance(table.get_string(), str)

    custom = PrettyTable(["A"])
    custom.custom_format["A"] = lambda field, val: f"[{val}]"
    custom.add_row([1])
    options = custom._get_options({})
    rows = custom._get_rows(options)
    assert _fast.library.text_table(custom, options, rows, custom._get_dividers(options)) is None
    assert "[1]" in custom.get_string()


def test_monkeypatch_guards(monkeypatch: pytest.MonkeyPatch, fast_calls: list) -> None:
    """Checks that monkeypatching methods or helper modules is detected and used."""
    table = sample_table()
    options = table._get_options({})
    rows = table._get_rows(options)
    dividers = table._get_dividers(options)

    called: list[str] = []
    orig_justify = PrettyTable._justify

    def custom_justify(self: PrettyTable, text: str, width: int, align: Any) -> str:
        called.append(text)
        return orig_justify(self, text, width, align)

    with monkeypatch.context() as patch:
        patch.setattr(PrettyTable, "_justify", custom_justify)
        assert _fast.library.text_table(table, options, rows, dividers) is None
        assert "Ada" in table.get_string() and "Ada" in called
    assert _fast.library.text_table(table, options, rows, dividers) is not None

    with monkeypatch.context() as patch:
        orig_escape = html.escape
        patch.setattr(html, "escape", lambda s, quote=True: orig_escape(s, quote=quote).upper())
        assert "ADA" in table.get_html_string()
        assert fast_calls[-1] == ("html_body", False)
    assert "Ada" in table.get_html_string()
    assert fast_calls[-1] == ("html_body", True)

    with monkeypatch.context() as patch:
        orig_width = wcwidth.width
        patch.setattr(wcwidth, "width", lambda s: orig_width(s))
        assert _fast.library.text_table(table, options, rows, dividers) is None
    assert _fast.library.text_table(table, options, rows, dividers) is not None

    with monkeypatch.context() as patch:
        orig_writer = csv.writer
        patch.setattr(csv, "writer", lambda *a, **kw: orig_writer(*a, **kw))
        assert "Ada" in table.get_csv_string()
        assert fast_calls[-1] == ("csv_body", False)
    assert "Ada" in table.get_csv_string()
    assert fast_calls[-1] == ("csv_body", True)


def test_instance_method_override_declines() -> None:
    """Checks that assigning a method directly on an instance is noticed."""
    table = sample_table()
    table._format_value = lambda field, value: f"*{value}*"  # type: ignore[method-assign]
    options = table._get_options({})
    rows = table._get_rows(options)
    assert _fast.library.text_table(table, options, rows, table._get_dividers(options)) is None
    assert "*Ada*" in table.get_string()


def test_copy_and_pickle() -> None:
    """Checks shallow copy, deepcopy, and pickle round-trip of PrettyTable."""
    table = sample_table()
    table.set_style(TableStyle.SINGLE_BORDER)
    table.title = "Items"
    table.align["Count"] = "r"
    expected = table.get_string()

    cloned = table.copy()
    assert type(cloned) is PrettyTable and cloned.get_string() == expected

    shallow = copy.copy(table)
    assert type(shallow) is PrettyTable and shallow.get_string() == expected

    table.sort_key = len
    table.row_filter = bool
    restored = pickle.loads(pickle.dumps(table, protocol=1))
    assert type(restored) is PrettyTable and restored.get_string() == table.get_string()


def test_threads() -> None:
    """Checks rendering large tables concurrently in 8 threads."""
    table = PrettyTable(["ID", "Name", "Score", "Ratio"])
    table.add_rows([[i, f"row-{i}", i * 3, i * 0.5] for i in range(400)])
    expected_text = table.get_string()
    expected_html = table.get_html_string(format=True)
    results: list[Any] = [None] * 8
    errors: list[Exception] = []

    def work(slot: int) -> None:
        try:
            local = PrettyTable(["ID", "Name", "Score", "Ratio"])
            local.add_rows([[i, f"row-{i}", i * 3, i * 0.5] for i in range(400)])
            results[slot] = (local.get_string(), local.get_html_string(format=True))
        except Exception as err:
            errors.append(err)

    threads = [threading.Thread(target=work, args=(index,)) for index in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert errors == [] and results == [(expected_text, expected_html)] * 8


def test_large_table_time_limit() -> None:
    """Checks rendering a 1,500-row table finishes well within a generous limit."""
    table = PrettyTable(["ID", "City", "Population", "Rainfall"])
    rows = [[i, f"City {i}", i * 1000 + 7, round(i * 0.37, 2)] for i in range(1500)]
    start = time.perf_counter()
    table.add_rows(rows)
    text = table.get_string()
    html_out = table.get_html_string()
    csv_out = table.get_csv_string()
    elapsed = time.perf_counter() - start
    assert "City 1499" in text and "<td>City 1499</td>" in html_out and "City 1499" in csv_out
    assert elapsed < 5.0


def test_styles_and_rules_fast_path() -> None:
    """Checks all built-in styles and rule combinations run in Rust."""
    for style in TableStyle:
        if style == TableStyle.RANDOM:
            continue
        table = sample_table()
        table.set_style(style)
        table.title = "Summary\n2026"
        options = table._get_options({})
        rows = table._get_rows(options)
        dividers = table._get_dividers(options)
        assert _fast.library.text_table(table, options, rows, dividers) == table.get_string()

    for hrule in HRuleStyle:
        for vrule in VRuleStyle:
            table = sample_table()
            table.hrules = hrule
            table.vrules = vrule
            options = table._get_options({})
            rows = table._get_rows(options)
            dividers = table._get_dividers(options)
            assert _fast.library.text_table(table, options, rows, dividers) == table.get_string()


def test_none_format_with_a_line_break() -> None:
    """A replacement for `None` can take several lines."""
    table = PrettyTable(["a", "b"])
    table.none_format["a"] = "not\nhere"
    table.add_rows([[None, 1], ["x", 2]])
    assert table.get_string() == "\n".join(
        [
            "+------+---+",
            "|  a   | b |",
            "+------+---+",
            "| not  | 1 |",
            "| here |   |",
            "|  x   | 2 |",
            "+------+---+",
        ]
    )
