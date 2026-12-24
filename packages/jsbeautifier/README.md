# oxiport-jsbeautifier

A drop-in replacement for [jsbeautifier](https://github.com/beautifier/js-beautify), the Python version of js-beautify,
that formats JavaScript in Rust. It has the same functions, classes, options and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/jsbeautifier/) shows every benchmark and the main
differences.

```sh
pip install oxiport-jsbeautifier
```

```diff
-import jsbeautifier
+import oxiport_jsbeautifier as jsbeautifier
```

```python
jsbeautifier.beautify("if(a){b()}")
# 'if (a) {\n    b()\n}'

options = jsbeautifier.default_options()
options.indent_size = 2
jsbeautifier.beautify_file("script.js", options)
```

The command is `oxiport-js-beautify`, with the options of `js-beautify`.

## Speed

| Operation | jsbeautifier | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| A minified script, 6 KB | 13 ms | 0.7 ms | 19x |
| A minified script with `wrap_line_length` | 13.4 ms | 0.702 ms | 19x |
| A script, 8 KB | 13.8 ms | 0.836 ms | 17x |
| Django templates in the script, 3 KB | 4.5 ms | 0.259 ms | 17x |
| A script, 82 KB | 134 ms | 8.49 ms | 16x |
| Comments, 6 KB | 2.69 ms | 0.184 ms | 15x |
| XML in the script (`e4x`), 5 KB | 3.77 ms | 0.266 ms | 14x |
| A function, 409 characters | 0.999 ms | 0.078 ms | 13x |
| One line, 46 characters | 0.455 ms | 0.0508 ms | 9x |
| Your own `Beautifier` object, 8 KB | 13.7 ms | 13.8 ms | 1x |
| Start Python and import the library | 99.3 ms | 113 ms | 0.88x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, jsbeautifier 2.0.3, on Dec 24, 2026. Run `pytest
bench` to measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs.

`beautify`, `beautify_file` and the command run in Rust. A `Beautifier` object that you make yourself runs the original
Python code, so that all its attributes are the same. Starting takes a little longer, because this package loads at the
start what the original loads at the first call.

## Use with cssbeautifier

[cssbeautifier](https://pypi.org/project/cssbeautifier/) imports `jsbeautifier`. To run it on top of this package, let
that name stand for the port before you import it. It works, but it does not get faster.

```python
import importlib, pkgutil, sys
import oxiport_jsbeautifier

sys.modules["jsbeautifier"] = oxiport_jsbeautifier
for found in pkgutil.walk_packages(oxiport_jsbeautifier.__path__, "oxiport_jsbeautifier."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

The original's own tests also pass here, unmodified, and random scripts with random options are compared with the
original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/jsbeautifier/COMPAT.md) lists the known
differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API and the Python code come from [jsbeautifier](https://github.com/beautifier/js-beautify) by Einar Lielmanis, Liam
Newman and contributors. MIT license, see [LICENSE](LICENSE).
