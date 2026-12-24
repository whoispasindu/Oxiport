"""Runs the original tests against oxiport_jmespath."""

import importlib
import pathlib
import pkgutil
import sys

import oxiport_jmespath

_HERE = pathlib.Path(__file__).parent

for _module in pkgutil.walk_packages(oxiport_jmespath.__path__, "oxiport_jmespath."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_jmespath"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]
sys.path.insert(0, str(_HERE))
