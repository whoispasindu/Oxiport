# Compatibility with striprtf 0.0.35

The tests in `tests/upstream` come from the striprtf 0.0.35 repository. The test fixture directs their imports to the
port. Differential tests compare the two libraries on random documents and edge cases.

Two of them, in `test_issue_46.py`, expect that the codec `cp0` does not exist. Newer Python versions on Windows know it,
so these tests fail there with the original too.

## Known differences

- `__version__` reports 0.0.35. `__oxiport_version__` reports 0.1.0.
- The original `pyproject.toml` lists a console script `striprtf = "striprtf.striprtf:main"`, but `main` does not exist
  in striprtf 0.0.35. This package leaves the script out.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guard checks replaced bindings and in-place changes to `specialchars`, `sectionchars` and `charset_map`. An
  in-place edit to a function's `__code__` keeps its original binding.

## Python paths

Documents with hyperlinks (`{\field{...`) run Python's `HYPERLINKS` regular expression before Rust converts the text.
Hex escapes (`\'xx`) decode through Python's `bytes.decode`, with a small cache for single-byte runs.

`str` subclasses, texts or encodings with lone surrogates, `errors` values other than `"strict"`, `"ignore"` or
`"replace"`, non-ASCII case-folded letters or digits inside control sequences, digit sequences longer than 18 digits in
`\bin` or `\fcharset`, a `;` right after `\fcharset` digits, and changes to watched module names or lookup dictionaries
use the original Python code. Conversion and decoding errors come from that code.

In programs with subinterpreters, the Rust extension runs in its home interpreter. The other interpreters use Python.
