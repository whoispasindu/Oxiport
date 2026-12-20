# Compatibility with inflect 7.6.0

All 273 upstream tests of `inflect` 7.6.0 pass unmodified, and the 16 marked as expected failures fail the same way.
`tests/upstream/` is an unmodified copy of the `tests/` folder at tag
[v7.6.0](https://github.com/jaraco/inflect/tree/v7.6.0/tests), plus an empty `__init__.py` and a `conftest.py` that
points `import inflect` at the port. Public methods, method signatures, exceptions, module-level word tables and outputs
match `inflect` 7.6.0.

## Known differences

- **Version.** `__version__` describes the port. `__upstream_version__` is `"7.6.0"`, the version it matches.
- **Python.** The port runs on Python 3.9 and newer. `inflect` 7.6.0 requires Python 3.10. On Python 3.9,
  `typing.get_type_hints` cannot read the methods' `X | Y` annotations, so the upstream test
  `test_word_annotation_keeps_runtime_validation` is skipped there.
- **Dependencies.** `more_itertools` and `jaraco.functools` are not needed and not imported.
- **Lazy `typeguard` import.** `import oxiport_inflect` and fast-path calls do not import `typeguard`. The first call
  that needs the original Python code loads `typeguard`, which takes about 0.3 s once (the original pays for this at
  import).
- **Monkeypatching `engine`.** Replacing a method on the `engine` class itself after import is not noticed by the other
  methods. Make a subclass of `engine` instead.
- **Private number attributes.** `number_to_words` does not update the private attributes `mill_count` and
  `_number_args`.

## Slower paths

These give the same results using the original Python code, so they run at the original's speed:

- text that is not printable ASCII, is longer than 200 characters, or contains `|`
- subclasses of `engine` and `engine` instances with extra attributes
- user rules (`defnoun`, `defverb`, `defadj`, `defa`, `defan`) that use regular expressions
- `number_to_currency` while a `decimal` context with a precision below 17 is active
- reading one of the module's word tables or assigning to a module name, which switches the whole process to the
  original code so changes to them work
