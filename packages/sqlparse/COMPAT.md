# Compatibility with sqlparse 0.6.1

All 538 passing upstream tests of `sqlparse` 0.6.1 also pass here, unmodified. The 2 tests that its authors mark as
known failures fail here too. `tests/upstream/` is an unmodified copy of the `tests/` folder of the 0.6.1 release.
`tests/conftest.py` points `import sqlparse` at the port. Public functions, classes, signatures, exceptions, error
messages, token trees and outputs match `sqlparse` 0.6.1.

## Known differences

- **Version.** `__version__` is `"0.6.1"`, as in the original. `__oxiport_version__` is the version of the port.
- **Monkeypatching.** The library notices when a program replaces its functions, classes, methods or settings, and then
  does what the original does. It does not notice changes that go around normal assignment, such as
  `vars(module)["name"] = value`, or that are made while you loop over the results of `parsestream`.
- **Keyword dictionaries.** The dictionaries in `keywords` are of a subclass of `dict` that notices changes. A change
  made with `dict.__setitem__(keywords.KEYWORDS, ...)` is not noticed.
- **Recursion.** A call from code that is already close to Python's recursion limit works here, where the original
  raises `SQLParseError`.
- **Reading order.** `parsestream` and `lexer.tokenize` find all tokens of the text before they give the first result.
  Keywords added while you loop over the results count from the next call on. The original notices them in the same
  loop.
- **Command.** The command-line tool is `oxiport-sqlformat` or `python -m oxiport_sqlparse`.

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- a `Lexer` with its own rules, a subclass of `Lexer` or one with replaced methods, and keyword types that sqlparse does
  not define
- `identifier_case` when a name has letters outside ASCII
- keywords written with the look-alike letters `ſ`, `K` (Kelvin sign), `İ` or `ı`, such as `joın`, keywords that you
  added with letters outside ASCII, and text with lone surrogates
- `right_margin`, and unusual values for other options
- formatting statements nested more than 60 deep, or with more than about 50 `BETWEEN` in a row
- a `FilterStack` with its own `preprocess` filters. Filters in `stmtprocess` and `postprocess` get their statements
  from Rust.
- `parse` with `MAX_GROUPING_DEPTH` above 100 or `None`, for statements nested more than 100 deep
- Python with a recursion limit below 1000
- everything while a program has a function, class or method of the library replaced
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part
