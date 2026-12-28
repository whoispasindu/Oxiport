# Compatibility with pypdf 7.4.2

Classes, functions, arguments, results, warnings and exceptions match `pypdf` 7.4.2.

## Known differences

- **Module name.** Classes belong to `oxiport_pypdf`, which tracebacks, logger names and pickles show.
- **Versions.** `__version__` is the version of the original, `7.4.2`. `__oxiport_version__` is the version of the port.
- **Other packages.** Code that imports `pypdf` gets the original, unless `sys.modules["pypdf"]` is the port.
- **Imports.** `import oxiport_pypdf` also loads `oxiport_pypdf.filters`, which the original loads when it first decodes a
  stream.
- **Changed definitions.** When a program replaces or adds a name in the modules or classes that Rust stands in for, the
  original Python code runs. A new `__code__` of a function, a changed entry inside a table such as `__ESCAPE_DICT__` and
  a function replaced in `builtins` are not noticed.
- **Tracing.** Debuggers and profilers do not see the steps that Rust does.

## When Python does the work

These give the same results with the original Python code, at the original speed or close to it:

- text in layout mode, and text with visitor functions
- pages with inline images, comments between commands, escaped names, or a content stream that a program has changed
- fonts with an encoding other than a table of single bytes or `utf-16-be`
- arrays and dictionaries with duplicate keys, comments, broken values, more than 16 levels, or a `forced_encoding` other
  than `"bytes"`
- objects of a PDF that `PdfReader` gets as an open file; a path or a `BytesIO` is faster, and text is fast in every case
- filter input that causes a warning or an error or goes over a limit, and PNG rows with less than one byte per pixel
- calls of `LzwCodec.decode` instead of `LZWDecode.decode`
- ToUnicode lines with lists, continued ranges or text of several characters
- every interpreter but the first that uses the library, in programs with subinterpreters

If a page needs Python after Rust has started it, the original code starts again from the top. It uses the text of the
forms that were read already, so no form is read twice.

## Tests

`tests/upstream/` is an unmodified copy of the original tests, and `tests/conftest.py` points `import pypdf` at the port.
2,655 of them pass. 431 tests download files and are left out, as they are in the original without a network. 59 need
the separate `py-pdf/sample-files` collection or an optional program and are skipped. 4 are expected to fail in the
original too.

On macOS the time limits of the original tests are six times as long, because GitHub's machines can stop for seconds.
Linux and Windows keep the original limits.

The PDF files that the tests read are not in this repository. `python scripts/samples.py pypdf` downloads them, and CI
does the same. Without them, the tests that need them are skipped.

Our own tests compare the port with the original on random pages, objects, character maps and streams. Before the
release, both libraries also read the text, every object and a copy of 128 real PDFs, and gave the same results, errors
and warnings.
