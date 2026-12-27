"""Standalone tests of the oxiport_openpyxl port without needing the original."""

from __future__ import annotations

import copy
import datetime as dt
import decimal
import io
import pickle
import threading
import time
import warnings
import xml.etree.ElementTree as ET
import zipfile
from importlib.metadata import version
from typing import Any

import pytest

import oxiport_openpyxl as port
from oxiport_openpyxl import _fast
from oxiport_openpyxl.cell import WriteOnlyCell
from oxiport_openpyxl.cell import _writer as cell_writer
from oxiport_openpyxl.cell import cell as cell_mod
from oxiport_openpyxl.comments import Comment
from oxiport_openpyxl.styles import Font, PatternFill
from oxiport_openpyxl.utils.datetime import CALENDAR_MAC_1904
from oxiport_openpyxl.worksheet import _reader as sheet_reader
from oxiport_openpyxl.worksheet import _writer as sheet_writer
from oxiport_openpyxl.worksheet.cell_range import CellRange
from oxiport_openpyxl.worksheet.formula import ArrayFormula
from oxiport_openpyxl.worksheet.worksheet import Worksheet

MAIN_NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"


def save_bytes(wb: port.Workbook) -> bytes:
    buf = io.BytesIO()
    wb.save(buf)
    return buf.getvalue()


def wrap_sheet(body: str, prefix: str = "") -> bytes:
    return f'{prefix}<?xml version="1.0"?><worksheet xmlns="{MAIN_NS}">{body}</worksheet>'.encode()


def replace_sheet_xml(sheet_xml: bytes) -> bytes:
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(save_bytes(port.Workbook())), "r") as src, zipfile.ZipFile(out, "w") as dst:
        for name in src.namelist():
            dst.writestr(name, sheet_xml if name == "xl/worksheets/sheet1.xml" else src.read(name))
    return out.getvalue()


def sheet_xml_with_rows(rows: int) -> bytes:
    row = '<row r="{0}"><c r="A{0}"><v>{0}</v></c><c r="B{0}" t="str"><v>r{0}</v></c></row>'
    return wrap_sheet(f"<sheetData>{''.join(row.format(i) for i in range(1, rows + 1))}</sheetData>")


def test_versions() -> None:
    """Exposed version attributes match openpyxl 3.1.5 and the installed package."""
    assert port.__version__ == "3.1.5" and port.__oxiport_version__ == version("oxiport-openpyxl")


def test_rust_does_ordinary_work() -> None:
    """SheetReader, StringReader, RowWriter, and bounds run through Rust."""
    assert _fast.core is not None and _fast.reading.is_same() and _fast.writing.is_same()
    data = sheet_xml_with_rows(50)
    reader = _fast.core.SheetReader(_fast.types, sheet_reader.WorkSheetParser(io.BytesIO(data), []), None)
    reader.feed(data)
    reader.feed(b"")
    while reader.next() != b"":
        pass
    assert reader.rows == 50

    sst = f'<?xml version="1.0"?><sst xmlns="{MAIN_NS}" count="2"><si><t>a</t></si><si><t>b</t></si></sst>'.encode()
    found: list[str] = []
    strings = _fast.core.StringReader(found)
    strings.feed(sst)
    strings.feed(b"")
    while strings.next() != b"":
        pass
    assert found == ["a", "b"]

    wb = port.Workbook()
    for idx in range(1, 51):
        wb.active.append([idx, f"v{idx}"])
    assert _fast.core.bounds(wb.active._cells) == (1, 1, 50, 2)
    assert _fast.core.bounds({("a", 1): None}) is None and _fast.core.bounds({}) is None
    raw = _fast.core.RowWriter(_fast.types, wb.active, port.LXML).values((1, "a"), 1)
    assert isinstance(raw, bytes) and b"<row" in raw and b"a" in raw


def test_row_writer_declines_unusual_values() -> None:
    """RowWriter.values declines unusual types and saving still preserves them."""
    unusual: list[Any] = [type("SubStr", (str,), {})("hello"), decimal.Decimal("1.25")]
    try:
        import numpy as np

        unusual.append(np.int64(7))
    except ImportError:
        pass
    writer = _fast.core.RowWriter(_fast.types, port.Workbook().active, port.LXML)
    for item in unusual:
        assert writer.values((item,), 1) is None
    wo = port.Workbook(write_only=True)
    wo.create_sheet().append(unusual)
    loaded = port.load_workbook(io.BytesIO(save_bytes(wo))).active
    values = [loaded.cell(1, i).value for i in range(1, len(unusual) + 1)]
    assert values[:2] == ["hello", 1.25] and (len(unusual) < 3 or values[2] == 7)


