"""Whole programs: versions, Ctrl+C, other programs that import `xlsxwriter`, threads and several interpreters."""

from __future__ import annotations

import importlib
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_xlsxwriter

WORK = """
import io, zipfile
import oxiport_xlsxwriter as port
file = io.BytesIO()
workbook = port.Workbook(file, {"in_memory": True})
sheet = workbook.add_worksheet()
sheet.write_row("A1", [1, 2.5, "text", None, True, "=A1*2"])
sheet.autofit()
workbook.close()
print(zipfile.ZipFile(file).read("xl/worksheets/sheet1.xml").partition(b"<sheetData>")[2].decode())
"""

ROWS = (
    '<row r="1" spans="1:6"><c r="A1"><v>1</v></c><c r="B1"><v>2.5</v></c><c r="C1" t="s"><v>0</v></c>'
    '<c r="E1" t="b"><v>1</v></c><c r="F1"><f>A1*2</f><v>0</v></c></row></sheetData>'
)

INTERPRETERS = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

def create(kind):
    if kind == "isolated":
        return interpreters.create()
    try:
        return interpreters.create("legacy")
    except TypeError:
        return interpreters.create(isolated=False)

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

RECIPE = """
import importlib, pkgutil, sys
import oxiport_xlsxwriter

sys.modules["xlsxwriter"] = oxiport_xlsxwriter
for found in pkgutil.iter_modules(oxiport_xlsxwriter.__path__, "oxiport_xlsxwriter."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
"""

PROGRAM = """
import io, xlsxwriter
from xlsxwriter.utility import xl_rowcol_to_cell
from xlsxwriter.workbook import Workbook

print(xlsxwriter.Workbook is Workbook, xl_rowcol_to_cell(1, 1), Workbook.__module__)
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, check=False)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_xlsxwriter.__version__ == "3.3.7"
    assert oxiport_xlsxwriter.__oxiport_version__ == version("oxiport-xlsxwriter")
    assert importlib.import_module("oxiport_xlsxwriter._core").__version__ == oxiport_xlsxwriter.__oxiport_version__


def test_other_programs():
    assert run("-c", RECIPE + PROGRAM).split() == [b"True", b"B2", b"oxiport_xlsxwriter.workbook"]


def test_the_original_is_not_imported():
    code = "import sys, oxiport_xlsxwriter; print([name for name in sys.modules if name.startswith('xlsxwriter')])"
    assert run("-c", code).strip() == b"[]"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).decode().split("=====")
    assert first.strip().startswith(ROWS)
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_threads():
    """Several threads can write to sheets of their own."""
    code = """
import io, threading, zipfile
import oxiport_xlsxwriter as port

def work(results):
    file = io.BytesIO()
    workbook = port.Workbook(file, {"in_memory": True})
    sheet = workbook.add_worksheet()
    for row in range(3000):
        sheet.write_row(row, 0, [row, "text", row * 0.5])
    workbook.close()
    results.append(zipfile.ZipFile(file).read("xl/worksheets/sheet1.xml"))

results = []
threads = [threading.Thread(target=work, args=(results,)) for _ in range(4)]
[thread.start() for thread in threads]
[thread.join() for thread in threads]
print(len(results), len(set(results)))
"""
    assert run("-c", code).split() == [b"4", b"1"]


def test_interrupts():
    """Ctrl+C also stops a long row."""
    code = """
import _thread, itertools, threading
import oxiport_xlsxwriter as port
import io, os, sys
sheet = port.Workbook(io.BytesIO(), {"in_memory": True}).add_worksheet()
threading.Timer(0.3, _thread.interrupt_main).start()
try:
    sheet.write_row(0, 0, itertools.repeat(None))
except KeyboardInterrupt:
    print("stopped", flush=True)
os._exit(0)
"""
    assert run("-c", code).strip() == b"stopped"
