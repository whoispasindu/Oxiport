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

| Operation | mistune | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| The page with eight plugins | 2.86 ms | 0.125 ms | 23x |
| A page, 3 KB | 2.61 ms | 0.12 ms | 22x |
| A long document, 90 KB | 66 ms | 3.77 ms | 17x |
| The page with `renderer="ast"` | 2.09 ms | 0.139 ms | 15x |
| The page with `parse`, which also gives the state | 2.66 ms | 0.193 ms | 14x |
| The page with your own renderer | 2.55 ms | 0.332 ms | 7.7x |
| Plain words, 12 KB | 0.276 ms | 0.0452 ms | 6.1x |
| A comment, 102 characters | 0.0574 ms | 0.0173 ms | 3.3x |
| `create_markdown()` and one comment | 0.0733 ms | 0.0749 ms | 0.98x |
| Start Python and import the library | 116 ms | 138 ms | 0.84x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, mistune 3.4.0, on Dec 24, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. The
rows that do not name a function or an option use `mistune.html`, apart from the plugins and your own renderer.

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