@pytest.mark.parametrize(
    ("value", "expected", "data_type"),
    [
        (0, 0, "n"),
        (42, 42, "n"),
        (-7, -7, "n"),
        (3.14, 3.14, "n"),
        (-0.5, -0.5, "n"),
        ("  leading", "  leading", "s"),
        ("line1\nline2", "line1\nline2", "s"),
        ("a & b < c > d", "a & b < c > d", "s"),
        (True, True, "b"),
        (False, False, "b"),
        (dt.datetime(2024, 5, 17, 10, 20, 30), dt.datetime(2024, 5, 17, 10, 20, 30), "d"),
        (dt.date(2024, 5, 17), dt.datetime(2024, 5, 17, 0, 0), "d"),
        (dt.time(9, 15, 30), dt.time(9, 15, 30), "d"),
        (dt.timedelta(days=2, hours=3, minutes=15), dt.timedelta(days=2, hours=3, minutes=15), "d"),
        ("=A1+1", "=A1+1", "f"),
        ("#N/A", "#N/A", "e"),
        ("#REF!", "#REF!", "e"),
        (None, None, "n"),
    ],
)
def test_round_trip_values(value: Any, expected: Any, data_type: str) -> None:
    """Common Excel value types round-trip with exact value and data type."""
    wb = port.Workbook()
    wb.active["A1"] = value
    cell = port.load_workbook(io.BytesIO(save_bytes(wb))).active["A1"]
    assert cell.value == expected and type(cell.value) is type(expected) and cell.data_type == data_type


def test_read_only_write_only_and_features() -> None:
    """Write-only, read-only, data_only, merges, sizes, and styles work end-to-end."""
    wb = port.Workbook(write_only=True)
    ws = wb.create_sheet("Data")
    styled = WriteOnlyCell(ws, value="bold")
    styled.font = Font(bold=True)
    ws.append([1, "two", True])
    ws.append([None, 3.5, styled])
    ro = port.load_workbook(io.BytesIO(save_bytes(wb)), read_only=True)
    try:
        assert list(ro["Data"].iter_rows(values_only=True)) == [(1, "two", True), (None, 3.5, "bold")]
        rows = list(ro["Data"].iter_rows())
        assert (rows[0][0].value, rows[0][1].value) == (1, "two") and rows[1][2].font.bold is True
    finally:
        ro.close()
    data = replace_sheet_xml(wrap_sheet('<sheetData><row r="1"><c r="A1"><f>1+2</f><v>3</v></c></row></sheetData>'))
    assert port.load_workbook(io.BytesIO(data), data_only=False).active["A1"].value == "=1+2"
    assert port.load_workbook(io.BytesIO(data), data_only=True).active["A1"].value == 3
    wb2 = port.Workbook()
    ws2 = wb2.active
    ws2["A1"], ws2["A1"].font, ws2["A1"].number_format = 12.5, Font(bold=True), "0.00"
    ws2.merge_cells("C2:D3")
    ws2.row_dimensions[2].height, ws2.column_dimensions["B"].width = 30.5, 22.0
    loaded = port.load_workbook(io.BytesIO(save_bytes(wb2))).active
    assert loaded["A1"].font.bold is True and loaded["A1"].number_format == "0.00"
    assert [str(r) for r in loaded.merged_cells.ranges] == ["C2:D3"]
    assert (loaded.row_dimensions[2].height, loaded.column_dimensions["B"].width) == (30.5, 22.0)


def test_missing_attrs_broken_xml_and_doctype() -> None:
    """Missing row/cell refs work; broken XML raises ParseError; DOCTYPE is rejected."""
    missing = wrap_sheet("<sheetData><row><c><v>7</v></c><c><v>8</v></c></row></sheetData>")
    loaded = port.load_workbook(io.BytesIO(replace_sheet_xml(missing))).active
    assert (loaded.cell(1, 1).value, loaded.cell(1, 2).value) == (7, 8)
    with pytest.raises(ET.ParseError):
        port.load_workbook(io.BytesIO(replace_sheet_xml(b"<worksheet><sheetData><row><c><v>1</v></row></sheetData>")))
    defused = pytest.importorskip("defusedxml.common")
    if not port.DEFUSEDXML:
        pytest.skip("OPENPYXL_DEFUSEDXML is disabled")
    dtd = (
        f'<!DOCTYPE worksheet [<!ENTITY x "boom">]><worksheet xmlns="{MAIN_NS}">'
        '<sheetData><row r="1"><c r="A1" t="str"><v>&x;</v></c></row></sheetData></worksheet>'
    ).encode()
    with pytest.raises(ValueError, match="could not read worksheets") as error:
        port.load_workbook(io.BytesIO(replace_sheet_xml(dtd)))
    assert type(error.value.__cause__) is defused.EntitiesForbidden
    assert error.value.__cause__.__context__ is None


