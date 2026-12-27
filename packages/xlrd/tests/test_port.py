"""Public behaviour, guard checks and hostile inputs."""

import copy
import io
import pickle
from array import array
from datetime import datetime
from struct import pack

import pytest

import oxiport_xlrd as port
from oxiport_xlrd import _fast

from . import samples as s


def test_versions():
    assert port.__version__ == "2.0.2"
    assert port.__oxiport_version__ == "0.1.0"


@pytest.mark.parametrize("version", [20, 30, 40, 50, 70])
@pytest.mark.parametrize("container", [None, False, True])
def test_early(version, container):
    stream = s.early(version)
    if container is not None:
        stream = s.compound(stream, container)
    book = port.open_workbook(file_contents=stream)
    assert book.biff_version == version
    sheet = book.sheet_by_index(0)
    assert sheet.row_values(0) == [-2.5, "old", ""]
    assert sheet.row_values(1) == ["", "", 7.0]


@pytest.mark.parametrize("ragged", [False, True])
@pytest.mark.parametrize("formatting", [False, True])
def test_records(ragged, formatting):
    book = port.open_workbook(file_contents=s.unusual(), ragged_rows=ragged, formatting_info=formatting)
    sheet = book.sheet_by_index(0)
    assert (sheet.nrows, sheet.ncols, sheet._dimnrows) == (5, 5, 999999999)
    assert sheet.row_values(0) == [-1.23, 5.0, 2.5, "éd", "a"]
    assert sheet.rich_text_runlist_map[0, 4] == [(0, 7)]
    assert sheet.row_values(1, 0, 3) == ["ok"] * 3
    assert sheet.row_len(1) == (3 if ragged else 5)
    assert sheet.row_types(3, 0, 3) == array("B", [5, 4, 2])
    assert sheet.row_types(4, 0, 3) == array("B", [4, 5, 1])
    if formatting:
        assert sheet._cell_xf_indexes[2] == array("h", [-1, 0, -1, 1, 2])
    else:
        assert sheet._cell_xf_indexes == []


def test_continued_rich_and_phonetic():
    assert _fast.library.unpack_sst(s.continued(), 2) == (["Aé日本", "🚲"], {0: [(0, 1), (2, 3)]})
    book = port.open_workbook(file_contents=s.shared(), formatting_info=True, on_demand=True)
    sheet = book.sheet_by_name("S")
    assert sheet.cell_value(0, 0) is sheet.cell_value(0, 2) is book._sharedstrings[0]
    assert sheet.rich_text_runlist_map[0, 0] is sheet.rich_text_runlist_map[0, 2] is book._rich_text_runlist_map[0]


@pytest.mark.parametrize("mapped", [True, False])
@pytest.mark.parametrize("lazy", [True, False])
def test_disk(tmp_path, mapped, lazy):
    path = tmp_path / "book.xls"
    path.write_bytes(s.written())
    with port.open_workbook(path, use_mmap=mapped, formatting_info=True, on_demand=lazy) as book:
        assert book.sheet_loaded(0) is not lazy
        sheet = book.sheet_by_name("dates")
        assert sheet.cell_type(0, 0) == port.XL_CELL_DATE
        assert port.xldate_as_datetime(sheet[0, 0].value, book.datemode) == datetime(2020, 2, 29)
        assert sheet.merged_cells == [(1, 3, 0, 3)]
        if lazy:
            book.unload_sheet(1)
            assert book.sheet_by_index(1) is not sheet
        assert list(book.sheet_by_index(0).get_rows())[0][2].value == "test\r\né"
    assert book.mem is None


def test_copy_and_pickle():
    book = port.open_workbook(file_contents=s.written(), logfile=io.StringIO())
    for made in [copy.deepcopy(book), pickle.loads(pickle.dumps(book))]:
        sh = made.sheet_by_index(0)
        assert sh.book is made
        assert sh._xf_index_to_xl_type_map is made._xf_index_to_xl_type_map
        assert sh.row_values(0) == book.sheet_by_index(0).row_values(0)
        assert type(sh.row(0)[0]) is port.sheet.Cell


class Counter:
    def __init__(self, library):
        self.library = library
        self.answers = []

    def __getattr__(self, name):
        def read(*args):
            made = getattr(self.library, name)(*args)
            self.answers.append((name, made))
            return made

        return read


@pytest.mark.parametrize("formatting", [False, True])
@pytest.mark.parametrize("ragged", [False, True])
def test_rust_runs(monkeypatch, formatting, ragged):
    counter = Counter(_fast.library)
    monkeypatch.setattr(_fast, "library", counter)
    port.open_workbook(file_contents=s.written(64), formatting_info=formatting, ragged_rows=ragged)
    assert {name for name, _ in counter.answers} == {"read_cells", "unpack_sst", "xf"}
    assert all(value is not None for _, value in counter.answers)
    assert sum(value for name, value in counter.answers if name == "read_cells") >= 500


