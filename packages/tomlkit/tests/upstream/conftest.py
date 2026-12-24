"""Runs the original tests against oxiport_tomlkit."""

import importlib
import pathlib
import pkgutil
import sys

import oxiport_tomlkit

for _module in pkgutil.walk_packages(oxiport_tomlkit.__path__, "oxiport_tomlkit."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_tomlkit"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]
sys.path.insert(0, str(pathlib.Path(__file__).parent))
