"""Export tldextract's public interface."""

from . import _version
from ._live import __version__ as __oxiport_version__
from .tldextract import ExtractResult, TLDExtract, extract, update

__version__: str = _version.version

__all__ = [
    "__version__",
    "extract",
    "ExtractResult",
    "TLDExtract",
    "update",
]
