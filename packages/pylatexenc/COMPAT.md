# Compatibility with pylatexenc 2.12

The tests in `tests/upstream` come from the pylatexenc 2.12 release. The test fixture directs their imports to the port.
Differential tests compare the original library and the port on the same inputs.
On Windows, `test_input_strict_sibling_directory` fails for the original too, because it puts a path with backslashes
into LaTeX.

## Known differences

- Classes belong to `oxiport_pylatexenc`. Pickles, tracebacks and logger names use that package name.
- `__version__` reports 2.12. `__oxiport_version__` reports 0.1.0.
- The commands are `oxiport-latexwalker`, `oxiport-latex2text`, and `oxiport-latexencode`.
- The Rust parser shares node field tuples. The original constructs new tuples for each node.
- The guard checks replaced bindings. An in-place change to a function's `__code__` keeps its original binding.

## Python paths

The Rust walker handles full node lists with standard argument parsers and stock verbatim parsers.
Calls with explicit stopping conditions or a node limit run in Python. Parse errors, custom parser callbacks,
subclasses, lone surrogates, and nesting past the Rust depth limit also run in Python.

The Rust encoder handles dictionary rules and the five named protection schemes. Custom callbacks, regular
expression rules, changes to watched bindings, and unknown characters use the Python encoder. Text conversion
uses Python to handle the parsed nodes.

The compiled extension works in its home interpreter. Other interpreters use Python.

The API, Python code and tests are from pylatexenc by Philippe Faist and its contributors.
