from . import _fast
from . import main as _main
from .main import LinkifyIt  # noqa: F401p
from .main import SchemaError  # noqa: F401p

__version__ = "2.2.3"

_fast.start(_main)
__oxiport_version__ = _fast.__oxiport_version__
