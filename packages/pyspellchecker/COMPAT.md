# Compatibility with pyspellchecker 0.9.1

59 of 59 upstream tests pass. `tests/upstream/` is an unmodified copy of the `tests/` folder at tag
[v0.9.1](https://github.com/barrust/pyspellchecker/tree/v0.9.1/tests), plus a `conftest.py` that points
`import spellchecker` at the port.

## Known differences

- **Ties in `correction`.** When several candidates have the same frequency, the original returns whichever comes first
  in a set. That order changes between runs unless `PYTHONHASHSEED` is fixed. The port may pick a different one of the
  tied words.
- **Order of `edit_distance_2`.** The list has the same strings the same number of times, in another order. The
  original's order also changes between runs.
- **Version and author.** `__version__`, `__author__`, `__maintainer__`, `__url__` and `__bugtrack_url__` describe the
  port. `__upstream_version__` is the version it matches. `__email__` does not exist.
- **Editing `word_frequency.dictionary` directly.** The port notices such edits by the dictionary's size and last key.
  It misses new words only if you replace words one for one and then delete and re-add the same last word, with no
  lookup in between. Methods such as `add` and `remove` are always noticed.
- **Memory.** Hard corrections use a search index, roughly 10 MB for English.

## Slower paths

These give the same results using the original Python algorithm, so they are not faster:

- subclasses that override `known`, `edit_distance_1` or `_check_if_should_check`
- words or dictionaries with lone surrogates
- case-insensitive dictionaries that contain uppercase letters, which only direct edits or escaped JSON can cause
