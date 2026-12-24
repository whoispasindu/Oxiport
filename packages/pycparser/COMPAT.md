# Compatibility with pycparser 3.12

All 451 upstream tests of `pycparser` 3.12 also pass here, unmodified. `tests/upstream/` is a copy of the tests, the
examples and the headers in the 3.12 release, and `tests/upstream/conftest.py` points `import pycparser` at the port.
Seven of the tests need a C preprocessor. Like the original, they run on Linux only, where there is one.

Classes, arguments, trees, places in files, written code and errors match `pycparser` 3.12. Objects that are in more
than one place of a tree of the original, such as the list of words before several names, are in the same places here.

## Known differences

- **Version.** `__version__` is the version of the original, `3.12`, because programs ask for it. `__oxiport_version__`
  is the version of the port.
- **Programs from other packages.** They import `pycparser`, which is the original. The README shows how to let that
  name stand for the port.
- **Monkeypatching.** The library notices when a program changes a name in its modules and classes, or an entry of their
  sets and dictionaries. It then does what the original does. It does not notice changes to other modules, such as
  another `copy.deepcopy`.
- **Private attributes.** After `parse`, the private `_tokens` of a parser does not keep the tokens that were read
  already.
- **Python's stack.** With almost no room left on the stack, the original raises `RecursionError` where the port can
  still give a result.
- **Equal strings.** Two equal strings inside the nodes can be one Python object in the original and two here, or the
  other way round. Only `is` and `id()` show it.

`tests/test_differential.py` compares random programs, damaged programs and changed trees with the original.

## Slower paths

These give the same results using the original Python code:

- code with an error, after Rust has found that there is one
- `[[attributes]]` of C23
- `CLexer` for itself, and subclasses of `CParser`, `CLexer` and `CGenerator`
- parsers and generators with more attributes of their own than usual, or another `_keyword_map`
- text that is a subclass of `str` or has half of a surrogate pair
- code that is nested very deeply, such as 150 parentheses inside each other, and types that have to be read again and
  again, such as many `(int[sizeof(...)]){0}` inside each other
- functions inside other nodes than a file, and generators that start with an `indent_level` over 1,000
- nodes of your own classes, nodes whose attributes have another type than usual, and nodes more than 100 levels inside
  each other when they are written

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
