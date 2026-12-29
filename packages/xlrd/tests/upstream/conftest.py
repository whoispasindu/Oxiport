"""Runs the unmodified tests of xlrd against the port. `python scripts/samples.py xlrd` gets their sample files."""

import sys

import pytest

import oxiport_xlrd
from oxiport_xlrd import biffh, book, formatting, sheet, timemachine, xldate

PORT = {"xlrd": oxiport_xlrd}
PORT.update((f"xlrd.{module.__name__.split('.')[-1]}", module) for module in (biffh, book, formatting, sheet))
PORT.update({"xlrd.timemachine": timemachine, "xlrd.xldate": xldate})


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report():
    """The tests import `xlrd` while pytest collects them. Our own tests need the original under that name."""
    saved = {name: sys.modules.pop(name) for name in list(sys.modules) if name.split(".")[0] == "xlrd"}
    sys.modules.update(PORT)
    try:
        return (yield)
    finally:
        for name in PORT:
            del sys.modules[name]
        sys.modules.update(saved)
