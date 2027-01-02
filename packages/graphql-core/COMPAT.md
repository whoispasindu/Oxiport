# Compatibility with graphql-core 3.3.3

Import `oxiport_graphql` wherever you would import `graphql`.
Classes, pickles and tracebacks use the new module name.
The original version remains available as `__version__`.
The port reports its own version in `__oxiport_version__`.

## Language functions

Rust handles `parse`, `parse_value`, `parse_const_value`, `parse_type`, `print_ast` and `strip_ignored_characters`.
Parsed nodes keep their original Python fields. Locations refer to the same source and linked tokens.
The document token count includes comments. With `no_location=True`, the nodes have no locations.

Python handles syntax errors, crossed limits, unusual types, lone surrogates and integers outside the native range.
The Rust parser and printer hand nesting beyond 100 levels to Python.
The original parser then applies its own nesting limit.
An invalid document can take longer because Python parses it again to report the error.

## Other Python paths

Schema coordinates are parsed in Python. Error previews, validation, schema building and execution use the original code.
The extension runs in its home interpreter. Other interpreters use Python.

The port checks class and function bindings and the contents of the dispatch tables it uses.
Editing a function's `__code__` in place keeps its original binding.
Profilers show fewer Python calls for work done in Rust.

## Tests

The tests in `tests/upstream` come from graphql-core 3.3.3.
The test configuration directs their imports to the port.
The documentation examples they read are in `tests/docs`.
The comparison tests use the separately installed original and skip when it is absent.
