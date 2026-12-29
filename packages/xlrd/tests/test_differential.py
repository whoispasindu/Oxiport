"""Compare the complete workbook graph, errors and public views with xlrd."""

from __future__ import annotations

import contextlib
import io
import random
import struct
from array import array
from types import MethodType

import pytest

import oxiport_xlrd as port

from . import samples as s


def typename(value):
    cls = type(value)
    return (cls.__module__.replace("oxiport_xlrd", "xlrd"), cls.__qualname__)


def freeze(value, seen):
    """Keep order and shared mutable objects. Ignore the two measured durations."""
    kind = typename(value)
    if isinstance(value, float):
        return kind, struct.pack("<d", value)
    if isinstance(value, (str, bytes, int, type(None))):
        return kind, value
    if isinstance(value, MethodType):
        return kind, value.__name__, freeze(value.__self__, seen)
    if id(value) in seen:
        return kind, seen[id(value)]
    seen[id(value)] = len(seen)
    if isinstance(value, array):
        return kind, value.typecode, value.tobytes()
    if isinstance(value, (tuple, list)):
        return kind, tuple(freeze(x, seen) for x in value)
    if isinstance(value, (bytearray, memoryview)):
        return kind, bytes(value)
    if isinstance(value, io.StringIO):
        return kind, value.getvalue(), value.tell()
    if isinstance(value, dict):
        return kind, tuple((freeze(k, seen), freeze(v, seen)) for k, v in value.items())
    attributes = list(vars(value)) if hasattr(value, "__dict__") else []
    attributes.extend(getattr(value, "__slots__", ()))
    attrs = []
    for key in attributes:
        if hasattr(value, key):
            item = getattr(value, key)
            attrs.append(
                (key, typename(item) if key in ("load_time_stage_1", "load_time_stage_2") else freeze(item, seen))
            )
    return kind, attrs


def error(exc):
    if exc is None:
        return None
    return typename(exc), str(exc), error(exc.__cause__), error(exc.__context__), exc.__suppress_context__


def outcome(func, *args, **kwargs):
    output = io.StringIO()
    with contextlib.redirect_stdout(output):
        try:
            state = ("ok", func(*args, **kwargs))
        except Exception as exc:
            state = ("error", error(exc))
    return freeze((state, args, kwargs, output.getvalue()), {})


def views(book):
    results = []
    for sheet in book.sheets():
        assert sheet.book is book
        assert sheet._xf_index_to_xl_type_map is book._xf_index_to_xl_type_map
        aliases = {}
        rows = []
        for i, cells in enumerate(sheet.get_rows()):
            values = sheet.row_values(i)
            for j, cell in enumerate(cells):
                assert cell.value is values[j] is sheet.cell_value(i, j)
            refs = [aliases.setdefault(id(v), len(aliases)) for v in values]
            rows.append((values, sheet.row_types(i), cells, refs, sheet.row_slice(i, -3, -1)))
        results.append(rows)
    return book, results


def opened(lib, data, **options):
    def read(payload, log):
        return views(lib.open_workbook(file_contents=payload, logfile=log, **options))

    return outcome(read, data, io.StringIO())


