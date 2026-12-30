"""Connects the Python code to the Rust code.

Everything that `library` has gives nothing when the original code has to do the work.
"""

import csv
import html
import io
from importlib import import_module

import wcwidth

from oxiport_prettytable._guard import is_same


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name):
        return lambda *arguments: None


library = _Nothing()
__oxiport_version__ = None


def csv_delimiter(options):
    """Return the supported delimiter for plain CSV options."""
    if not options:
        return ","
    if len(options) == 1:
        ((key, value),) = options.items()
        if type(key) is str and key == "delimiter" and type(value) is str and len(value) == 1:
            return value
    return None


def start(module):
    """Get ready, when the library is loaded completely. `module` has its names."""
    global library, __oxiport_version__
    try:
        core = import_module("oxiport_prettytable._core")
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        from importlib.metadata import version

        core = None
        __oxiport_version__ = version("oxiport-prettytable")
    else:
        __oxiport_version__ = core.__version__
    module["__oxiport_version__"] = __oxiport_version__
    if core is not None and core.is_home():
        library = core.Library(module, (wcwidth, html.escape, csv.writer, io.StringIO), is_same)
