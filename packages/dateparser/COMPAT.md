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
- **Version.** `__version__` stays `"1.5.1"`, the version of `dateparser` that this package matches. The
  `oxiport-dateparser` package version from `importlib.metadata` is `"0.1.0"`.
- **Command line tool.** The installed script is `oxiport-dateparser-download`.
- **Loggers.** They keep the original's names, such as `dateparser`.

Windows cannot turn negative timestamps into local time, so the upstream tests for them fail there with both libraries.
`tests/conftest.py` marks them as expected failures on Windows and leaves out `test_date.py`, which needs
`time.tzset`. Two more groups are expected failures on one system each:

- Alpine Linux: one test of Python's own `strptime`, because musl has no translated month names.
- Intel Macs: the tests with a time limit, which the CI machines miss. The original Python code handles those very long
  texts, so they take as long with `dateparser`. The limits are enforced on every other system.

## Monkeypatching

Before using the Rust core, the port checks that the functions, methods and patterns it stands in for are unchanged. If
you replace one, or override one in a subclass of `DateDataParser`, the port uses the original Python code, which is
slower but gives the same result. Three kinds of change are not noticed:

- a method replaced on a single object instead of on its class
- entries changed inside a list or dictionary of the library, such as `languages.dictionary.ALWAYS_KEEP_TOKENS`
- the data of a language, or the order of the languages, changed after it was first used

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
