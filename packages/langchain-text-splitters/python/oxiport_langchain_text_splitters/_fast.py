"""Connects the Python code to the Rust code.

Everything that `library` has gives nothing when the original code has to do the work.
"""

from types import CodeType

from oxiport_langchain_text_splitters._guard import is_same


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name):
        return lambda *arguments: None


library = _Nothing()
version = None


def _inner(function):
    """The code of the function that `function` makes. Python 3.14 keeps that of its annotations too."""
    codes = (value for value in function.__code__.co_consts if isinstance(value, CodeType))
    return next(code for code in codes if code.co_name != "__annotate__")


def start():
    """Get ready, when the library is loaded completely."""
    global library, version
    try:
        from oxiport_langchain_text_splitters import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    version = _core.__version__
    if not _core.is_home():
        return
    from oxiport_langchain_text_splitters import base, character, json, markdown

    tokenizers = (
        _inner(base.TextSplitter._tiktoken_length_function),
        _inner(base.TextSplitter.from_huggingface_tokenizer.__func__),
    )
    library = _core.Library(vars(base), vars(character), vars(markdown), vars(json), tokenizers, is_same)
