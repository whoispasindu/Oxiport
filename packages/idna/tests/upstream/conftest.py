"""Runs the original tests against oxiport_idna."""

import importlib
import os
import pkgutil
import subprocess
import sys

import pytest

import oxiport_idna

for _module in pkgutil.walk_packages(oxiport_idna.__path__, "oxiport_idna."):
    if not _module.name.endswith(("__main__", "_core")):
        importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_idna"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]

_STAND_IN = """
import importlib, sys
import oxiport_idna
sys.modules["idna"] = oxiport_idna
for name in ("core", "cli", "codec", "idnadata", "intranges", "package_data"):
    sys.modules["idna." + name] = importlib.import_module("oxiport_idna." + name)
"""


@pytest.fixture(scope="session")
def _stand_in(tmp_path_factory):
    """A directory where the name `idna` stands for the port, for the programs that tests start."""
    directory = tmp_path_factory.mktemp("stand_in")
    directory.joinpath("idna").mkdir()
    directory.joinpath("idna", "__init__.py").write_text(_STAND_IN, encoding="utf-8")
    return str(directory)


@pytest.fixture(autouse=True)
def _programs_use_the_port(_stand_in, monkeypatch):
    """Also lets these programs write any domain, which the code pages of Windows can not."""
    run = subprocess.run

    def run_in_utf8(*arguments, **options):
        if options.get("text"):
            options.setdefault("encoding", "utf-8")
        return run(*arguments, **options)

    monkeypatch.setattr(subprocess, "run", run_in_utf8)
    monkeypatch.setenv("PYTHONUTF8", "1")
    others = os.environ.get("PYTHONPATH")
    monkeypatch.setenv("PYTHONPATH", _stand_in + (os.pathsep + others if others else ""))
