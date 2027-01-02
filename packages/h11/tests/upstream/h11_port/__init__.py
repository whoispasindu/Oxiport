"""Resolve the relative imports of h11's tests to the installed port."""

import sys

import oxiport_h11 as _port

for _name in _port.__all__:
    globals()[_name] = getattr(_port, _name)

__version__ = _port.__version__
__all__ = _port.__all__

for _name, _module in tuple(sys.modules.items()):
    if _name.startswith("oxiport_h11."):
        _suffix = _name[len("oxiport_h11.") :]
        sys.modules[f"{__name__}.{_suffix}"] = _module
        if "." not in _suffix:
            globals()[_suffix] = _module
