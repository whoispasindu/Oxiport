"""Cases where the Rust code has to do what the original Python code does, or leave the work to it."""

from __future__ import annotations

import copy
import datetime
import io
import zipfile
from collections import defaultdict
from collections.abc import Iterator
from decimal import Decimal
from fractions import Fraction

import pytest

import oxiport_xlsxwriter as port
from oxiport_xlsxwriter import _fast, sharedstrings, worksheet, xmlwriter
from oxiport_xlsxwriter.worksheet import CellNumberTuple, CellStringTuple, Worksheet


class Book:
    """A workbook in memory with one sheet."""

    def __init__(self, options: dict | None = None, sheet_class: type | None = None):
        self.file = io.BytesIO()
        self.workbook = port.Workbook(self.file, options or {"in_memory": True})
        self.sheet = self.workbook.add_worksheet(None, sheet_class)

    def part(self, name: str) -> str:
        if not self.workbook.fileclosed:
            self.workbook.close()
        with zipfile.ZipFile(self.file) as archive:
            return archive.read(name).decode()

    def rows(self) -> str:
        text = self.part("xl/worksheets/sheet1.xml")
        return text.partition("<sheetData>")[2].partition("</sheetData>")[0]

    def is_fast(self) -> bool:
        return type(self.sheet.__dict__["table"]) is _fast.Table


def values(*cells: object, **options: object) -> str:
    """The cells of a row without the row itself."""
    book = Book(options)
    book.sheet.write_row(0, 0, cells)
    return book.rows().partition(">")[2].removesuffix("</row>")


def test_kinds_of_values():
    book = Book()
    style = book.workbook.add_format({"bold": True})
    assert book.sheet.write(0, 0, 1) == 0
    assert book.sheet.write("B1", "a & b") == 0
    assert book.sheet.write(0, 2, None) == 0
    assert book.sheet.write(0, 3, None, style) == 0
    assert book.sheet.write_datetime(0, 4, datetime.date(2024, 1, 2)) == 0
    assert book.sheet.write(0, 5, False) == 0
    assert book.sheet.write_formula(0, 6, "=B1&C1", None, "x") == 0
    assert book.is_fast()
    assert book.rows() == (
        '<row r="1" spans="1:7"><c r="A1"><v>1</v></c><c r="B1" t="s"><v>0</v></c><c r="D1" s="1"/>'
        '<c r="E1"><v>45293</v></c><c r="F1" t="b"><v>0</v></c><c r="G1" t="str"><f>B1&amp;C1</f><v>x</v></c></row>'
    )


@pytest.mark.parametrize(
    ("number", "text"),
    [
        (0.1 + 0.2, "0.3"),
        (1 / 3, "0.3333333333333333"),
        (-0.0, "-0"),
        (1e16, "1E+16"),
        (1e-5, "1E-05"),
        (123456789012345678, "1.234567890123457E+17"),
        (2**70, "1.180591620717411E+21"),
        (Decimal("1.10"), "1.10"),
        (Fraction(1, 4), "0.25"),
    ],
)
def test_numbers(number: object, text: str):
    assert values(number) == f'<c r="A1"><v>{text}</v></c>'


def test_places_outside_of_a_sheet():
    book = Book()
    for place in [(-1, 0), (0, -1), (1_048_576, 0), (0, 16_384)]:
        assert book.sheet.write(*place, 1) == -1
    assert book.sheet.write_string(0, 0, "x" * 32_768) == -2
    assert book.sheet.dim_rowmax is not None
    with pytest.raises(TypeError):
        book.sheet.write(0, 0)
    assert book.sheet.write_row(0, 16_383, [1, 2, 3]) == -1


def test_unsorted_and_repeated_cells():
    book = Book()
    for column in [5, 3, 4, *range(40, 9, -1), 3]:
        book.sheet.write(2, column, column)
    book.sheet.write(0, 0, "first")
    book.sheet.write(0, 0, 9)
    assert [int(cell.partition("</v>")[0]) for cell in book.rows().split("<v>")[1:]] == [9, 3, 4, 5, *range(10, 41)]
    assert list(book.sheet.table[2])[:4] == [5, 3, 4, 40]


