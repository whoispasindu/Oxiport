# oxiport-tinycss2

A drop-in replacement for [tinycss2](https://github.com/Kozea/tinycss2) with its tokenizer, parser and serializer in
Rust. It has the same functions, node classes and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/tinycss2/) shows every benchmark and the main differences.

```sh
pip install oxiport-tinycss2
```

```diff
-import tinycss2
+import oxiport_tinycss2 as tinycss2
```

```python
rules = tinycss2.parse_stylesheet("a:hover { color: RED !important }")
declaration = tinycss2.parse_blocks_contents(rules[0].content, skip_whitespace=True)[0]
declaration.name, declaration.important
# ('color', True)
tinycss2.serialize(rules)
# 'a:hover { color: RED !important }'
```

## Speed

| Operation | tinycss2 | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `serialize`, the same stylesheet | 4.25 ms | 0.597 ms | 7.1x |
| `parse_stylesheet`, 35 KB of CSS | 14.4 ms | 2.58 ms | 5.6x |
| `parse_blocks_contents`, a style attribute | 0.0214 ms | 0.00524 ms | 4.1x |
| `serialize`, 3 values | 0.00242 ms | 0.000645 ms | 3.7x |
| `parse_blocks_contents` of its 150 rules | 0.697 ms | 0.283 ms | 2.5x |
| `serialize_identifier` | 0.000777 ms | 0.000305 ms | 2.5x |
| `color3.parse_color` of `rgb(10, 20, 30)` | 0.0114 ms | 0.00485 ms | 2.4x |
| `parse_one_component_value` of one word | 0.00127 ms | 0.000772 ms | 1.6x |
| Start Python and parse one rule | 88 ms | 91.8 ms | 0.96x |

## What runs in Rust

- All functions that parse CSS: `parse_stylesheet`, `parse_stylesheet_bytes`, `parse_rule_list`, `parse_one_rule`,
  `parse_blocks_contents`, `parse_declaration_list`, `parse_one_declaration`, `parse_one_component_value` and
  `parse_component_value_list`. They take text or a list of nodes, and make the same Python objects as the original.
- `serialize`, `serialize_identifier` and the method `serialize` of all nodes.

`parse_color` of `color3`, `color4` and `color5`, and `parse_nth`, are the original Python code. They are faster for
text, because Rust splits it into tokens.

Programs from other packages, such as WeasyPrint, CairoSVG and bleach, import `tinycss2`. To use them, let that name
stand for the port before you import them:

```python
import importlib, pkgutil, sys
import oxiport_tinycss2

sys.modules["tinycss2"] = oxiport_tinycss2
for found in pkgutil.walk_packages(oxiport_tinycss2.__path__, "oxiport_tinycss2."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

All 16,968 upstream tests of tinycss2 1.5.1 also pass here, unmodified. Random CSS and changed nodes are also compared
with the original on every change, with every attribute of every node.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/tinycss2/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [tinycss2](https://github.com/Kozea/tinycss2) by Simon Sapin,
CourtBouillon and contributors. The CSS test files come from
[css-parsing-tests](https://github.com/CourtBouillon/css-parsing-tests), in the public domain.

Released under the BSD 3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
