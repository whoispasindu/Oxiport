"""Putting the functions of the Rust core in place of the original Python code."""

from . import _core


def accelerate(module, *names):
    """Replace functions of a module, and keep the original ones for the input that the Rust core declines."""
    for name in names:
        _core.set_fallback(name, module[name])
        module[name] = getattr(_core, name)
