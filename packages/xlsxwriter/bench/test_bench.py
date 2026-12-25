"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import datetime
import importlib
import io
import subprocess
import sys
from types import ModuleType

import pytest

pytest.importorskip("xlsxwriter")

LIBRARIES = ["xlsxwriter", "oxiport_xlsxwriter"]
ROWS = 5000
DATE = datetime.datetime(2024, 5, 1, 12, 30)
RECORD = [1, 2.5, "name", None, True, "some text", 1234567, "=A1*2"]


@pytest.fixture(params=LIBRARIES, ids=["original", "port"])
def library(request: pytest.FixtureRequest) -> ModuleType:
    return importlib.import_module(request.param)


def save(library: ModuleType, work: object, **options: object) -> int:
    file = io.BytesIO()
    workbook = library.Workbook(file, {"in_memory": True, **options})
    work(workbook, workbook.add_worksheet())
    workbook.close()
    return len(file.getvalue())


def write_mixed(workbook: object, sheet: object) -> None:
    for row in range(ROWS):
        sheet.write(row, 0, row)
        sheet.write(row, 1, row * 1.5)
        sheet.write(row, 2, f"name {row % 500}")
        sheet.write(row, 3, "text")
        sheet.write(row, 4, DATE)


def write_rows(workbook: object, sheet: object) -> None:
    for row in range(ROWS):
        sheet.write_row(row, 0, RECORD)


def write_numbers(workbook: object, sheet: object) -> None:
    for row in range(ROWS):
        for column in range(5):
            sheet.write_number(row, column, row * 1.37 + column)


def write_strings(workbook: object, sheet: object) -> None:
    for row in range(ROWS):
        for column in range(5):
            sheet.write_string(row, column, f"value {row} {column}")


def write_formulas(workbook: object, sheet: object) -> None:
    for row in range(1, ROWS):
        sheet.write_formula(f"A{row}", "=SUM(B1:C1)")
        sheet.write(f"B{row}", row)


def write_table(workbook: object, sheet: object) -> None:
    """Formats, own row heights, and widths that fit."""
    bold = workbook.add_format({"bold": True})
    money = workbook.add_format({"num_format": "0.00"})
    for row in range(ROWS):
        sheet.set_row(row, 20)
        sheet.write(row, 0, f"name {row}", bold)
        sheet.write(row, 1, row * 1.5, money)
    sheet.autofit()


def write_report(workbook: object, sheet: object) -> None:
    """A small file with a chart."""
    sheet.write_row(0, 0, ["Month", "Sales"])
    sheet.write_column(1, 0, ["Jan", "Feb", "Mar"])
    sheet.write_column(1, 1, [10, 40, 50])
    chart = workbook.add_chart({"type": "column"})
    chart.add_series({"categories": "=Sheet1!$A$2:$A$4", "values": "=Sheet1!$B$2:$B$4"})
    sheet.insert_chart("D2", chart)


@pytest.mark.parametrize(
    "work", [write_mixed, write_rows, write_numbers, write_strings, write_formulas, write_table, write_report]
)
def test_write(benchmark: object, library: ModuleType, work: object):
    assert benchmark(save, library, work)


def test_write_constant_memory(benchmark: object, library: ModuleType):
    assert benchmark(save, library, write_mixed, constant_memory=True, in_memory=False)


@pytest.mark.parametrize("name", LIBRARIES, ids=["original", "port"])
def test_import(benchmark: object, name: str):
    command = [sys.executable, "-c", f"import {name}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
