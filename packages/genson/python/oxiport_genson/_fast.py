"""Connect the original Python classes to the Rust library."""

from ._guard import is_same


class _Nothing:
    """Use Python until the library is ready."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"


def start():
    """Save the original classes once the package has loaded."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return

    from .schema import builder, node, strategies
    from .schema.strategies import array, base
    from .schema.strategies import object as objects

    __oxiport_version__ = _core.__version__
    if _core.is_home():
        library = _core.Library(is_same, node, builder.SchemaBuilder.NODE_CLASS, strategies, array, base, objects)
