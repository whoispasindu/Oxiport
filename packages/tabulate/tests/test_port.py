"""Parts of the port that the upstream tests do not cover."""

from __future__ import annotations

import collections
import math
import threading
from typing import Any

import pytest

import oxiport_tabulate as port
from oxiport_tabulate import tabulate

ROWS = [["spam", 41.9999, None], ["eggs", "451.0", 3]]
HEADERS = ["name", "price", "count"]


class Recorder:
    """Passes tables on to Rust, and notes whether Rust drew them."""

    def __init__(self, library: Any) -> None:
        self.library = library
        self.drawn: list[bool] = []

    def draw(self, *arguments: Any) -> str | bool | None:
        table = self.library.draw(*arguments)
        self.drawn.append(isinstance(table, str))
        return table

    def draw_rows(self, *arguments: Any) -> str | bool:
        table = self.library.draw_rows(*arguments)
        self.drawn.append(isinstance(table, str))
        return table


@pytest.fixture
def recorder():
    names = vars(port)
    recorder = names["_library"] = Recorder(names["_library"])
    yield recorder
    names["_library"] = recorder.library


@pytest.mark.parametrize("name", port.tabulate_formats)
def test_rust_draws_every_format(recorder: Recorder, name: str):
    assert tabulate(ROWS, HEADERS, tablefmt=name)
    assert recorder.drawn == [True]


@pytest.mark.parametrize(
    ("data", "options"),
    [
        (ROWS, {"floatfmt": (".1f", ".2f"), "intfmt": ",", "missingval": "?"}),
        (ROWS, {"colalign": ("right", "left"), "maxcolwidths": [3, None]}),
        (ROWS, {"showindex": "always", "disable_numparse": [1]}),
        ([[b"x", 1j]], {}),
        ([["\x1b[31mred\x1b[0m", "a\nb"]], {"tablefmt": "grid"}),
        ([{"a": 1}, {"b": 2}], {"headers": "keys"}),
        ({"a": [1, 2], "b": range(2)}, {"headers": "keys"}),
        (zip([1], [2]), {}),
        ([collections.namedtuple("pair", "a b")(1, 2)], {"headers": "keys"}),
    ],
)
def test_rust_draws_ordinary_tables(recorder: Recorder, data: Any, options: dict[str, Any]):
    assert tabulate(data, **options)
    assert recorder.drawn[-1]


@pytest.mark.parametrize("name", ["html", "latex", "asciidoc"])
def test_rust_draws_line_breaks_in_every_format(recorder: Recorder, name: str):
    assert tabulate([["a\nb", 1], ["c", 2]], ["x", "y"], tablefmt=name)
    assert recorder.drawn == [True]


def test_python_draws_the_rest(recorder: Recorder):
    assert tabulate([["caf\u00e9-au-lait-x"]], maxcolwidths=5)
    assert (
        tabulate([["x"]], tablefmt=port.TableFormat(None, None, None, None, None, lambda *a: "row", 0, None)) == "row"
    )
    assert recorder.drawn[-1] is False


def test_ties_between_shortest_texts():
    assert tabulate([[757681384206847.25]], tablefmt="plain", floatfmt="") == "757681384206847.2"


def test_errors_of_values_pass_through():
    class Broken:
        def __str__(self) -> str:
            raise LookupError("no text")

    with pytest.raises(LookupError, match="no text"):
        tabulate([[Broken()]])


def test_a_value_can_draw_tables():
    class Table:
        def __str__(self) -> str:
            return tabulate([[1, 2]], tablefmt="plain")

    assert tabulate([[Table()]], tablefmt="plain") == "1  2"


def test_endless_tables_raise_an_error():
    class Table:
        def __str__(self) -> str:
            return tabulate([[Table()]])

    with pytest.raises(RecursionError):
        tabulate([[Table()]])
    assert tabulate([[1]], tablefmt="plain") == "1"


