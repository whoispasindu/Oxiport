"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import io, struct
import LIB
entry = struct.pack("<HHII", 0x112, 3, 1, 1) + struct.pack("<HHII", 0x11A, 5, 1, 38)
data = b"II*\0\x08\0\0\0" + struct.pack("<H", 2) + entry + b"\0" * 4 + struct.pack("<II", 72, 1)
def show(**options):
    print({name: repr(tag) for name, tag in LIB.process_file(io.BytesIO(data), **options).items()})
show()
show(builtin_types=True)
print(LIB.process_file(io.BytesIO(b"nothing")), LIB.__version__)
"""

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
        return interpreters.create(isolated=False) if sys.version_info >= (3, 10) else interpreters.create()

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

CHANGES = {
    "replaced table": r"""
import io, struct
import LIB
entry = struct.pack("<HHII", 0x112, 3, 1, 1) + struct.pack("<HHII", 0x11A, 5, 1, 38)
data = b"II*\0\x08\0\0\0" + struct.pack("<H", 2) + entry + b"\0" * 4 + struct.pack("<II", 72, 1)
def show(**options):
    print({name: repr(tag) for name, tag in LIB.process_file(io.BytesIO(data), **options).items()})
show()

from LIB.core import exif_header
exif_header.EXIF_TAGS = {0x112: ("Mine", None)}
show()
""",
    "replaced method": r"""
import io, struct
import LIB
entry = struct.pack("<HHII", 0x112, 3, 1, 1) + struct.pack("<HHII", 0x11A, 5, 1, 38)
data = b"II*\0\x08\0\0\0" + struct.pack("<H", 2) + entry + b"\0" * 4 + struct.pack("<II", 72, 1)
def show(**options):
    print({name: repr(tag) for name, tag in LIB.process_file(io.BytesIO(data), **options).items()})
show()

from LIB.core.exif_header import ExifHeader
old = ExifHeader.dump_ifd
def dump_ifd(self, *args, **kwargs):
    print("dump")
    return old(self, *args, **kwargs)
ExifHeader.dump_ifd = dump_ifd
show()
ExifHeader.dump_ifd = old
show()
""",
    "replaced functions": r"""
import io, struct
import LIB
entry = struct.pack("<HHII", 0x112, 3, 1, 1) + struct.pack("<HHII", 0x11A, 5, 1, 38)
data = b"II*\0\x08\0\0\0" + struct.pack("<H", 2) + entry + b"\0" * 4 + struct.pack("<II", 72, 1)
def show(**options):
    print({name: repr(tag) for name, tag in LIB.process_file(io.BytesIO(data), **options).items()})
show()

LIB.convert_types = lambda tags: {"x": 1}
show(builtin_types=True)
LIB.determine_type = lambda file: (0, b"I", 0)
show()
""",
    "changed field types": r"""
import io, struct
import LIB
entry = struct.pack("<HHII", 0x112, 3, 1, 1) + struct.pack("<HHII", 0x11A, 5, 1, 38)
data = b"II*\0\x08\0\0\0" + struct.pack("<H", 2) + entry + b"\0" * 4 + struct.pack("<II", 72, 1)
def show(**options):
    print({name: repr(tag) for name, tag in LIB.process_file(io.BytesIO(data), **options).items()})
show()

from LIB.tags.fields import FIELD_DEFINITIONS, FieldType
FIELD_DEFINITIONS[FieldType.SHORT] = (2, "Mine")
show()
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("ExifRead"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_exifread")).split()
    assert upstream == same == "3.5.1"
    assert own == version("oxiport-exifread")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize(
    "kind",
    [
        "shared",
        pytest.param(
            "isolated",
            marks=pytest.mark.skipif(
                sys.version_info[:2] == (3, 12),
                reason="Python 3.12's own `pyexpat` does not support isolated interpreters",
            ),
        ),
    ],
)
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_exifread") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_exifread")).replace("oxiport_exifread", "exifread")
    assert ours == run(code.replace("LIB", "exifread"))
