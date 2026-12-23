# Compatibility with Faker 40.83.0

All 2,685 upstream tests of Faker 40.83.0 that can run on Windows pass here, unmodified. `tests/upstream/` is an
unmodified copy of the tests in the 40.83.0 release, and `tests/conftest.py` points `import faker` at the port for those
tests. Providers, methods, arguments, results, exceptions, error messages, pickling and the data a seed gives match Faker
40.83.0. `tests/test_differential.py` compares every provider method in every locale with the original, including the
state of the random number generator afterwards.

## Known differences

- **Module names.** Classes live in `oxiport_faker`, not `faker`. A pickle made with one library needs that library to
  load, `except faker.exceptions.UniquenessException` does not catch the port's exception, and loggers are named
  `oxiport_faker.*`. Provider names such as `"faker.providers.address"` work as they are.
- **Version.** `VERSION` is the original's version, `40.83.0`. `__oxiport_version__` is the version of the port.
- **Both installed.** Each library brings a pytest plugin with a `faker` fixture. With both installed, turn one off with
  `-p no:faker` or `-p no:oxiport_faker`.
- **Other packages.** A package of providers that imports `faker` still needs Faker installed. Its providers work when
  added with `add_provider`.
- **Command.** The command is `oxiport-faker` or `python -m oxiport_faker`, and calls itself by that name.
- **Frozen programs.** PyInstaller has a hook for `faker` and none for `oxiport_faker`, so a frozen program needs
  `--collect-all oxiport_faker`. This has not been tested.
- **Tracers.** Debuggers, profilers and coverage tools do not see the Python calls that Rust replaces, and tracebacks
  through them are shorter.
- **Monkeypatching.** The port notices replaced methods of providers, of `Generator.random` and of `random.Random`, and a
  replaced `choices_distribution`, and then does what the original does. It does not notice replaced private regular
  expressions such as `providers._re_hash`, changes to `decode.codes`, changes to built-in functions and types, or a function
  that is changed in place by assigning its `__code__` or `__defaults__`.

## What runs in Rust

Rust fills in the `{{tokens}}` of patterns such as `{{street_name}} {{building_number}}`, which names, addresses, companies,
user names and many more are made of. It draws from the lists of the ordinary provider methods itself, in every locale, and
calls the other methods as the original does. Also in Rust are the lorem methods (`word`, `words`, `sentence`, `sentences`,
`paragraph`, `text` and everything built on them), `numerify`, `lexify`, `bothify`, `hexify`, `slugify` for ASCII text, the
Luhn and Verhoeff check digits, and finding the providers at start-up. Everything else is the original Python code and runs at
the original's speed. So do calls that give Rust anything it does not expect: a subclass that overrides a method on the
way, a replaced `random` object, arguments of unusual types or ones that raise, and more than a million items in one call.

In programs with several interpreters, such as under `mod_wsgi`, only the first one that uses the library runs Rust.