def test_table_of_cells():
    """`table` looks like in the original, and what a program changes there counts."""
    book = Book()
    book.sheet.write(1, 2, 5)
    book.sheet.write(1, 0, "a")
    table = book.sheet.table
    assert type(table) is defaultdict
    assert table == {1: {2: CellNumberTuple(5, None), 0: CellStringTuple(0, None)}}
    assert table is book.sheet.table
    assert not book.is_fast()
    table[1][1] = CellNumberTuple(7, None)
    book.sheet.write(1, 2, 6)
    assert book.rows() == (
        '<row r="2" spans="1:3"><c r="A2" t="s"><v>0</v></c><c r="B2"><v>7</v></c><c r="C2"><v>6</v></c></row>'
    )


def test_table_can_be_replaced_and_deleted():
    book = Book()
    book.sheet.write(0, 0, 1)
    book.sheet.table = defaultdict(dict, {0: {0: CellNumberTuple(2, None)}})
    assert book.rows() == '<row r="1" spans="1:1"><c r="A1"><v>2</v></c></row>'
    del book.sheet.table
    with pytest.raises(AttributeError, match="'Worksheet' object has no attribute 'table'"):
        _ = book.sheet.table


def test_deep_copies():
    book = Book()
    book.sheet.write_row(0, 0, [1, "a"])
    other = copy.deepcopy(book.sheet)
    other.write(0, 0, 2)
    assert other.table[0][0].number == 2
    assert book.sheet.table[0][0].number == 1


def test_write_handlers():
    book = Book()
    book.sheet.add_write_handler(int, lambda sheet, row, column, number, *rest: sheet.write_string(row, column, "n"))
    book.sheet.write(0, 0, 1)
    book.sheet.write(0, 1, 1.5)
    assert book.rows() == '<row r="1" spans="1:2"><c r="A1" t="s"><v>0</v></c><c r="B1"><v>1.5</v></c></row>'


def test_handlers_that_come_during_a_row():
    book = Book()

    def cells() -> Iterator[int]:
        yield 1
        book.sheet.add_write_handler(int, lambda sheet, *rest: sheet.write_string(*rest[:2], "n"))
        yield 2

    book.sheet.write_row(0, 0, cells())
    assert book.rows() == '<row r="1" spans="1:2"><c r="A1"><v>1</v></c><c r="B1" t="s"><v>0</v></c></row>'


def test_subclasses():
    class Upper(Worksheet):
        def _write_string(self, row, column, string, *rest):
            return super()._write_string(row, column, string.upper(), *rest)

    book = Book(sheet_class=Upper)
    book.sheet.write(0, 0, "a")
    book.sheet.write_string(0, 1, "b")
    book.sheet.write(0, 2, 5)
    assert "<t>A</t></si><si><t>B</t>" in book.part("xl/sharedStrings.xml")


@pytest.mark.parametrize("name", ["_write_number", "_check_dimensions", "_write"])
def test_replaced_methods(monkeypatch: pytest.MonkeyPatch, name: str):
    calls = []
    original = getattr(Worksheet, name)
    monkeypatch.setattr(Worksheet, name, lambda *arguments: calls.append(name) or original(*arguments))
    book = Book()
    book.sheet.write(0, 0, 5)
    assert calls == [name]


def test_methods_replaced_on_the_sheet():
    book = Book()
    book.sheet._write_number = lambda *arguments: 7
    assert book.sheet.write(0, 0, 5) == 7
    book.sheet._write_cell = lambda row, column, cell: book.sheet._xml_empty_tag("x")
    book.sheet.write(0, 0, "text")
    assert book.rows() == '<row r="1" spans="1:1"><x/></row>'


