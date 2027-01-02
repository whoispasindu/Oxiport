"""Connects the Python classes to the compiled library."""

from ._guard import is_same


class _Nothing:
    """Uses the original methods when the extension belongs to another interpreter."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"


def start():
    """Save the original classes and modules after the package has finished loading."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return
    __oxiport_version__ = _core.__version__
    if _core.is_home():
        from .metrics import _references, base, bleu, chrf, helpers, lib_ter, ter
        from .tokenizers import tokenizer_13a, tokenizer_char, tokenizer_none, tokenizer_re, tokenizer_ter

        parts = {
            "Metric": base.Metric,
            "BLEU": bleu.BLEU,
            "CHRF": chrf.CHRF,
            "TER": ter.TER,
            "References": _references.References,
            "Tokenizer13a": tokenizer_13a.Tokenizer13a,
            "TokenizerRegexp": tokenizer_re.TokenizerRegexp,
            "NoneTokenizer": tokenizer_none.NoneTokenizer,
            "TokenizerChar": tokenizer_char.TokenizerChar,
            "TercomTokenizer": tokenizer_ter.TercomTokenizer,
            "mod_bleu": bleu,
            "mod_chrf": chrf,
            "mod_ter": ter,
            "mod_helpers": helpers,
            "mod_lib_ter": lib_ter,
            "mod_13a": tokenizer_13a,
            "mod_re": tokenizer_re,
            "mod_none": tokenizer_none,
            "mod_char": tokenizer_char,
            "mod_tercom": tokenizer_ter,
        }
        library = _core.Library(is_same, parts)
