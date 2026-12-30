"""Benchmarks both libraries on the same tables."""

from __future__ import annotations

import importlib
import io
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_prettytable

FIELDS = ["ID", "City", "Area", "Population", "Rainfall"]
SIZES = (3, 50, 1000)
OPERATIONS = ("text", "html", "csv", "latex", "mediawiki", "add_rows")
EXTRA = (
    ("print", 1000),
    ("sortby", 1000),
    ("add_row", 1000),
    ("wrapped", 1000),
    ("title", 1000),
    ("markdown", 1000),
    ("unicode", 200),
    ("from_csv", 1000),
    ("color", 50),
)
CASES = [(op, size) for op in OPERATIONS for size in SIZES] + list(EXTRA)


@pytest.fixture(scope="session")
def original() -> ModuleType:
    """The installed original, when available."""
    return pytest.importorskip("prettytable")


@pytest.fixture(params=["original", "port"])
def module(request: pytest.FixtureRequest) -> ModuleType:
    """Runs the same benchmark with either library."""
    if request.param == "port":
        return oxiport_prettytable
    return request.getfixturevalue("original")


def rows_for(operation: str, count: int) -> list[list[Any]]:
    """Builds the benchmark data without measuring setup."""
    cities = {"wrapped": "A long city-name with a district", "unicode": "東京 café"}
    city = cities.get(operation, "City")
    return [
        [i, f"{city} {i}", (i * 37) % 9000 + 100, i * 12345 + 1000, round((i % 200) * 7.3, 1)] for i in range(count)
    ]


def insert_rows(lib: ModuleType, rows: list[list[Any]], operation: str) -> Callable[[], None]:
    """Measures adding rows to a fresh table."""

    def batch() -> None:
        lib.PrettyTable(FIELDS).add_rows(rows)

    def one_at_a_time() -> None:
        table = lib.PrettyTable(FIELDS)
        for row in rows:
            table.add_row(row)

    return batch if operation == "add_rows" else one_at_a_time


def benchmark_call(lib: ModuleType, operation: str, size: int) -> Callable[[], Any]:
    """Returns a call usable by pytest-benchmark and timeit."""
    rows = rows_for(operation, size)
    if operation in ("add_rows", "add_row"):
        return insert_rows(lib, rows, operation)
    if operation == "color":
        color = importlib.import_module(f"{lib.__name__}.colortable")
        table = color.ColorTable(FIELDS, theme=color.Themes.OCEAN)
    else:
        table = lib.PrettyTable(FIELDS)
    table.add_rows(rows)
    if operation == "print":
        stream = io.StringIO()

        def print_table() -> None:
            stream.seek(0)
            stream.truncate()
            print(table, file=stream)

        return print_table
    if operation == "from_csv":
        data = table.get_csv_string()
        return lambda: lib.from_csv(io.StringIO(data))
    return render_call(lib, table, operation)


def render_call(lib: ModuleType, table: Any, operation: str) -> Callable[[], str]:
    """Configures an existing table and selects a public rendering method."""
    if operation == "markdown":
        table.set_style(lib.TableStyle.MARKDOWN)
    if operation == "title":
        table.title = "Population by city\nAnnual survey"
    if operation == "wrapped":
        table.max_width["City"] = 13
    if operation == "sortby":
        table.sortby = "Area"
    methods = {
        "html": lambda: table.get_html_string(format=True),
        "csv": table.get_csv_string,
        "latex": lambda: table.get_latex_string(format=True),
        "mediawiki": table.get_mediawiki_string,
    }
    return methods.get(operation, table.get_string)


@pytest.mark.parametrize(("operation", "size"), CASES, ids=[f"{op}-{n}" for op, n in CASES])
def test_benchmark(benchmark: Any, module: ModuleType, operation: str, size: int) -> None:
    """Measures one public call on each library."""
    benchmark(benchmark_call(module, operation, size))