def test_replaced_functions(monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setattr(worksheet, "xl_cell_to_rowcol", lambda name: (0, 3))
    monkeypatch.setattr(sharedstrings, "_preserve_whitespace", lambda string: True)
    monkeypatch.setattr(xmlwriter, "xml_escapes", xmlwriter.re.compile("nothing"))
    book = Book()
    book.sheet.write("A1", "a")
    assert 'r="D1"' in book.rows()
    assert '<t xml:space="preserve">a</t>' in book.part("xl/sharedStrings.xml")


def test_options():
    assert values("5", strings_to_numbers=True) == '<c r="A1"><v>5</v></c>'
    assert values("=A2", strings_to_formulas=False) == '<c r="A1" t="s"><v>0</v></c>'
    assert values("<a>", constant_memory=True) == '<c r="A1" t="inlineStr"><is><t>&lt;a&gt;</t></is></c>'
    assert values(datetime.date(1904, 1, 2), date_1904=True) == '<c r="A1"><v>1</v></c>'
    assert values(float("nan"), nan_inf_to_errors=True) == '<c r="A1" t="e"><f>#NUM!</f><v>#NUM!</v></c>'
    with pytest.raises(TypeError, match="NAN/INF not supported"):
        values(float("nan"))


def test_strings_with_odd_characters():
    book = Book()
    for row, string in enumerate(["\x01", "_x0041_", " a", "a\n", "\ufffe", "é😀"]):
        book.sheet.write(row, 0, string)
    text = book.part("xl/sharedStrings.xml")
    assert "<t>_x0001_</t>" in text
    assert "<t>_x005F_x0041_</t>" in text
    assert '<t xml:space="preserve"> a</t>' in text
    assert "<t>é😀</t>" in text


def test_constant_memory_goes_only_down():
    book = Book({"constant_memory": True})
    assert book.sheet.write(3, 0, 1) == 0
    assert book.sheet.write(2, 0, 1) == -1
    assert book.sheet.write(4, 1, 2) == 0
    assert book.rows() == '<row r="4"><c r="A4"><v>1</v></c></row><row r="5"><c r="B5"><v>2</v></c></row>'


def test_autofit():
    book = Book()
    book.sheet.write_row(0, 0, ["a longer text\nin two lines", 1234.5, True, datetime.date(2024, 1, 1), None])
    book.sheet.write_formula(0, 5, "=A1", None, "result")
    book.sheet.autofit()
    assert book.is_fast()
    widths = [round(book.sheet.col_info[column].width, 2) for column in sorted(book.sheet.col_info)]
    assert len(widths) == 5
    slow = Book()
    slow.sheet.write_row(0, 0, ["a longer text\nin two lines", 1234.5, True, datetime.date(2024, 1, 1), None])
    slow.sheet.write_formula(0, 5, "=A1", None, "result")
    assert slow.sheet.table
    slow.sheet.autofit()
    assert widths == [round(slow.sheet.col_info[column].width, 2) for column in sorted(slow.sheet.col_info)]


def test_charts_and_links_read_cells():
    book = Book()
    book.sheet.write_column(0, 0, [1, 2.5, "text"])
    chart = book.workbook.add_chart({"type": "line"})
    chart.add_series({"values": "=Sheet1!$A$1:$A$2"})
    book.sheet.insert_chart(0, 3, chart)
    book.sheet.write_url(5, 0, "https://example.com", None, "shown")
    book.sheet.write(5, 0, 7)
    assert "<c:v>2.5</c:v>" in book.part("xl/charts/chart1.xml")
    assert book.is_fast()


def test_other_classes_of_cells():
    book = Book()
    bold = book.workbook.add_format({"bold": True})
    book.sheet.write_rich_string(0, 0, "a", bold, "b")
    book.sheet.write_array_formula("B1:C1", "{=SUM(D1:E1)}", None, 3)
    book.sheet.write_dynamic_array_formula("A2", "=LEN(B1:B3)")
    assert book.is_fast()
    assert '<f t="array" ref="B1:C1">SUM(D1:E1)</f><v>3</v></c><c r="C1"><v>0</v></c>' in book.rows()


def test_formats_keep_their_order():
    """A cell that the original code writes does not ask for the format of its column."""
    book = Book({"constant_memory": True})
    first, second = (book.workbook.add_format({"font_size": size}) for size in (20, 30))
    book.sheet.write_string(0, 0, type("Text", (str,), {})("a"), first)
    book.sheet.set_column(0, 0, None, second)
    book.sheet.write(1, 0, 1)
    assert (first.xf_index, second.xf_index) == (1, None)


def test_rows_that_can_not_be_written_stay():
    book = Book({"constant_memory": True})
    book.sheet.write(0, 0, "\ud800")
    with pytest.raises(UnicodeEncodeError):
        book.sheet.write(1, 0, 1)
    assert book.sheet.table == {0: {0: CellStringTuple("\ud800", None)}}


def test_constant_memory_with_a_method_that_needs_the_dictionary():
    class Loud(Worksheet):
        def _write_cell(self, *args):
            return super()._write_cell(*args)

    class Counting(Worksheet):
        def _write_single_row(self, *args):
            counts.append(len(self.table))
            return super()._write_single_row(*args)

    counts: list[int] = []
    plain, *others = (Book({"constant_memory": True}, kind) for kind in (None, Loud, Counting))
    for book in (plain, *others):
        for row in range(4):
            book.sheet.write(row, 0, row)
            book.sheet.write_string(row, 1, f"text {row}")
            book.sheet.write_row(row, 2, [row, "a", datetime.date(2024, 1, 2)])
    assert plain.rows().count("<c ") == 20
    assert [book.rows() for book in others] == [plain.rows()] * 2
    assert counts == [1, 1, 1, 1]


def test_changed_dimensions():
    sheet = Book().sheet
    sheet.write(0, 0, 1)
    sheet.dim_rowmin = sheet.dim_rowmax = sheet.dim_colmin = sheet.dim_colmax = None
    sheet.write(0, 0, 2)
    assert (sheet.dim_rowmin, sheet.dim_rowmax, sheet.dim_colmin, sheet.dim_colmax) == (0, 0, 0, 0)
    sheet.write(9, 9, 1)
    sheet.dim_rowmax = 0
    sheet.write(3, 3, 3)
    assert (sheet.dim_rowmax, sheet.dim_colmax) == (3, 9)
    sheet.xls_rowmax = 2
    assert sheet.write(3, 0, 1) == -1


def test_rows_without_cells_after_closing():
    book = Book()
    book.sheet.write(3, 0, 1)
    book.sheet.write(0, 0, 1)
    book.workbook.close()
    assert list(book.sheet.table) == [3, 0, 1, 2]
    book = Book()
    book.sheet.write(2, 0, 1)
    book.sheet.write(0, 0, 1)
    assert list(book.sheet.table) == [2, 0]
    book.workbook.close()
    assert list(book.sheet.table) == [2, 0, 1]


def test_replaced_method_for_text():
    class Logging(Worksheet):
        def _write_token_as_string(self, token, *args):
            tokens.append(token)
            return super()._write_token_as_string(token, *args)

    tokens: list[str] = []
    sheet = Book(sheet_class=Logging).sheet
    sheet.write(0, 0, "=1+1")
    sheet.write(1, 0, "")
    sheet.write_row(2, 0, ["=2", "a", 1])
    assert tokens == ["=1+1", "", "=2", "a"]


def test_wide_sheet_that_python_has_to_write():
    book = Book()
    book.sheet.write(0, 0, 1)
    book.sheet.write(1_048_575, 16_383, 2)
    book.sheet.table[1_048_575][5] = CellNumberTuple(float("nan"), None)
    book.sheet.table["a"] = {}
    assert book.rows().count("<c ") == 3
