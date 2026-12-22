"""The Rust functions, or their stand-ins in interpreters that cannot use them."""

try:
    from . import _core

    if not _core.is_home():
        from . import _plain as _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from . import _plain as _core

Speller = _core.Speller
cardinal = _core.cardinal
