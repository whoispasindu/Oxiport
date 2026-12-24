# oxiport-jsbeautifier

A drop-in replacement for [jsbeautifier](https://github.com/beautifier/js-beautify) (js-beautify for Python) with its
tokenizer and beautifier written in Rust. It has the same functions, classes, options, command line and output.

The original is by Einar Lielmanis, Liam Newman and contributors, under the MIT License, which this package keeps.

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
```

The command is `oxiport-js-beautify`, with the options of `js-beautify`.

## What runs in Rust

`beautify`, `beautify_file` and the command. Options, unpackers, files and EditorConfig stay in the original Python code.
A `Beautifier` object that you make yourself also runs the original Python code, so that its attributes are the same.

`cssbeautifier` imports `jsbeautifier`. To run it on top of this package, let that name stand for the port before you
import it:

```python
import importlib, pkgutil, sys
import oxiport_jsbeautifier

sys.modules["jsbeautifier"] = oxiport_jsbeautifier
for found in pkgutil.walk_packages(oxiport_jsbeautifier.__path__, "oxiport_jsbeautifier."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Speed

Run `pytest bench` to compare both libraries on your computer. `COMPAT.md` lists the differences.
