# oxiport-tomlkit

A drop-in replacement for [TOML Kit](https://github.com/python-poetry/tomlkit) with its parser and writer in Rust. It has
the same functions, classes and exceptions, and it keeps comments, white space and the order of a file in the same way.

The [website](https://oxiport.whoispasindu.workers.dev/tools/tomlkit/) shows every benchmark and the main differences.

```sh
pip install oxiport-tomlkit
```

```diff
-import tomlkit
+import oxiport_tomlkit as tomlkit
```

```python
document = tomlkit.parse('[project]\nname = "example"  # on PyPI\nversion = "1.0"\n')
document["project"]["version"] = "1.1"
tomlkit.dumps(document)
# '[project]\nname = "example"  # on PyPI\nversion = "1.1"\n'
```

## Speed

| Operation | tomlkit | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `dumps` a dictionary, 52 KB | 31.8 ms | 0.846 ms | 38x |
| `dumps` a dictionary, 0.9 KB | 0.709 ms | 0.0285 ms | 25x |
| Parse a `pyproject.toml`, 0.9 KB | 1.18 ms | 0.102 ms | 12x |
| Parse, change and write a `pyproject.toml` | 1.38 ms | 0.156 ms | 8.8x |
| Parse a lock file, 52 KB | 48 ms | 5.76 ms | 8.3x |
| Write the parsed lock file | 4.28 ms | 1.15 ms | 3.7x |
| Write the parsed `pyproject.toml` | 0.0875 ms | 0.026 ms | 3.4x |
| Parse three lines | 0.052 ms | 0.0172 ms | 3x |
| `unwrap()` of the lock file | 1.08 ms | 0.669 ms | 1.6x |
| Start Python, import and parse once | 222 ms | 282 ms | 0.79x |

## What runs in Rust

- `parse`, `loads` and `load`. The result is the same tree of `TOMLDocument`, `Table`, `Array` and other Python objects as
  in the original.
- `dumps` and `dump` for dictionaries, lists and values of Python, also with `sort_keys`.
- `as_string`, `dumps` and `unwrap` for documents and containers with about 24 items or more, also after changes.

Changes to a document, documents with errors and a few rare forms run in the original Python code, which is part of this
package.

Programs from other packages import `tomlkit`. To use them, let that name stand for the port before you import them:

```python
import importlib, pkgutil, sys
import oxiport_tomlkit

sys.modules["tomlkit"] = oxiport_tomlkit
for found in pkgutil.walk_packages(oxiport_tomlkit.__path__, "oxiport_tomlkit."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

All 1,482 upstream tests of tomlkit 0.15.3 also pass here, unmodified. Random documents and changes to them are also
compared with the original on every change, with every attribute of every object.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/tomlkit/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [TOML Kit](https://github.com/python-poetry/tomlkit) by Sébastien Eustace
and contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
