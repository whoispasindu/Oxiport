"""Runs the original tests against oxiport_tinycss2."""

import importlib
import pkgutil
import sys

import oxiport_tinycss2

for _module in pkgutil.walk_packages(oxiport_tinycss2.__path__, "oxiport_tinycss2."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_tinycss2"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]
