# Compatibility with xlrd 2.0.2

84 of 84 upstream tests pass. `tests/upstream/` is an unmodified copy of the tests at tag
[2.0.2](https://github.com/python-excel/xlrd/tree/2.0.2/tests), plus a `conftest.py` that points `import xlrd` at the
port. Their sample workbooks are not in this repository. `python scripts/samples.py xlrd` downloads them, and CI does
the same.

Our own tests use xlwt, hand-built BIFF 2 through 8 records and small OLE2 files. They compare the port with the original on workbook contents,
sheet attributes, shared objects, row access, formatting, exceptions and diagnostic output.

Three cases of `test_early` are expected failures in both libraries. For BIFF 2, 3 and 4 in a
contiguous OLE2 stream, `fake_globals_get_sheet` seeks to byte zero. It reads the OLE2 header
as a worksheet header and raises `XLRDError`. The same records work as bare streams and in
fragmented containers. A separate comparison checks the errors.

The original command reads a missing attribute, `xlrd.USE_MMAP`, for commands such as
`hdr` and `show`. Both commands raise `AttributeError` in both installations. The `version`,
`biff_count` and `biff_dump` commands run before this check.

## Known differences

- Python shows `oxiport_xlrd` in module names, tracebacks and pickles.
- `__version__` is `2.0.2`. `__oxiport_version__` is the port version.
- The command is `oxiport-runxlrd`. The wheels require CPython 3.9 or newer.
- A cyclic short-sector chain raises `CompDocError`. The original can loop indefinitely.
- Profilers and debuggers do not see the Python calls that Rust replaces.
- The checks cover replaced definitions used by the reader. They cannot detect edits to a
  function's `__code__`, changes to Python builtins or all changes made during a read.
- For mapped files, Rust copies the bytes for a sheet on first use. Changes to that region
  during a read may be invisible.

## When Python reads the data

The Python reader handles BIFF 2 cell attributes, text results of formulas that continue in another
record or come from Excel 95 and older, RSTRING, merged cells and updates to rows already in the sheet. It also handles bare byte strings under 128 bytes,
nonzero verbosity, unusual objects, changed methods and malformed records. Repeated short runs
make the reader wait longer before trying Rust again. Programs with multiple interpreters
use the Python reader outside the first interpreter that loads the extension.

The built-in limits and memory costs of xlrd still apply. A sparse sheet can allocate many
empty cells. Use `ragged_rows=True` to leave out trailing empty cells.

The original Python code comes from Stephen John Machin, Lingfo Pty Ltd, Chris Withers and
contributors. Both BSD notices are in `LICENSE`. This product includes software developed by
David Giffin <david@giffin.org>.
