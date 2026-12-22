# Compatibility with dateparser 1.5.1

Everything in `dateparser` 1.5.1 is supported. Ordinary parsing runs in Rust; everything else uses the original Python
code. `tests/upstream/` holds the upstream test suite, and `tests/conftest.py` points `import dateparser` at
`oxiport_dateparser` while running those tests. One upstream test is skipped because it checks the maintainers' scripts
that build the language data and needs `ruamel.yaml`.

## Known differences

- **Module and class names.** The package lives under `oxiport_dateparser`, so class names and module paths start with
  `oxiport_dateparser`. `isinstance` checks against classes from the real `dateparser` package do not match.
- **Data packages.** `dateparser_data` and `dateparser_cli` are inside the package, as
  `oxiport_dateparser.dateparser_data` and `oxiport_dateparser.dateparser_cli`.
- **Version.** `__version__` is `"1.5.1"`, as in the original. `__oxiport_version__` is the version of the port.
- **Command line tool.** The installed script is `oxiport-dateparser-download`.
- **Loggers.** They keep the original's names, such as `dateparser`.

Windows cannot turn negative timestamps into local time, so the upstream tests for them fail there with both libraries.
`tests/conftest.py` marks them as expected failures on Windows and leaves out `test_date.py`, which needs
`time.tzset`. Two more groups are expected failures on one system each:

- Alpine Linux: one test of Python's own `strptime`, because musl has no translated month names.
- Intel Macs: the tests with a time limit, which the CI machines miss. The original Python code handles those very long
  texts, so they take as long with `dateparser`. The limits are enforced on every other system.

## Monkeypatching

The library notices when a program replaces its functions, methods or patterns, on a class or on a single object, or
changes public lists such as `languages.dictionary.ALWAYS_KEEP_TOKENS` and the order of the languages. It then uses the
original Python code, which is slower but gives the same result. Two kinds of change are not noticed:

- entries changed inside private tables, whose names start with `_`
- the data of a language changed after it was first used

`tests/test_programs.py` runs programs that change the library with the original and with the port, and compares what
they print.

## Slower paths

These give the same results using the original Python code:

- `date_formats`, `detect_languages_function` and `try_previous_locales`
- the settings `NORMALIZE=False`, `SKIP_TOKENS`, `DEFAULT_LANGUAGES`, `TIMEZONE_ABBREVIATIONS`, `STRICT_DATE_ORDER`, a
  `RELATIVE_BASE` with a time zone, and the `negative-timestamp` and `no-spaces-time` parsers
- text that is not a date as it stands, with `IGNORE_SURROUNDING_TEXT`
- fractional amounts such as "1.5 hours ago"
- text over 400 characters, text with line breaks, and text with `İ` or a few rare letters such as `ſ`, `ϵ` and `µ`
- values of an unusual type, such as subclasses of `str` or `Settings`
- `calendars`, and the searching part of `search_dates`
- replaced functions, methods or patterns (see Monkeypatching)
- everything in all interpreters but the first that uses the library, in programs with subinterpreters such as
  `mod_wsgi`, because they cannot share the compiled part
