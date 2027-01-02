# Compatibility with parso 0.8.8

1,986 of 1,986 upstream tests pass on CPython 3.10, 3.12 and 3.15. `tests/upstream/` is an unmodified copy, and
`tests/conftest.py` points `import parso` at the port.

Our own tests and random comparisons also check trees, prefixes, positions, tokens, exceptions, syntax errors, PEP 8
issues and incremental parsing against the original. They use the standard library, damaged copies of it and random
code for every grammar version.

## Known differences

- Python shows `oxiport_parso` in module names, tracebacks and pickles.
- `__version__` is `0.8.8`. `__oxiport_version__` is the version of the port.
- Parsed files on disk are cached in a folder called `oxiport-…` next to the folder of the original, so the two never
  load each other's pickles.
- Profilers and debuggers do not see the Python calls that Rust replaces.
- The port notices replaced functions, classes and grammar tables. It cannot notice edits to a function's `__code__`
  or changed Python built-ins.

## When Python does the work

- Grammars for Python 3.6 and 3.7, start symbols other than `file_input` and subclasses of the grammar or parser.
- A strict parse (`error_recovery=False`) that fails. The original code then raises the exception.
- Text with lone surrogates and other rare tokens, one line or one token at a time.
- Syntax checks, PEP 8 checks, tree navigation, `get_code()` and the caches.
- Interpreters other than the one that loaded the extension first.
