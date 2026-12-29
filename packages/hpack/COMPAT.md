# Compatibility with hpack 4.2.0

88 of 88 upstream tests pass. `tests/upstream` holds the tests of the hpack 4.2.0 release, and `tests/conftest.py`
points their imports at the port. The release leaves out the project's integration tests, which read 380 recorded header
files from its repository. We ran them by hand at tag `v4.2.0`: all 414 pass.

Differential tests compare the two libraries on the same inputs, including table state and error messages.

## Known differences

- Python classes belong to `oxiport_hpack.*`. Pickles and tracebacks use that name.
- `__version__` reports `4.2.0`. `__oxiport_version__` reports `0.1.0`.
- Other packages that import `hpack` by name still use the original package unless redirected.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guard checks replaced bindings and extra instance attributes. An in-place edit to a function's `__code__` keeps
  its original binding.

## Python paths

The port falls back to the original Python code in these cases:

- When DEBUG logging is enabled on the `hpack.hpack` or `hpack.table` logger.
- Subclasses of `Encoder`, `Decoder`, `HeaderTable`, `HuffmanEncoder`, `HeaderTuple`, `NeverIndexedHeaderTuple`,
  `bytes`, `str`, `int`, `list`, `tuple`, `dict`, or `collections.deque`.
- A `HuffmanEncoder` built with custom code tables instead of `REQUEST_CODES` and `REQUEST_CODES_LENGTH`.
- Headers whose name or value is not plain `bytes` or `str`, strings with lone surrogates, or unusual tuple shapes.
- Decoding errors (invalid Huffman data, bad table index, truncated input, oversized header list, invalid table size,
  or invalid UTF-8). Rust leaves the table unchanged and lets Python raise the exact error.
- Replaced module globals, class methods, constants, or instance attributes that shadow methods.
- Subinterpreters other than the interpreter that loaded the extension first.
