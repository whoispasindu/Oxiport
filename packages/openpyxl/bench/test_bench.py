"""Benchmarks of oxiport_openpyxl against openpyxl on matching workbooks."""

from __future__ import annotations

import io
import subprocess
import sys
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_openpyxl

original = pytest.importorskip("openpyxl")

SMALL = 1000
MEDIUM = 5000
LARGE = 20000
COLS = 10


def make_rows(count: int) -> list[list[Any]]:
    return [[r * COLS + c for c in range(COLS)] for r in range(count // COLS)]


def build_bytes(count: int, mode: str = "plain") -> bytes:
    wb = original.Workbook()
    ws = wb.active
    rows = count // COLS
    for r in range(1, rows + 1):
        if mode == "text":
            ws.append([f"text-{r}-{c}-value" for c in range(COLS)])
        elif mode == "formula":
            ws.append([f"=A{r}+B{r}+{c}" for c in range(COLS)])
        else:
            ws.append([r * COLS + c for c in range(COLS)])
    out = io.BytesIO()
    wb.save(out)
    return out.getvalue()


def build_many_sheets() -> bytes:
    wb = original.Workbook()
    wb.remove(wb.active)
    for s in range(5):
        ws = wb.create_sheet(f"Sheet{s + 1}")
        for r in range(1, 6):
            ws.append([r * 10 + s, f"v-{s}-{r}"])
    out = io.BytesIO()
    wb.save(out)
    return out.getvalue()


def make_workbook(lib: ModuleType, count: int, styled: bool = False) -> Any:
    wb = lib.Workbook()
    ws = wb.active
    for r in range(1, count // COLS + 1):
        ws.append([r * COLS + c for c in range(COLS)])
    if styled:
        bold = lib.styles.Font(bold=True)
        for row in ws.iter_rows():
            for cell in row:
                cell.font = bold
                cell.number_format = "0.00"
    return wb


@pytest.fixture(scope="session")
def data_small() -> bytes:
    return build_bytes(SMALL)


@pytest.fixture(scope="session")
def data_large() -> bytes:
    return build_bytes(LARGE)


@pytest.fixture(scope="session")
def data_texts() -> bytes:
    return build_bytes(MEDIUM, "text")


@pytest.fixture(scope="session")
def data_formulas() -> bytes:
    return build_bytes(MEDIUM, "formula")


@pytest.fixture(scope="session")
def data_many_sheets() -> bytes:
    return build_many_sheets()


@pytest.fixture(scope="session")
def small_file(tmp_path_factory: pytest.TempPathFactory, data_many_sheets: bytes) -> Path:
    path = tmp_path_factory.mktemp("bench") / "small.xlsx"
    path.write_bytes(data_many_sheets)
    return path


@pytest.fixture(params=["original", "port"])
def module(request: pytest.FixtureRequest) -> ModuleType:
    if request.param == "port":
        return oxiport_openpyxl
    return original


@pytest.fixture
def rows_small() -> list[list[Any]]:
    return make_rows(SMALL)


@pytest.fixture
def rows_large() -> list[list[Any]]:
    return make_rows(LARGE)


@pytest.fixture
def loaded_large(module: ModuleType, data_large: bytes) -> Any:
    return module.load_workbook(io.BytesIO(data_large))


@pytest.mark.parametrize("size", [SMALL, LARGE])
def test_save(benchmark: Any, module: ModuleType, size: int) -> None:
    wb = make_workbook(module, size)

    def save() -> bytes:
        buf = io.BytesIO()
        wb.save(buf)
        return buf.getvalue()

    benchmark(save)


def test_write_only(benchmark: Any, module: ModuleType, rows_large: list[list[Any]]) -> None:
    def write() -> bytes:
        wb = module.Workbook(write_only=True)
        ws = wb.create_sheet()
        for row in rows_large:
            ws.append(row)
        buf = io.BytesIO()
        wb.save(buf)
        return buf.getvalue()

    benchmark(write)


def test_fill_cell(benchmark: Any, module: ModuleType) -> None:
    def fill() -> Any:
        wb = module.Workbook()
        ws = wb.active
        for r in range(1, SMALL // COLS + 1):
            for c in range(1, COLS + 1):
                ws.cell(r, c, r * COLS + c)
        return ws

    benchmark(fill)


def test_fill_append(benchmark: Any, module: ModuleType, rows_small: list[list[Any]]) -> None:
    def fill() -> Any:
        wb = module.Workbook()
        ws = wb.active
        for row in rows_small:
            ws.append(row)
        return ws

    benchmark(fill)


@pytest.mark.parametrize("size", [SMALL, LARGE])
def test_load(benchmark: Any, module: ModuleType, size: int, data_small: bytes, data_large: bytes) -> None:
    data = data_small if size == SMALL else data_large
    benchmark(lambda: module.load_workbook(io.BytesIO(data)))


def test_read_only_cells(benchmark: Any, module: ModuleType, data_large: bytes) -> None:
    def read() -> int:
        wb = module.load_workbook(io.BytesIO(data_large), read_only=True)
        try:
            return sum(len(row) for row in wb.active.iter_rows())
        finally:
            wb.close()

    benchmark(read)


def test_read_only_values(benchmark: Any, module: ModuleType, data_large: bytes) -> None:
    def read() -> int:
        wb = module.load_workbook(io.BytesIO(data_large), read_only=True)
        try:
            return sum(len(row) for row in wb.active.iter_rows(values_only=True))
        finally:
            wb.close()

    benchmark(read)


def test_load_texts(benchmark: Any, module: ModuleType, data_texts: bytes) -> None:
    benchmark(lambda: module.load_workbook(io.BytesIO(data_texts)))


def test_load_formulas(benchmark: Any, module: ModuleType, data_formulas: bytes) -> None:
    benchmark(lambda: module.load_workbook(io.BytesIO(data_formulas)))


def test_save_styled(benchmark: Any, module: ModuleType) -> None:
    wb = make_workbook(module, MEDIUM, styled=True)

    def save() -> bytes:
        buf = io.BytesIO()
        wb.save(buf)
        return buf.getvalue()

    benchmark(save)


def test_load_many_sheets(benchmark: Any, module: ModuleType, data_many_sheets: bytes) -> None:
    benchmark(lambda: module.load_workbook(io.BytesIO(data_many_sheets)))


def test_iter_rows_values(benchmark: Any, loaded_large: Any) -> None:
    ws = loaded_large.active
    benchmark(lambda: list(ws.iter_rows(values_only=True)))


def test_dimensions(benchmark: Any, loaded_large: Any) -> None:
    ws = loaded_large.active
    benchmark(lambda: ws.dimensions)


def test_subprocess_load(benchmark: Any, module: ModuleType, small_file: Path) -> None:
    code = f"import {module.__name__} as lib; lib.load_workbook({str(small_file)!r})"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
