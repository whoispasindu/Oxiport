"""Random workbooks compared with the original, byte for byte."""

from __future__ import annotations

import datetime
import io
import random
import zipfile
from decimal import Decimal
from types import ModuleType

import pytest

import oxiport_xlsxwriter as port


class Text(str):
    """A string with another class."""


NUMBERS = [
    0,
    1,
    -7,
    -0.0,
    0.1,
    1 / 3,
    1e16,
    1e-5,
    5e-324,
    2**53 + 1,
    2**70,
    float("nan"),
    float("inf"),
    Decimal("1.10"),
]
STRINGS = [
    "",
    "a",
    " a",
    "a\nb",
    "<&\"'>",
    "é😀",
    "\x01",
    "_x0041_",
    "\ud800",
    "x" * 32_767,
    "x" * 32_768,
    Text("sub"),
    "1.5",
]
STRINGS += ["=A1", "=", "{=SUM(A1:B2)}", "=STDEV.S(A1)", "=SEQUENCE(3)", "http://a.com", "internal:Sheet1!A1", "nan"]
DATES = [datetime.datetime(2024, 1, 2, 3, 4, 5, 678901), datetime.date(1900, 1, 1), datetime.time(12, 30)]
DATES += [datetime.timedelta(days=3, seconds=5), datetime.datetime(2024, 1, 2, tzinfo=datetime.timezone.utc)]
VALUES = [*NUMBERS, *STRINGS, *DATES, True, False, None, b"bytes", [1]]
KINDS = {
    "write": VALUES,
    "write_number": NUMBERS,
    "write_string": STRINGS,
    "write_formula": STRINGS,
    "write_boolean": [True, False, 0, "x"],
    "write_datetime": DATES,
    "write_blank": [None, "ignored"],
}
OPTIONS = ["constant_memory", "strings_to_numbers", "nan_inf_to_errors", "date_1904", "remove_timezone", "in_memory"]


def plan(source: random.Random) -> tuple[dict[str, bool], list[tuple]]:
    """The options of a workbook, and calls with the numbers of formats."""
    options = {name: True for name in OPTIONS if source.random() < 0.3}
    calls, row = [], 0
    is_ordered = source.random() < 0.5
    for _ in range(source.choice([5, 20, 60])):
        row = (
            row + source.choice([0, 0, 0, 1, 2, 17]) if is_ordered else source.choice([0, 1, 2, 15, 16, 40, 1_048_576])
        )
        column = source.choice([0, 1, 2, 5, 27, 16_384])
        name = source.choice(
            [*KINDS, "write", "write", "write_row", "set_row", "set_column", "merge", "table", "autofit"]
        )
        choices = KINDS.get(name, VALUES)
        style = source.randrange(-3, 3)
        calls.append((name, row, column, [source.choice(choices) for _ in range(source.randrange(1, 5))], style))
    return options, calls


def call(sheet: object, formats: list[object], step: tuple) -> object:
    name, row, column, values, style = step
    style = formats[style] if style >= 0 else None
    if name in KINDS:
        return getattr(sheet, name)(row, column, values[0], *([style] if style else []))
    if name == "write_row":
        return sheet.write_row(row, column, values, style)
    if name == "set_row":
        return sheet.set_row(row, 20, style, {"level": 1})
    if name == "set_column":
        return sheet.set_column(column, column + 1, 12, style)
    if name == "merge":
        return sheet.merge_range(row, column, row + 1, column + 1, values[0], style)
    if name == "autofit":
        return sheet.autofit()
    return [(key, list(cells), [tuple(cell)[0] for cell in cells.values()]) for key, cells in sheet.table.items()]


def shape(value: object) -> str:
    """A result or an exception without the name of the module."""
    text = f"{type(value).__name__} {value!s}" if isinstance(value, Exception) else ascii(value)
    return text.replace("oxiport_", "")


def make(library: ModuleType, options: dict[str, bool], calls: list[tuple]) -> tuple[list[str], object]:
    """Everything that a library answers, and the parts of its file."""
    file = io.BytesIO()
    workbook = library.Workbook(file, options)
    workbook.set_properties({"created": datetime.datetime(2024, 1, 1)})
    sheet = workbook.add_worksheet()
    formats = [workbook.add_format(each) for each in ({"bold": True}, {"num_format": "0.00"}, {})]
    answers = []
    for step in calls:
        try:
            answers.append(shape(call(sheet, formats, step)))
        except Exception as error:
            answers.append(shape(error))
    answers.append(shape([sheet.dim_rowmin, sheet.dim_rowmax, sheet.dim_colmin, sheet.dim_colmax]))
    answers.append(shape([sheet.str_table.count, list(sheet.str_table.string_table)]))
    try:
        workbook.close()
    except Exception as error:
        workbook.fileclosed = True
        return [*answers, shape(error)], None
    with zipfile.ZipFile(file) as archive:
        return answers, {each: archive.read(each) for each in archive.namelist()}


@pytest.mark.filterwarnings("ignore")
@pytest.mark.parametrize("seed", range(150))
def test_random_workbooks(original: ModuleType, seed: int):
    options, calls = plan(random.Random(seed))
    assert make(port, options, calls) == make(original, options, calls)
