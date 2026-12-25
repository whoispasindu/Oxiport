# oxiport-pathspec

A drop-in replacement for [pathspec](https://github.com/cpburnz/python-pathspec) with its pattern matching in Rust. It has
the same classes, functions and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pathspec/) shows every benchmark and the main differences.

```sh
pip install oxiport-pathspec
```

```diff
-import pathspec
+import oxiport_pathspec as pathspec
```

```python
spec = pathspec.GitIgnoreSpec.from_lines(["*.pyc", "build/", "!keep.pyc"])
list(spec.match_files(["a.pyc", "keep.pyc", "src/build/x", "a.py"]))
# ['a.pyc', 'src/build/x']
spec.check_file("a.pyc")
# CheckResult(file='a.pyc', include=True, index=0)
```

## Speed

| Operation | pathspec | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `match_files` of `PathSpec`, 5,000 files | 28.6 ms | 2.77 ms | 10x |
| `match_files` of `GitIgnoreSpec`, 5,000 files | 26.9 ms | 2.76 ms | 9.7x |
| `match_files`, 5,000 `Path` objects | 28 ms | 3.81 ms | 7.3x |
| `match_file` | 0.00529 ms | 0.00105 ms | 5x |
| `check_files`, 5,000 files | 28.9 ms | 6.45 ms | 4.5x |
| `from_lines`, 30 lines | 0.09 ms | 0.0457 ms | 2x |
| `match_tree_files`, 400 files in 20 folders | 4.8 ms | 3.12 ms | 1.5x |
| `match_file` with one pattern | 0.000658 ms | 0.000564 ms | 1.2x |
| Start Python and match one file | 126 ms | 133 ms | 0.95x |

## What runs in Rust

- `match_file`, `match_files`, `match_entries`, `check_file` and `check_files` of `PathSpec` and `GitIgnoreSpec`, and with
  them `match_tree_files`, `match_tree_entries` and `check_tree_files`. Going through the folders is still Python.
- Reading the lines of a `.gitignore` file.

The attribute `regex` of a pattern is still a regular expression of Python. Rust reads it, and compares the paths itself.

Programs from other packages, such as Black, Hatch and yamllint, import `pathspec`. To use them, let that name stand for the
port before you import them:

```python
import importlib, pkgutil, sys
import oxiport_pathspec

sys.modules["pathspec"] = oxiport_pathspec
for found in pkgutil.walk_packages(oxiport_pathspec.__path__, "oxiport_pathspec."):
    sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

All 473 upstream tests of pathspec 1.1.1 also pass here, unmodified. Random patterns and files are also compared with the
original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pathspec/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer, like the original.

## Credits and license

The API, the rules and the Python code come from [pathspec](https://github.com/cpburnz/python-pathspec) by Caleb P. Burns
and contributors.

Released under the Mozilla Public License 2.0, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
