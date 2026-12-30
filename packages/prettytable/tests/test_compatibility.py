"""Compares public entry points and callback ordering with upstream."""

from __future__ import annotations

import csv
import io
import pickle
import traceback
from types import ModuleType
from typing import Any

import pytest
import wcwidth.textwrap

import oxiport_prettytable as port


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_pickle_protocols(original: ModuleType, protocol: int) -> None:
    """Compares successful round trips and the upstream dictionary restore error."""

    def roundtrip(lib):
        table = lib.PrettyTable(["A"], sort_key=len, row_filter=bool)
        table.add_row([1])
        try:
            restored = pickle.loads(pickle.dumps(table, protocol=protocol))
        except AttributeError as error:
            return type(error), str(error)
        return restored.get_string(), tuple(vars(restored)), type(restored) is type(table)

    assert roundtrip(port) == roundtrip(original)


@pytest.mark.parametrize("kind", ["html", "latex", "mediawiki", "csv"])
@pytest.mark.parametrize("formatted", [False, True])
def test_row_callback_order(original: ModuleType, kind: str, formatted: bool) -> None:
    """Checks errors and snapshots built before the row callback runs."""

    def render(lib, callback_raises):
        events = []

        class Attr(str):
            def replace(self, old, new, count=-1):
                events.append("escape")
                return super().replace(old, new, count)

        table = lib.PrettyTable(["A"], title=Attr("Before"), format=formatted)
        table.add_row([1])

        def filter_row(row):
            events.append(("filter", row[0]))
            table.title = "After"
            if callback_raises:
                raise LookupError("filter")
            return True

        kwargs = {"row_filter": filter_row}
        if kind == "csv":
            kwargs["delimiter"] = "\ud800"
        try:
            result = getattr(table, f"get_{kind}_string")(**kwargs)
        except Exception as error:
            frames = traceback.extract_tb(error.__traceback__)
            result = (type(error), str(error), [frame.name for frame in frames])
        return result, events, table.title

    for callback_raises in (False, True):
        assert render(port, callback_raises) == render(original, callback_raises)


@pytest.mark.parametrize("kind", ["html", "latex", "mediawiki", "csv"])
def test_export_prefix_errors_precede_callbacks(original: ModuleType, kind: str) -> None:
    """Checks that exporting invalid markup or CSV setup does not consume rows."""

    def render(lib):
        events = []
        table = lib.PrettyTable(["A"])
        table.add_row([1])

        def filter_row(row):
            events.append(row)
            return True

        class BadTitle(str):
            def __format__(self, spec):
                raise ValueError("title")

        kwargs: dict[str, Any] = {"row_filter": filter_row}
        if kind == "html":
            table._attributes = {"class": object()}
        elif kind == "latex":
            table._align.clear()
        elif kind == "mediawiki":
            table._title = BadTitle("title")
        else:
            kwargs["delimiter"] = "too long"
        with pytest.raises((AttributeError, KeyError, TypeError, ValueError)) as info:
            getattr(table, f"get_{kind}_string")(**kwargs)
        return type(info.value), str(info.value), events

    assert render(port) == render(original)


def test_batch_alias_and_partial_errors(original: ModuleType) -> None:
    """Checks row copying, shared cell identity and the rows left by a partial failure."""

    def run(lib):
        cell = object()
        table = lib.PrettyTable(["A"])
        table.add_rows([[cell], [2]])
        rows = table._rows
        dividers = table._dividers
        table.add_rows(rows, divider=True)
        with pytest.raises(ValueError) as info:
            table.add_rows([[3], [4, 5], [6]])
        return (
            [row[0] is cell for row in rows],
            len({id(row) for row in rows}),
            table._rows is rows,
            table._dividers is dividers,
            dividers,
            str(info.value),
        )

    assert run(port) == run(original)


def test_csv_delimiters(original: ModuleType) -> None:
    """Compares default writer options, including unusual delimiters and line ends."""
    for delimiter in (",", "\t", ";", "界", "\x00", "\r", "\n", '"', "\ud800"):

        def write(lib, delimiter=delimiter):
            table = lib.PrettyTable(["A"])
            table.add_rows([[""], ['a,"b"\r\nc'], [delimiter]])
            try:
                return table.get_csv_string(delimiter=delimiter)
            except (TypeError, ValueError, csv.Error) as error:
                return type(error), str(error)

        assert write(port) == write(original)


def test_from_csv_does_not_close_input(original: ModuleType) -> None:
    """Compares reader position and file identity after parsing."""

    def read(lib):
        fp = io.StringIO('A,B\r\n0,"hello\r\nworld"\r\n', newline="")
        table = lib.from_csv(fp)
        return vars(table)["_rows"], fp.tell(), fp.closed

    assert read(port) == read(original)


@pytest.mark.parametrize("case", ["zero width", "empty title"])
def test_text_errors(original: ModuleType, case: str) -> None:
    """Checks the error and table state left after rendering fails."""

    def render(lib):
        if case == "zero width":
            table = lib.PrettyTable(["A"], header=False)
            table.max_width["A"] = 0
            table.add_row(["hello"])
        else:
            table = lib.PrettyTable(title="Too wide")
        with pytest.raises((IndexError, ValueError)) as info:
            table.get_string()
        return type(info.value), str(info.value), table._widths, vars(table).get("_hrule")

    assert render(port) == render(original)


@pytest.mark.parametrize("zero_width", [False, True])
def test_hyperlink_ids_are_requested_in_order(
    original: ModuleType, monkeypatch: pytest.MonkeyPatch, zero_width: bool
) -> None:
    """Supplies sequential IDs to reveal duplicate or reordered wrapping."""

    def render(lib):
        ids = []

        def next_id():
            ids.append(f"{len(ids):08x}")
            return ids[-1]

        with monkeypatch.context() as patch:
            patch.setattr(wcwidth.textwrap.SequenceTextWrapper, "_next_hyperlink_id", staticmethod(next_id))
            table = lib.PrettyTable(["A", "B"], header=not zero_width)
            table.max_width = 4
            links = [f"\x1b]8;;https://example.org/{n}\x1b\\label {n} text\x1b]8;;\x1b\\" for n in range(6)]
            table.add_rows([links[:2], links[2:4], links[4:]])
            if zero_width:
                table.max_width["B"] = 0
                with pytest.raises(ValueError) as info:
                    table.get_string()
                result = str(info.value)
            else:
                result = table.get_string()
        assert ids
        return result, ids

    assert render(port) == render(original)


def test_paginate_sort_slice_and_overrides(original: ModuleType) -> None:
    """Compares paginate, slicing, sortby, row_filter, and per-call option overrides."""

    def work(lib: ModuleType) -> list[Any]:
        table = lib.PrettyTable(["Name", "Val", "Score"])
        table.add_rows(
            [
                ["c", 3, 1.5],
                ["a", 1, 2.5],
                ["b", 2, 0.5],
                ["d", 4, 3.5],
                ["e", 5, 4.5],
            ]
        )
        return [
            table.paginate(page_length=2),
            table[1:4].get_string(),
            table.get_string(sortby="Name", reversesort=True),
            table.get_string(row_filter=lambda row: row[1] % 2 == 1),
            table.get_string(vertical_char="!", horizontal_char="~", border=True),
            table.get_string(fields=[]),
            table.get_mediawiki_string(fields=[]),
            table.get_csv_string(fields=["Name"]),
        ]

    assert work(original) == work(port)
