"""Compares the port with the original on random workbooks and random, partly broken XML."""

from __future__ import annotations

import contextlib
import io
import itertools
import random
import re
import warnings
import zipfile
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_openpyxl
from oxiport_openpyxl import _reading

from .samples import changes, fill, odd_file, parts_of, rows, saved

SEEDS = range(12)
RANGES = [{}, {"min_row": 2, "max_row": 9, "min_col": 2, "max_col": 5}, {"max_col": 20}, {"min_row": 4}]


def clean(found: Any) -> str:
    return re.sub(r" at 0x[0-9A-F]+", "", str(found)).replace("oxiport_", "")


def outcome(work: Callable[[ModuleType], Any], library: ModuleType) -> tuple[Any, ...]:
    """The result or the error with its causes, and the warnings."""
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        try:
            result = work(library)
        except Exception as error:
            result = []
            while error is not None:
                result.append((type(error).__name__, clean(error)))
                error = error.__cause__ or error.__context__
    return result, [clean(warning.message) for warning in seen]


def assert_same(original: ModuleType, work: Callable[[ModuleType], Any]) -> None:
    assert outcome(work, oxiport_openpyxl) == outcome(work, original)


def files(workbook: Any) -> list[tuple[str, bytes]]:
    with zipfile.ZipFile(io.BytesIO(saved(workbook))) as archive:
        return [(name, archive.read(name)) for name in archive.namelist() if name != "docProps/core.xml"]


def shown(value: Any) -> tuple[str, str]:
    return type(value).__name__, clean(vars(value) if hasattr(value, "__dict__") else repr(value))


def loaded(library: ModuleType, data: bytes, options: dict[str, Any]) -> list[Any]:
    """All that a loaded workbook has in its sheets, in its order."""
    return [
        [
            [(key, type(cell).__name__, cell.data_type, list(cell._style), shown(cell.value)) for key, cell in cells],
            [(key, dict(row)) for key, row in sheet.row_dimensions.items()],
            [sheet.dimensions, sheet._current_row, sorted(map(str, sheet.merged_cells.ranges))],
        ]
        for sheet in library.load_workbook(io.BytesIO(data), **options).worksheets
        for cells in [list(sheet._cells.items())]
    ]


def read(library: ModuleType, data: bytes, options: dict[str, Any], area: dict[str, int]) -> list[Any]:
    """The cells and the values of a workbook that is only read."""
    with contextlib.closing(library.load_workbook(io.BytesIO(data), read_only=True, **options)) as workbook:
        sheet = workbook.active
        cells = [
            [
                (type(cell).__name__, getattr(cell, "row", 0), getattr(cell, "_style_id", 0), shown(cell.value))
                for cell in row
            ]
            for row in itertools.islice(sheet.iter_rows(**area), 300)
        ]
        values = [list(map(shown, row)) for row in itertools.islice(sheet.iter_rows(values_only=True, **area), 300)]
        return [cells, values, sheet.max_row, sheet.max_column]


def compare_reading(original: ModuleType, data: bytes, rng: random.Random, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_reading, "_CHUNK", rng.choice([1, 7, 100, 3000, 65536]))
    options, area = {"data_only": rng.random() < 0.3, "rich_text": rng.random() < 0.2}, rng.choice(RANGES)
    assert_same(original, lambda library: loaded(library, data, options))
    assert_same(original, lambda library: read(library, data, options, area))


@pytest.mark.parametrize("seed", SEEDS)
def test_save(original: ModuleType, seed: int) -> None:
    rng = random.Random(seed)
    content, changed, is_mac, iso_dates = rows(rng), changes(rng), rng.random() < 0.2, rng.random() < 0.2

    def save(library: ModuleType) -> list[Any]:
        workbook = library.Workbook()
        workbook.epoch = library.utils.datetime.CALENDAR_MAC_1904 if is_mac else workbook.epoch
        workbook.iso_dates = iso_dates
        errors = fill(library, workbook.active, content, changed)
        return [errors, workbook.active.dimensions, files(workbook), list(map(list, workbook._cell_styles))]

    assert_same(original, save)


@pytest.mark.parametrize("seed", SEEDS)
def test_write_only(original: ModuleType, seed: int) -> None:
    rng = random.Random(seed)
    content, styled = rows(rng), rng.randrange(4)
    kind = rng.choice([list, tuple, iter])

    def write(library: ModuleType) -> list[Any]:
        workbook, parts, errors = library.Workbook(write_only=True), parts_of(library), []
        sheet = workbook.create_sheet()
        for row in content:
            try:
                cells = [
                    parts["cell"].WriteOnlyCell(sheet, value) if i == styled else value for i, value in enumerate(row)
                ]
                if len(row) > styled:
                    cells[styled].font = parts["styles"].Font(bold=True)
                sheet.append(kind(cells))
            except (TypeError, ValueError) as error:
                errors.append(clean(error))
        return [errors, files(workbook), list(map(list, workbook._cell_styles))]

    assert_same(original, write)


@pytest.mark.parametrize("seed", SEEDS)
def test_load(original: ModuleType, monkeypatch: pytest.MonkeyPatch, seed: int) -> None:
    rng, workbook = random.Random(seed), original.Workbook()
    fill(original, workbook.active, rows(rng, refused=0), changes(rng))
    compare_reading(original, saved(workbook), rng, monkeypatch)


@pytest.mark.parametrize("seed", SEEDS)
def test_load_odd_xml(original: ModuleType, monkeypatch: pytest.MonkeyPatch, seed: int) -> None:
    rng = random.Random(seed)
    for _ in range(8):
        compare_reading(original, odd_file(original, rng), rng, monkeypatch)
