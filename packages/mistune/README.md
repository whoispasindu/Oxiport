# oxiport-mistune

A drop-in replacement for [mistune](https://github.com/lepture/mistune) with its Markdown parser written in Rust. It has
the same functions, classes, plugins, options, tokens and HTML.

The [website](https://oxiport.whoispasindu.workers.dev/tools/mistune/) shows every benchmark and the main differences.

```sh
pip install oxiport-mistune
```

```diff
-import mistune
+import oxiport_mistune as mistune
```

```python
mistune.html("# Hello\n\nThis is *fast*.")
# '<h1>Hello</h1>\n<p>This is <em>fast</em>.</p>\n'

markdown = mistune.create_markdown(plugins=["table", "footnotes"], renderer="ast")
markdown("A note[^1]\n\n[^1]: here")
```

## Speed

The numbers are added after the final measurement. Run `pytest bench` to measure it yourself.

A short first text of a new `Markdown` object is converted by the original Python code, so `create_markdown()` for each
short text gains nothing. Starting is a little slower, because there are more files to load.

## Renderers and plugins

These run in Rust: `HTMLRenderer`, `renderer="ast"`, all plugins of the original, and `add_toc_hook` without a
`heading_id` function of your own. `MarkdownRenderer` and `RSTRenderer` are Python, and Rust parses the text for them.

A subclass of `HTMLRenderer` with methods of your own works too. Rust calls your methods with the same arguments and in
the same order as the original, and does the rest itself.

Directives, and rules or hooks of your own, run in the original Python code, which is part of this package.

Plugins and programs from other packages import `mistune`. To use them, let that name stand for the port before you
import them:

```python
import importlib, pkgutil, sys
import oxiport_mistune

sys.modules["mistune"] = oxiport_mistune
for found in pkgutil.walk_packages(oxiport_mistune.__path__, "oxiport_mistune."):
    if not found.name.endswith("__main__"):
        sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

`nbconvert` works this way.

## Compatibility

All 1,324 upstream tests of mistune 3.4.0 also pass here, unmodified. Random documents, options, renderers and changed
objects are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/mistune/COMPAT.md) lists the known differences.

Like the original, `mistune.html` keeps raw HTML. Use it only for text that you trust, or clean the result with a
sanitizer.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [mistune](https://github.com/lepture/mistune) by Hsiaoming Yang and
contributors.

Released under the BSD 3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
