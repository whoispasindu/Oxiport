"""Writes the rows of sheets with the Rust code. Rows with something rare go to the original code."""

from contextlib import contextmanager
from io import BytesIO

from oxiport_openpyxl import _fast


@contextmanager
def shared_file(writer):
    """The file of `writer`, open for its XML writer and for the Rust code, if Rust can help."""
    from oxiport_openpyxl import LXML
    from oxiport_openpyxl.worksheet._writer import WorksheetWriter

    out = writer.out
    if (
        _fast.core is None
        or type(writer) is not WorksheetWriter
        or type(out) not in (str, BytesIO)
        or not _fast.writing.is_same()
    ):
        yield out
        return
    rust = _fast.core.RowWriter(_fast.types, writer.ws, LXML)
    if type(out) is BytesIO or not LXML:
        writer._rust = rust, out
        yield out
        return
    with open(out, "wb") as file:
        writer._rust = rust, file
        yield file


def rows_to_write(writer, xf):
    """The rows that `writer` still has to write. Rust writes the others."""
    if writer._rust is None or not _can_put(xf):
        yield from writer.rows()
        return
    rust, file = writer._rust
    found = rust.rows(writer.ws._cells, writer.ws.row_dimensions)
    if found is None:
        yield from writer.rows()
        return
    for item in found:
        if type(item) is bytes:
            _put(xf, file, item)
        else:
            yield item


def write_values(writer, xf, row, index):
    """Write a row of plain values. Gives False if the original code has to do it."""
    if writer._rust is None or not _can_put(xf):
        return False
    rust, file = writer._rust
    data = rust.values(row, index)
    if data is None:
        return False
    _put(xf, file, data)
    return True


def _can_put(xf):
    """Whether `xf` is lxml's writer, or the other one in a version whose file we know."""
    from oxiport_openpyxl import LXML

    return LXML or callable(getattr(xf, "_file", None))


def _put(xf, file, data):
    """Put finished XML between the elements that the XML writer `xf` makes.

    lxml writes bytes to our file. The other writer has its own file, which may change line ends as the system does.
    """
    from oxiport_openpyxl import LXML

    if LXML:
        xf.flush()
        file.write(data)
    else:
        xf._file(data.decode("utf-8"))
