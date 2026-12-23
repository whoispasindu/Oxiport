"""Points the original tests, which import `src.json_repair` and `tests`, at the port."""

import importlib
import pkgutil
import sys
from pathlib import Path
from types import ModuleType

import oxiport_json_repair


def _package(name, *paths):
    module = ModuleType(name)
    module.__path__ = [str(path) for path in paths]
    sys.modules[name] = module
    return module


_package("src").json_repair = oxiport_json_repair
sys.modules["src.json_repair"] = oxiport_json_repair
for _found in pkgutil.walk_packages(oxiport_json_repair.__path__, "oxiport_json_repair."):
    if not _found.name.endswith("__main__"):
        _name = _found.name.replace("oxiport_json_repair", "src.json_repair", 1)
        sys.modules[_name] = importlib.import_module(_found.name)
_package("tests", Path(__file__).parent / "upstream")

collect_ignore = [f"upstream/{name}.py" for name in ("test_docs_app_schema", "test_performance", "test_type_inference")]