def test_monkeypatch_is_noticed_and_used(monkeypatch: pytest.MonkeyPatch) -> None:
    """Guard detects monkeypatches on parse_cell, Cell.__init__, and write_cell."""
    wb = port.Workbook()
    wb.active["A1"] = 1
    data, calls = save_bytes(wb), []
    orig_parse, orig_init, orig_write = (
        sheet_reader.WorkSheetParser.parse_cell,
        cell_mod.Cell.__init__,
        cell_writer.write_cell,
    )

    def patched_parse(self: Any, element: Any) -> Any:
        calls.append("p")
        return orig_parse(self, element)

    def patched_init(self: Any, *args: Any, **kwargs: Any) -> None:
        calls.append("i")
        orig_init(self, *args, **kwargs)

    def patched_write(xf: Any, ws: Any, cell: Any, styled: Any = None) -> Any:
        calls.append("w")
        return orig_write(xf, ws, cell, styled)

    monkeypatch.setattr(sheet_reader.WorkSheetParser, "parse_cell", patched_parse)
    assert not _fast.reading.is_same()
    port.load_workbook(io.BytesIO(data))
    monkeypatch.undo()
    assert "p" in calls and _fast.reading.is_same()
    monkeypatch.setattr(cell_mod.Cell, "__init__", patched_init)
    assert not _fast.reading.is_same() and not _fast.writing.is_same()
    port.load_workbook(io.BytesIO(data))
    monkeypatch.undo()
    assert "i" in calls and _fast.reading.is_same() and _fast.writing.is_same()
    monkeypatch.setattr(cell_writer, "write_cell", patched_write)
    assert not _fast.writing.is_same()
    monkeypatch.setattr(sheet_writer, "write_cell", patched_write)
    save_bytes(wb)
    assert "w" in calls


def test_subclasses_copy_and_pickle() -> None:
    """Subclasses keep overridden methods; copies and pickles preserve objects."""
    seen: list[str] = []

    def parse_override(self: Any, element: Any) -> Any:
        seen.append("p")
        return sheet_reader.WorkSheetParser.parse_cell(self, element)

    def dim_override(self: Any) -> str:
        seen.append("s")
        return Worksheet.calculate_dimension(self)

    parser_cls = type("OwnParser", (sheet_reader.WorkSheetParser,), {"parse_cell": parse_override})
    assert len(list(parser_cls(io.BytesIO(sheet_xml_with_rows(2)), []).parse())) == 2 and len(seen) == 4
    ws = type("OwnSheet", (Worksheet,), {"calculate_dimension": dim_override})(port.Workbook(), "Own")
    ws.cell(1, 1, 9)
    assert ws.calculate_dimension() == "A1:A1" and "s" in seen

    wb = port.Workbook()
    wb.active["A1"], wb.active["A1"].font = "orig", Font(bold=True)
    shallow = copy.copy(wb)
    assert shallow.active["A1"].value == "orig" and shallow.active["A1"].font.bold is True
    for obj in (
        Font(bold=True, size=12),
        PatternFill("solid", fgColor="FF0000"),
        Comment("note", "author"),
        ArrayFormula("A1:A2", "=SUM(B1:B2)"),
        CellRange("B2:D5"),
    ):
        restored = pickle.loads(pickle.dumps(obj))
        assert (
            restored == obj if type(obj) is not ArrayFormula else (restored.ref, restored.text) == (obj.ref, obj.text)
        )


def test_threads_epoch_and_invalid_date() -> None:
    """Eight threads run safely; 1904 dates round-trip; bad date serials warn."""
    errors: list[BaseException] = []
    results: list[list[tuple[int, str]]] = []
    lock = threading.Lock()

    def worker() -> None:
        try:
            wb = port.Workbook()
            for idx in range(1, 51):
                wb.active.append([idx, f"t-{idx}"])
            loaded = port.load_workbook(io.BytesIO(save_bytes(wb))).active
            with lock:
                results.append([(loaded.cell(i, 1).value, loaded.cell(i, 2).value) for i in range(1, 51)])
        except BaseException as exc:
            with lock:
                errors.append(exc)

    threads = [threading.Thread(target=worker) for _ in range(8)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert not errors and results == [[(i, f"t-{i}") for i in range(1, 51)]] * 8
    wb = port.Workbook()
    wb.epoch, sample = CALENDAR_MAC_1904, dt.datetime(2024, 6, 1, 12, 30)
    wb.active["A1"] = sample
    loaded = port.load_workbook(io.BytesIO(save_bytes(wb)))
    assert loaded.epoch == CALENDAR_MAC_1904 and loaded.active["A1"].value == sample
    bad = port.Workbook()
    bad.active["A1"], bad.active["A1"].number_format = 99999999, "yyyy-mm-dd"
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        cell = port.load_workbook(io.BytesIO(save_bytes(bad))).active["A1"]
    assert cell.value == "#VALUE!" and cell.data_type == "e" and any(w.category is UserWarning for w in seen)


def test_deep_nesting_and_long_input() -> None:
    """Deeply nested extension XML and a 20,000-cell workbook finish cleanly in time."""
    nested = "<a>" * 40 + "<b/>" + "</a>" * 40
    xml = wrap_sheet(f'<sheetData><row r="1"><c r="A1"><v>5</v></c></row></sheetData><extLst>{nested}</extLst>')
    assert port.load_workbook(io.BytesIO(replace_sheet_xml(xml))).active["A1"].value == 5
    start = time.monotonic()
    wb = port.Workbook()
    for idx in range(1, 10001):
        wb.active.append([idx, f"item-{idx}"])
    loaded = port.load_workbook(io.BytesIO(save_bytes(wb))).active
    assert loaded.max_row == 10000 and loaded.cell(10000, 2).value == "item-10000"
    assert time.monotonic() - start < 15.0
