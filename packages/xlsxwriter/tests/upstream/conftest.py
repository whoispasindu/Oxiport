"""Runs the original tests against oxiport_xlsxwriter."""

import importlib
import pathlib
import pkgutil
import sys
import tarfile

import pytest

import oxiport_xlsxwriter

HERE = pathlib.Path(__file__).parent

for _module in pkgutil.iter_modules(oxiport_xlsxwriter.__path__, "oxiport_xlsxwriter."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_xlsxwriter"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]
oxiport_xlsxwriter.__path__.append(str(HERE / "xlsxwriter"))


@pytest.fixture(scope="session")
def _files(tmp_path_factory):
    """The files that the tests read. They are packed because there are more than a thousand."""
    folder = tmp_path_factory.mktemp("upstream")
    tests = folder / "xlsxwriter" / "test"
    with tarfile.open(HERE / "files.tar.xz") as archive:
        for member in archive:
            path = tests / member.name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(archive.extractfile(member).read())
    (tests / "comparison" / "output").mkdir(exist_ok=True)
    return folder


@pytest.fixture(autouse=True)
def _in_files(_files, monkeypatch):
    monkeypatch.chdir(_files)
