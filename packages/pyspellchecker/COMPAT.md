# Compatibility with pyspellchecker 0.9.1

59 of 59 upstream tests pass. `tests/upstream/` is an unmodified copy of the `tests/` folder at tag
[v0.9.1](https://github.com/barrust/pyspellchecker/tree/v0.9.1/tests), plus a `conftest.py` that points
`import spellchecker` at the port.

## Known differences

- **Order.** When several candidates have the same frequency, the original returns whichever comes first in a set. That
  order changes between runs, and so does the port's. With a fixed `PYTHONHASHSEED` both have the same order.
- **Version.** `__version__` is `"0.9.1"`, as in the original. `__oxiport_version__` is the version of the port.
- **Memory.** Hard corrections use a search index, roughly 10 MB for English.

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print.

## Slower paths

These give the same results using the original Python algorithm, so they are not faster:

- subclasses that override `known`, `edit_distance_1` or `_check_if_should_check`
- everything while a program has `SpellChecker` methods or functions of `oxiport_pyspellchecker.spellchecker` replaced
- `edit_distance_1` and `edit_distance_2` with a fixed `PYTHONHASHSEED`, which most programs do not set. `correction`
  and `candidates` take somewhat longer than without it, to keep the original's order.
- words or dictionaries with lone surrogates
- case-insensitive dictionaries that contain uppercase letters, which only direct edits or escaped JSON can cause
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part

After a program reads `word_frequency.dictionary`, hard corrections first compare all words with the last known ones,
because the program could have changed them. With the English dictionary that takes about a millisecond.