def test_huge_padding_raises_an_error(monkeypatch: pytest.MonkeyPatch):
    row = port.DataRow("", "|", "")
    line = port.Line("+", "-", "+", "+")
    for above in (None, line):
        for padding in (10**15, 2**63, 2**70):
            style = port.TableFormat(above, None, None, None, row, row, padding, None)
            with pytest.raises((MemoryError, OverflowError)):
                tabulate([["a"]], tablefmt=style)
    monkeypatch.setattr(port, "MIN_PADDING", 2**70)
    with pytest.raises((MemoryError, OverflowError, ValueError)):
        tabulate([[1]], ["a"])


def test_values_are_not_read_again_by_rust():
    texts = []

    class Noted:
        def __str__(self) -> str:
            texts.append("text")
            return "text"

    with pytest.raises(IndexError):
        tabulate([[Noted()]], disable_numparse=[5])
    assert texts == ["text"]
    texts.clear()
    tabulate([[Noted()]], tablefmt="grid")
    count = len(texts)
    texts.clear()
    tabulate([[Noted()], port.SEPARATING_LINE], tablefmt="grid")
    assert len(texts) == count


def test_texts_with_their_own_methods():
    class Text(str):
        def strip(self, *arguments: Any) -> str:
            return "stripped"

        def __format__(self, spec: str) -> str:
            return self

    assert tabulate([[Text(" a ")]], tablefmt="plain") == "stripped"


@pytest.mark.parametrize(
    ("rows", "align", "width"),
    [
        ([["\u094d"], ["abcdef"]], "left", 9),
        ([["\u093e"], ["abcdef"]], "right", 9),
        ([["a\u200d"], ["1.25"], ["3"]], "decimal", 6),
    ],
)
def test_marks_that_are_wider_next_to_spaces(rows: list[list[str]], align: str, width: int):
    pytest.importorskip("wcwidth")
    line = tabulate(rows, tablefmt="grid", colalign=(align,)).splitlines()[0]
    assert line == "+" + "-" * width + "+"


def test_data_that_changes_while_it_is_read():
    rows: list[Any] = []

    class Grows:
        def __str__(self) -> str:
            rows.append(["more"])
            return "text"

    rows.append([Grows()])
    assert tabulate(rows, tablefmt="plain").splitlines()[0] == "text"


def test_settings_that_programs_change(monkeypatch: pytest.MonkeyPatch):
    assert tabulate([["a"]], ["h"]) == "h\n---\na"
    monkeypatch.setattr(port, "MIN_PADDING", 5)
    assert tabulate([["a"]], ["h"]) == "h\n------\na"
    monkeypatch.setitem(port.LATEX_ESCAPE_RULES, "a", "A!")
    assert "A!" in tabulate([["a"]], tablefmt="latex")


def test_replaced_functions_are_used(recorder: Recorder, monkeypatch: pytest.MonkeyPatch):
    with monkeypatch.context() as patch:
        patch.setattr(port, "_format", lambda *arguments, **options: "changed")
        assert tabulate([["a"]], tablefmt="plain") == "changed"
        assert recorder.drawn == []
    assert tabulate([["a"]], tablefmt="plain") == "a"
    assert recorder.drawn == [True]


def test_large_numbers_of_digits():
    assert tabulate([[1.5]], tablefmt="plain", floatfmt=".200f") == f"{1.5:.200f}"
    assert tabulate([["9" * 5000]], tablefmt="plain") == "9" * 5000
    assert tabulate([[-math.pi]], tablefmt="plain", floatfmt=".60g") == f"{-math.pi:.60g}"


def test_threads():
    rows = [[index, f"name {index}", index / 7] for index in range(2000)]
    expected = tabulate(rows, tablefmt="grid")
    results: list[str] = []
    threads = [threading.Thread(target=lambda: results.append(tabulate(rows, tablefmt="grid"))) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 8
