# Compatibility with trafilatura 2.4.0

All 5,255 upstream tests of `trafilatura` 2.4.0 that test the library and need no other optional packages also pass here,
unmodified. `tests/upstream/` is an unmodified copy of the tests in the 2.4.0 release. `tests/conftest.py` points
`import trafilatura` at the port. It leaves out `eval_common_tests.py` and `eval_gate_tests.py`, which test scripts that only
trafilatura's own repository has, and `spider_tests.py` and `test_input_type`, which need files that are not in the release.

Functions, arguments, results, exceptions, log messages and settings match `trafilatura` 2.4.0.

## Known differences

- **Version.** `__version__` is the original's version, `2.4.0`. `__oxiport_version__` is the version of the port.
- **Command.** The command is `oxiport-trafilatura`, so that both libraries can be installed together.
- **Trees.** `bare_extraction` returns the same `lxml` elements, but their `sourceline` is that of the result, and the body is
  always the root of its own tree. The original sometimes returns a body that is still part of a larger page.
- **Monkeypatching.** The library notices when a program replaces a function, method or setting in its modules, or changes a list
  such as `settings.MANUALLY_CLEANED`, and then does what the original does.

`tests/test_differential.py` compares random pages with random options with the original.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- metadata (`with_metadata`, `extract_metadata` and the TEI format), which is mostly the search for dates in `htmldate`
- the step that writes XML, HTML and TEI, `html2txt`, `baseline`, language detection, feeds, sitemaps and downloads
- extraction while the `trafilatura` loggers show `DEBUG` messages, or with changed functions or tag lists
- pages with elements nested more than 200 levels deep, and `lxml` trees with XML namespaces, control characters or empty texts
