"""Connects the Python code to the Rust code."""

from __future__ import annotations

import copyreg
import io
import sys
from collections import defaultdict
from functools import wraps


class Slow:
    """Stands for the Rust code where it can not be used. The original code then does everything."""

    def write(self, sheet, arguments, kind):
        return None

    def write_many(self, sheet, row, column, data, cell_format, is_row):
        return None

    def write_rows(self, sheet):
        return False

    def write_single_row(self, sheet, current):
        return False

    def write_strings(self, strings):
        return False

    def widths(self, sheet):
        return None

    def put(self, table, row, column, cell):
        return False

    def table(self):
        return defaultdict(dict)


library: object = Slow()
Table: type = type(None)
__oxiport_version__ = "0.1.0"


def cell_method(kind, convert):
    """Make a method such as `write()` try the Rust code first. `kind` is a number of `Kind` there."""

    def decorate(method):
        original = convert(method)

        @wraps(method)
        def cell_wrapper(self, *args, **kwargs):
            if not kwargs:
                done = library.write(self, args, kind)
                if done is not None:
                    return done
            return original(self, *args, **kwargs)

        return cell_wrapper

    return decorate


def store(sheet, row, column, cell) -> None:
    """Put a cell into a sheet."""
    if not library.put(sheet.__dict__["table"], row, column, cell):
        sheet.table[row][column] = cell


def as_dictionary(table):
    """The cells of a table as the original library keeps them."""
    dictionary = defaultdict(dict)
    library.fill(table, dictionary)
    return dictionary


def dictionary(sheet):
    """The cells of a sheet. From now on the sheet itself keeps them like this."""
    try:
        table = sheet.__dict__["table"]
    except KeyError:
        message = f"{type(sheet).__name__!r} object has no attribute 'table'"
        raise AttributeError(message) from None
    if type(table) is Table:
        table = sheet.__dict__["table"] = as_dictionary(table)
    return table


def cells(sheet, *limits):
    """The cells between two rows and two columns, for reading only. There may be more cells."""
    table = sheet.__dict__["table"]
    if type(table) is not Table:
        return table
    found = defaultdict(dict)
    library.fill(table, found, limits)
    return found


def _reduce(table):
    dictionary = as_dictionary(table)
    return defaultdict, (dict,), None, None, iter(dictionary.items())


def start() -> None:
    """Get ready, when the library is loaded completely."""
    global library, Table, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    __oxiport_version__ = _core.__version__
    if not _core.is_home():
        return
    names = ("worksheet", "sharedstrings", "xmlwriter", "utility")
    modules = [vars(sys.modules[f"{__package__}.{name}"]) for name in names]
    library = _core.Library(*modules, modules[0]["Format"], [io.StringIO, io.TextIOWrapper])
    Table = type(library.table())
    copyreg.pickle(Table, _reduce)
