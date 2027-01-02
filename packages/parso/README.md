# oxiport-parso

A Rust-powered replacement for [parso](https://github.com/davidhalter/parso) 0.8.8.
It parses Python source, including unfinished code, and preserves whitespace and comments.

The [website](https://oxiport.whoispasindu.workers.dev/tools/parso/) shows every benchmark and the main differences.

```sh
pip install oxiport-parso
```

```diff
-import parso
+import oxiport_parso as parso
```

```python
grammar = parso.load_grammar(version="3.12")
module = grammar.parse("answer = 42  # result\n")
print(module.get_first_leaf().value)
# answer
print(module.get_code(), end="")
# answer = 42  # result
```

## Speed

| Operation | parso | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Parse 3 KB | 4.5 ms | 0.665 ms | 6.7x |
| Parse 40 KB with syntax errors | 74.4 ms | 11.4 ms | 6.5x |
| Parse 40 KB | 73.9 ms | 11.5 ms | 6.4x |
| Parse 40 KB without error recovery | 72.4 ms | 11.6 ms | 6.2x |
| Split 40 KB into lines | 0.146 ms | 0.039 ms | 3.7x |
| Tokenize 40 KB | 20.8 ms | 7.48 ms | 2.7x |
| Parse one assignment | 0.0528 ms | 0.0254 ms | 2x |
| Parse 40 KB again after a small edit | 1.25 ms | 0.985 ms | 1.2x |
| Find the leaf at a position | 0.0109 ms | 0.0091 ms | 1.1x |
| `get_code()` of a 40 KB module | 3.06 ms | 3.03 ms | 1x |
| `iter_errors()` of a 40 KB module | 25.2 ms | 25.2 ms | 1x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Walking a tree, `get_code()`
and the syntax checks use the original's code and run at its speed.

## How it works

Rust scans Python code and runs the grammar's state machine. It handles syntax errors and
builds ordinary parso trees. The original Python constructors set parent links and group
parameters. Python also generates the grammar, checks syntax, navigates the tree and manages
the caches. The incremental parser can stop between tokens and reuse unchanged nodes.

Wheels support CPython 3.10 and newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/parso/COMPAT.md)
lists the fallback paths and differences. Other packages such as jedi import `parso` itself. To let them use the port, give the port that name first:

```python
import importlib
import pkgutil
import sys

import oxiport_parso

for module in pkgutil.walk_packages(oxiport_parso.__path__, "oxiport_parso."):
    importlib.import_module(module.name)
for name in [name for name in sys.modules if name.split(".")[0] == "oxiport_parso"]:
    sys.modules[name.removeprefix("oxiport_")] = sys.modules[name]
```

## Credits and license

The API, Python code, grammars and tests come from parso by David Halter and contributors.
See `AUTHORS.txt` and `LICENSE` for the MIT and Python Software Foundation
terms. The notices for the Rust crates are in `THIRD-PARTY-LICENSES.txt`.
