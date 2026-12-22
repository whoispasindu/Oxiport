"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-inflect")


def _leave_to_python(*args):
    return None


a = compare = compare_adjs = compare_nouns = compare_verbs = no = number_to_currency = number_to_words = ordinal = (
    _leave_to_python
)
plural = plural_adj = plural_noun = plural_verb = present_participle = singular_noun = _leave_to_python
register = use_original = _leave_to_python
