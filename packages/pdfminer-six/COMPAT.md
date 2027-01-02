# Compatibility with pdfminer.six 20260107

The wheel contains the Python library, its CMap files and its two command line tools.
It does not need pdfminer.six installed. The original is used only for comparison tests and benchmarks.

## What changes

- The import name is `oxiport_pdfminer`. Class names in pickles, logger names and tracebacks use this prefix.
  Third-party code that imports `pdfminer` still uses that name.
- `__version__` reports the source release, `20260107`. `__oxiport_version__` reports `0.1.0`.
- The commands are `oxiport-pdf2txt` and `oxiport-dumppdf`.
- With equal distances between text boxes, the original uses Python object addresses to break ties.
  These can change between runs. Rust uses creation order. This can change the group tree or reading order.
- An unobserved text page can hold runs until someone reads the converter's current page.
  Reading it builds the Python objects. Low-level inspection that bypasses attribute access can expose the runs.
  Plain in-memory streams can receive a whole block of text in one write.
- Profilers and debuggers see fewer Python calls. Replacing a watched method or module name switches to Python.
  Changing a function's code in place, changing builtins or changing definitions during a call can escape these checks.

## Parsing and execution

Rust reads complete tokens within the parser's current buffer. The public stacks, symbol tables and positions
stay on the Python objects. Python reads across buffer boundaries, handles syntax errors and calls keyword
handlers. Strict mode, debug logging and changes to parser methods can switch parsing back to Python.

The page interpreter batches complete operations from its private buffer. Python pushes the operands in order
and calls the current methods. The device and interpreter can inspect the argument stack at each callback.
Inline images, unknown commands and operators with a variable number of operands use the original loop.

Rust expands common ToUnicode blocks and decodes CID bytes during rendering. Direct calls to the public
CMap generator stay lazy. Python handles single map edits, unusual ranges, font widths and compressed
cross-reference streams. Rust reads ordinary cross-reference rows and speeds up Arcfour with byte keys.
Python runs the remaining filters and the document, page and font code.

## When Python does the work

Python handles custom fonts, overridden rendering methods, unsupported values, missing characters and unusual numeric
types. It handles layout for changed classes, nonfinite coordinates, very large coordinates and deep group trees.
The original recursive analysis can still raise `RecursionError`. Grouping many boxes can still take quadratic space.
Standalone parsers that read just one token and reach EOF can be slower because of the guard checks.
Subinterpreters other than the one that first loaded the extension use the Python implementation.

## Tests

On Windows, 240 of the 242 upstream tests passed with the local sample collection.
The other two failed on both libraries on Python 3.10, 3.12 and 3.15.
`TestDumpPDF.test_encryption_aes128` and `TestDumpPDF.test_encryption_aes256` in `test_tools_dumppdf.py`
ask the command to reopen a still-open `NamedTemporaryFile`. Windows denies that write.
The test configuration expects only `PermissionError` for those cases on Windows.

The original tests are unchanged in `tests/upstream`. Their sample PDFs are not in this repository.
`python scripts/samples.py pdfminer-six` downloads them at the commit tagged `20260107`, and CI does the same.
Without them, the tests that need them are skipped. The port's own tests build small PDFs in memory.

The local comparison checked ten outputs for each of 55 PDFs. All 550 matched with creation order used to
break distance ties in both implementations. The comparison covers up to four pages per file for text and
two for page objects and markup. The random tests also compare parser attributes after mixed reads and seeks.

## Credits

The Python API, source, tests and CMap data come from pdfminer.six by Yusuke Shinyama,
Philippe Guglielmetti, Pieter Marsman and their contributors. The license is MIT.
