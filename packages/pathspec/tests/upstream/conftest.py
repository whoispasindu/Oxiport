"""Runs the original tests against oxiport_pathspec."""

import importlib
import pathlib
import pkgutil
import sys
import types

import oxiport_pathspec

for _module in pkgutil.walk_packages(oxiport_pathspec.__path__, "oxiport_pathspec."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_pathspec"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]

_tests = types.ModuleType("tests")
_tests.__path__ = [str(pathlib.Path(__file__).parent)]
sys.modules["tests"] = _tests