def test_rust_reads_text_formulas(monkeypatch):
    counter = Counter(_fast.library)
    monkeypatch.setattr(_fast, "library", counter)
    shared = s.record(0x4BC, bytes(14))
    cells = b"".join(
        s.number(i, 0, i) + s.text_formula(i, 1, f"né {i}", between=shared[: i % 2 * 18]) for i in range(40)
    )
    sheet = port.open_workbook(file_contents=s.workbook(cells)).sheet_by_index(0)
    assert sheet.col_values(1) == [f"né {i}" for i in range(40)]
    assert sheet.col_types(1) == [port.XL_CELL_TEXT] * 40
    assert sum(value for name, value in counter.answers if name == "read_cells") >= 140


def test_changed_text_reader(monkeypatch):
    monkeypatch.setattr(port.sheet.Sheet, "string_record_contents", lambda self, data: "changed")
    stream = s.workbook(b"".join(s.text_formula(i, 0, "text") for i in range(9)))
    assert port.open_workbook(file_contents=stream).sheet_by_index(0).col_values(0) == ["changed"] * 9


def test_guard(monkeypatch):
    stream = s.workbook(s.cell(0x27E, 0, 0, pack("<i", 22)) * 10)
    monkeypatch.setattr(port.sheet, "unpack_RK", lambda raw: 48.0)
    assert port.open_workbook(file_contents=stream).sheet_by_index(0).cell_value(0, 0) == 48.0


def test_method(monkeypatch):
    put = port.sheet.Sheet.put_cell_unragged

    def changed(self, row, col, kind, value, xf):
        put(self, row, col, kind, value + 3, xf)

    monkeypatch.setattr(port.sheet.Sheet, "put_cell_unragged", changed)
    stream = s.workbook(s.number(0, 0, 2) + s.number(1, 0, 3) + s.record(0x1234, bytes(128)))
    assert port.open_workbook(file_contents=stream).sheet_by_index(0).col_values(0) == [5, 6]


def test_sst_declines():
    class Parts(list):
        pass

    assert _fast.library.unpack_sst(Parts(s.continued()), 2) is None
    assert _fast.library.unpack_sst([bytes(8)], 10**500) is None
    assert _fast.library.unpack_sst([bytes(8) + b"\1\0\1\0\xd8"], 1) is None
    with pytest.raises(UnicodeDecodeError):
        port.book.unpack_SST_table([bytes(8) + b"\1\0\1\0\xd8"], 1)


def test_long_string():
    parts = [bytes(8) + pack("<HB", 65535, 0) + b"A" * 65535]
    assert _fast.library.unpack_sst(parts, 1) == (["A" * 65535], {})


def test_cyclic_short_chain():
    doc = object.__new__(port.compdoc.CompDoc)
    with pytest.raises(port.compdoc.CompDocError, match="Cyclic"):
        doc._get_stream(b"a", 0, [0], 1, 0, 1)


def test_ignored_records(monkeypatch):
    block = s.record(0xD7, bytes(8)) + s.record(0x7777, b"unknown")
    data = s.workbook(b"".join(s.number(i, 0, i) + block for i in range(40)))
    counter = Counter(_fast.library)
    monkeypatch.setattr(_fast, "library", counter)
    sheet = port.open_workbook(file_contents=data).sheet_by_index(0)
    assert sheet.col_values(0) == list(range(40))
    assert counter.answers == [("read_cells", 120)]


def test_guard_after_docstrings(monkeypatch):
    monkeypatch.setattr(port.sheet.Sheet, "__doc__", "New text")
    counter = Counter(_fast.library)
    monkeypatch.setattr(_fast, "library", counter)
    data = s.workbook(b"".join(s.number(i, 0, i) for i in range(10)))
    port.open_workbook(file_contents=data)
    assert counter.answers == [("read_cells", 10)]


def test_constant(monkeypatch):
    data = s.workbook(b"".join(s.cell(0x205, i, 0, b"\1\0") for i in range(20)))
    monkeypatch.setattr(port.sheet, "XL_CELL_BOOLEAN", 5)
    sheet = port.open_workbook(file_contents=data).sheet_by_index(0)
    assert sheet.col_types(0) == [5] * 20


def test_split_surrogate():
    chunks = [bytes(8) + b"\2\0\1\0\xd8", b"\1\0\xdc"]
    assert _fast.library.unpack_sst(chunks, 1) is None
    with pytest.raises(UnicodeDecodeError):
        port.book.unpack_SST_table(chunks, 1)


def test_long_continuation():
    chunks = [bytes(8) + pack("<HB", 20000, 1) + "日".encode("utf-16-le") * 10000, b"\0" + b"a" * 10000]
    assert _fast.library.unpack_sst(chunks, 1) == (["日" * 10000 + "a" * 10000], {})