def generated(rng):
    parts = []
    for i in range(rng.randrange(1, 9)):
        for j in sorted(rng.sample(range(12), rng.randrange(1, 10))):
            mode = rng.randrange(7)
            if mode == 0:
                part = s.number(i, j, rng.uniform(-1e20, 1e20))
            elif mode == 1:
                part = s.cell(0x27E, i, j, rng.randbytes(4))
            elif mode == 2:
                part = s.cell(0x205, i, j, bytes([rng.randrange(256), rng.randrange(2)]))
            elif mode == 3:
                part = s.formula(i, j, rng.randbytes(8))
            elif mode == 4:
                part = s.cell(0x201, i, j)
            elif mode == 5:
                part = s.text_formula(i, j, rng.choice(["", "yes", "字 é", "😀", "\x00"]))
            else:
                text = rng.choice(["", "a\r\nb", "😀", "a\u2028b", "é", "字", "\r", "\x00"])
                raw = text.encode("utf-16-le")
                part = s.cell(0x204, i, j, struct.pack("<HB", len(raw) // 2, 1) + raw)
            parts.append(part)
    if rng.randrange(3) == 0:
        rng.shuffle(parts)
    return s.workbook(b"".join(parts))


@pytest.mark.parametrize("version", [20, 30, 40])
def test_contiguous_bof(original, version):
    data = s.compound(s.early(version))
    assert opened(port, data) == opened(original, data)


@pytest.mark.parametrize("flags", range(8))
def test_options(original, flags):
    options = dict(formatting_info=bool(flags & 1), ragged_rows=bool(flags & 2), on_demand=bool(flags & 4))
    for data in [s.written(), s.shared(), s.unusual(), s.compound(s.shared(), True)]:
        assert opened(port, data, **options) == opened(original, data, **options)


@pytest.mark.parametrize("seed", [3, 101, 4993])
def test_random(original, seed):
    rng = random.Random(seed)
    for i in range(32):
        data = generated(rng)
        if i % 4 == 0:
            data = data[: rng.randrange(len(data))]
        options = dict(formatting_info=bool(i & 1), ragged_rows=bool(i & 2))
        assert opened(port, data, **options) == opened(original, data, **options)


@pytest.mark.parametrize("seed", [71, 719, 7193])
def test_formats(original, seed):
    rng = random.Random(seed)
    for _ in range(30):
        data = s.workbook(s.number(0, 0, 123.45), globals_=s.record(0xE0, rng.randbytes(20)))
        assert opened(port, data) == opened(original, data)


@pytest.mark.parametrize(
    "end",
    [
        s.text_formula(4, 0, "short", count=9),
        s.text_formula(4, 0, "long", count=2),
        s.text_formula(4, 0, "ab", count=4) + s.record(0x3C, b"\0cd"),
        s.text_formula(4, 0, "\ud800"),
        s.text_formula(4, 0, "array", between=s.record(0x221, bytes(14))),
        s.text_formula(4, 0, "array", between=s.record(0x221, bytes(9))),
        s.text_formula(4, 0, "other", between=s.record(0x55, bytes(14))),
        s.text_formula(4, 0, "column")[:-20],
        s.formula(4, 0, bytes(6) + b"\xff\xff") + s.record(0x207, b"\0\0"),
        s.formula(4, 0, bytes(6) + b"\xff\xff") + s.number(4, 1, 5),
    ],
)
def test_text_formulas(original, end):
    cells = b"".join(s.text_formula(i, j, f"{i} {j}") for i in range(4) for j in range(3))
    data = s.workbook(cells + end + s.number(5, 0, 1))
    assert opened(port, data) == opened(original, data)


def test_sst_boundaries(original):
    for i, chunk in enumerate(s.continued()):
        for n in range(len(chunk) + 1):
            parts = s.continued()
            parts[i] = chunk[:n]
            assert outcome(port.book.unpack_SST_table, parts, 2) == outcome(original.book.unpack_SST_table, parts, 2)


def test_wrong_inputs(original):
    for data in [None, 5, [], {}, "\ud800", 10**400, b"", b"wrong", bytearray(s.shared())]:
        assert opened(port, data) == opened(original, data)


def test_error_after_cells(original):
    for bad in [s.number(2, 256, 3), s.cell(0xFD, 2, 1, bytes(4)), s.record(0x203, b"a")]:
        data = s.workbook(s.number(0, 0, 1) + s.number(1, 1, 2) + bad)
        assert opened(port, data) == opened(original, data)


def test_tools(original, tmp_path):
    path = tmp_path / "sheet.xls"
    path.write_bytes(s.written())
    for name in ["dump", "count_records"]:
        assert outcome(getattr(port, name), str(path), io.StringIO()) == outcome(
            getattr(original, name), str(path), io.StringIO()
        )


@pytest.mark.parametrize("ragged", [False, True])
@pytest.mark.parametrize("formatting", [False, True])
def test_partial_record_state(original, ragged, formatting):
    prefix = b"".join(s.number(i, i % 5, i + 0.25) for i in range(10))
    bad = s.record(0xBD, struct.pack("<HHHiHiH", 10, 0, 0, 6, 999, 10, 1))
    data = s.workbook(prefix + bad)

    def read(lib):
        book = lib.open_workbook(
            file_contents=data, logfile=io.StringIO(), on_demand=True, ragged_rows=ragged, formatting_info=formatting
        )
        book._position = book._sh_abs_posn[0]
        book.getbof(16)
        sheet = lib.sheet.Sheet(book, book._position, "S", 0)
        return outcome(sheet.read, book), freeze(sheet, {})

    assert read(port) == read(original)


def test_changed_map(original):
    class CellTypes(dict):
        def __getitem__(self, key):
            return 3

    data = s.workbook(b"".join(s.number(i, 0, i) for i in range(16)))

    def read(lib):
        book = lib.open_workbook(file_contents=data, on_demand=True, logfile=io.StringIO())
        book._xf_index_to_xl_type_map = CellTypes({0: 2})
        return freeze(views(book), {})

    assert read(port) == read(original)


@pytest.mark.parametrize("verbosity", [1, 2, 4])
def test_logging(original, verbosity):
    data = s.unusual()
    assert opened(port, data, verbosity=verbosity) == opened(original, data, verbosity=verbosity)


def test_out_of_order(original):
    cells = [(0, 0), (3, 1), (4, 3), (2, 8), (1, 2), (4, 0), (5, 5), (5, 1), (12, 2)]
    data = s.workbook(b"".join(s.number(i, j, i + j / 100) for i, j in cells))
    for ragged in (False, True):
        assert opened(port, data, ragged_rows=ragged) == opened(original, data, ragged_rows=ragged)
