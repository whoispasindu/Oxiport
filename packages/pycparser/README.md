# oxiport-pycparser

A drop-in replacement for [pycparser](https://github.com/eliben/pycparser) with its lexer, parser and C generator in
Rust. It has the same classes, trees and errors.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pycparser/) shows every benchmark and the main differences.

```sh
pip install oxiport-pycparser
```

```diff
-from pycparser import c_generator, c_parser
+from oxiport_pycparser import c_generator, c_parser
```

```python
tree = c_parser.CParser().parse("int add(int a, int b) { return a + b; }", "add.c")
tree.ext[0].decl.name, str(tree.ext[0].coord)
# ('add', 'add.c:1:5')
print(c_generator.CGenerator().visit(tree))
# int add(int a, int b)
# {
#   return a + b;
# }
```

## Speed

| Operation | pycparser | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `parse`, a table of 5,000 numbers | 51.3 ms | 2.46 ms | 21x |
| `parse`, a program of 3.7 KB | 3.98 ms | 0.235 ms | 17x |
| `parse`, 31 KB of C with system headers | 14.2 ms | 1.12 ms | 13x |
| `parse`, 4 declarations of a C library | 0.287 ms | 0.0465 ms | 6.2x |
| Write the program as C | 0.416 ms | 0.0675 ms | 6.2x |
| Write the code with system headers as C | 0.885 ms | 0.243 ms | 3.6x |
| `parse` of `int a;` | 0.0181 ms | 0.0131 ms | 1.4x |
| `parse`, a program with an error at the end | 3.83 ms | 4.56 ms | 0.84x |
| Write `int a;` | 0.00175 ms | 0.00391 ms | 0.45x |
| Start Python and parse `int a;` | 150 ms | 161 ms | 0.93x |

An import, C code with an error in it and the smallest pieces take longer than with the original, as the table shows.

## What runs in Rust

- `CParser.parse`, and so `parse_file`, for old C and for `dialect="c23"`. The tree has the same Python objects as with
  the original, with the same `coord` of each node.
- `CGenerator.visit` for files, functions, blocks, `switch`, structures, unions, enumerations and lists of initial
  values. The original Python code writes all other nodes, because it is faster for small ones.

The classes of the nodes, `show`, `NodeVisitor` and `CLexer` for itself are the original Python code. So is all work of
subclasses of `CParser`, `CLexer` and `CGenerator`.

Programs from other packages, such as cffi, import `pycparser`. To use them, let that name stand for the port before you
import them:

```python
import importlib, pkgutil, sys
import oxiport_pycparser

sys.modules["pycparser"] = oxiport_pycparser
for found in pkgutil.walk_packages(oxiport_pycparser.__path__, "oxiport_pycparser."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

All 451 upstream tests of pycparser 3.12 also pass here, unmodified. Random C programs and changed trees are also
compared with the original on every change, with every attribute of every node.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pycparser/COMPAT.md) lists the known differences.

Wheels support CPython 3.11 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [pycparser](https://github.com/eliben/pycparser) by Eli Bendersky and
contributors.

Released under the BSD 3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
