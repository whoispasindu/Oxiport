# Compatibility with python-multipart 0.0.37

The tests in `tests/upstream` come from the python-multipart 0.0.37 release. The test fixture directs their imports to
the port. Differential tests compare the two libraries on the same inputs, including random splits and errors.

## Known differences

- The old top-level `multipart` alias package is not shipped. Import from `oxiport_python_multipart`.
- Python classes belong to `oxiport_python_multipart.multipart`, `oxiport_python_multipart.decoders`, and
  `oxiport_python_multipart.exceptions`. Pickles and tracebacks use those names.
- `__version__` reports `0.0.37`. `__oxiport_version__` reports `0.1.0`.
- Packages that import `python_multipart` directly, such as Starlette and FastAPI, keep using the original package
  unless their imports point to `oxiport_python_multipart`.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guard checks replaced module and class bindings. Editing a function's `__code__` in place keeps its binding.

## Python paths

- `DEFAULT_CONFIG`, `File`, `OctetStreamParser`, `Base64Decoder`, `QuotedPrintableDecoder`, `finalize`, `close`,
  `parse_form`, logging, and all error paths run in Python.
- `FormParser.write` uses the whole-body Rust path only when a fresh body arrives in one write, uses `7bit`, `8bit`,
  or `binary` transfer encoding, stays within size and field limits, and has unmodified callbacks. Multi-chunk writes
  still run the underlying `MultipartParser` and `QuerystringParser` hooks in Rust.
- `parse_options_header` runs in Python for `None`, strings with characters outside Latin-1, and subclasses of `str` or
  `bytes`.
- One write that would cause more than about a million callbacks runs in Python, so that Rust keeps no huge list.
- Subclasses, custom parser attributes, replaced watched functions or constants, invalid states, and parse errors run
  in the original Python code so messages and offsets stay identical.
- In programs with subinterpreters, the Rust extension runs in its home interpreter. Other interpreters use Python.

## Tests

On Windows, Python 3.15 cannot split file names that are not valid UTF-8. The original's `test_request_body_fuzz` makes
such names at random, so it can fail there for the original and for this package.
