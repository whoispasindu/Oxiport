"""Connects the Python code to the Rust code, which reads and writes the rows of sheets and the shared strings."""

import datetime
from array import array
from xml.etree.ElementTree import Element

from oxiport_openpyxl._guard import Watched

core = types = reading = writing = None


def start():
    """Get ready, when the library is loaded completely."""
    global core, types
    try:
        from oxiport_openpyxl import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return None
    if _core.is_home():
        _watch()
        types = _core.Types(_objects())
        core = _core
    return _core.__version__


def bounds(cells):
    """The smallest and the largest row and column of `cells`, or nothing if the original code has to look."""
    return core.bounds(cells) if core is not None else None


def _watch():
    """Remember what the Rust code repeats."""
    global reading, writing
    from oxiport_openpyxl.cell import _writer as cell_writer
    from oxiport_openpyxl.cell import cell, read_only, text
    from oxiport_openpyxl.reader import strings as shared
    from oxiport_openpyxl.styles import cell_style, styleable
    from oxiport_openpyxl.utils import cell as names
    from oxiport_openpyxl.utils import datetime as dates
    from oxiport_openpyxl.worksheet import _read_only, _reader, _write_only
    from oxiport_openpyxl.worksheet import _writer as sheet_writer

    cells = (cell, cell.Cell, cell.MergedCell, styleable.StyleableObject, cell_style.StyleArray)
    reading = Watched(
        *cells, _reader, _reader.WorkSheetParser, _reader.WorksheetReader, shared, text.Text, names, dates,
        read_only, read_only.ReadOnlyCell, _read_only.ReadOnlyWorksheet,
    )  # fmt: skip
    writing = Watched(
        *cells, cell_writer, sheet_writer, sheet_writer.WorksheetWriter, names, dates, _write_only.WriteOnlyWorksheet
    )


def _objects():
    """What the Rust code makes, compares and calls."""
    from oxiport_openpyxl.cell import cell, read_only
    from oxiport_openpyxl.styles import cell_style
    from oxiport_openpyxl.utils import datetime as dates

    return {
        "Cell": cell.Cell,
        "MergedCell": cell.MergedCell,
        "ReadOnlyCell": read_only.ReadOnlyCell,
        "EMPTY_CELL": read_only.EMPTY_CELL,
        "StyleArray": cell_style.StyleArray,
        "new_array": array.__new__,
        "new_object": object.__new__,
        "Element": Element,
        "datetime": datetime.datetime,
        "date": datetime.date,
        "time": datetime.time,
        "timedelta": datetime.timedelta,
        "to_excel": dates.to_excel,
        "from_ISO8601": dates.from_ISO8601,
        "from_excel": dates.from_excel,
        "WINDOWS_EPOCH": dates.WINDOWS_EPOCH,
        "MAC_EPOCH": dates.MAC_EPOCH,
        "WriteOnlyCell": cell.WriteOnlyCell,
    }
