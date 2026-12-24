"""A Python port of Markdown-It"""

__all__ = ("MarkdownIt",)
__version__ = "4.4.0"

from . import _fast
from .main import MarkdownIt

__oxiport_version__ = _fast.setup()
