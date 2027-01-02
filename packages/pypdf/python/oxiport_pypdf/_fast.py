"""Connects the Python code to the Rust code.

Everything that `library` has gives nothing when the original code has to do the work.
"""

from oxiport_pypdf._guard import is_same


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name):
        return lambda *arguments: None


library = _Nothing()


def start(module):
    """Get ready, when the library is loaded completely. `module` has its names."""
    global library
    module["__oxiport_version__"] = None
    try:
        from oxiport_pypdf import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    module["__oxiport_version__"] = _core.__version__
    if not _core.is_home():
        return
    from oxiport_pypdf import _cmap, _page, _reader, _text_extraction, _utils, filters
    from oxiport_pypdf._codecs import _codecs, _predictors
    from oxiport_pypdf._text_extraction import _text_extractor
    from oxiport_pypdf.generic import _base, _data_structures
    from oxiport_pypdf.generic import _utils as generic_utils

    library = _core.Library(
        {
            "reader": _reader.__dict__,
            "cmap": _cmap.__dict__,
            "page": _page.__dict__,
            "extractor": _text_extractor.__dict__,
            "filters": filters.__dict__,
            "codecs": _codecs.__dict__,
            "predictors": _predictors.__dict__,
            "utils": _utils.__dict__,
            "generic_utils": generic_utils.__dict__,
            "generic_base": _base.__dict__,
            "generic_data_structures": _data_structures.__dict__,
            "text_extraction": _text_extraction.__dict__,
        },
        is_same,
    )
