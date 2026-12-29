# oxiport-unidiff

A drop-in replacement for [unidiff](https://github.com/matiasb/python-unidiff) 1.0.1 that parses unified diffs in Rust.

```sh
pip install oxiport-unidiff
```

```diff
-from unidiff import PatchSet
+from oxiport_unidiff import PatchSet
```

```python
patch = PatchSet("--- a/hello.txt\n+++ b/hello.txt\n@@ -1 +1 @@\n-old\n+new\n")
print(patch[0].path, patch.added, patch.removed)
# hello.txt 1 1
```

Run `oxiport-unidiff` or `python -m oxiport_unidiff` from the command line.
The [package page](https://oxiport.whoispasindu.workers.dev/tools/unidiff/) has the release details.

## Speed

| Operation | unidiff | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `PatchSet(text, metadata_only=True)`, 14,400 changed lines | 3.07 ms | 0.228 ms | 13x |
| `PatchSet(text, metadata_only=True)`, 480 changed lines | 0.119 ms | 0.0122 ms | 9.7x |
| `PatchSet(text)`, 480 changed lines | 0.413 ms | 0.0728 ms | 5.6x |
| `PatchSet(text)`, 14,400 changed lines | 13 ms | 2.88 ms | 4.5x |
| `PatchSet(bytes)`, 14,400 changed lines | 12.9 ms | 2.88 ms | 4.4x |
| `PatchSet.from_string`, 14,400 changed lines | 12.9 ms | 3.12 ms | 4.1x |
| `PatchSet(text)`, 6 changed lines | 0.0126 ms | 0.0034 ms | 3.7x |
| `PatchSet(list of lines)`, 14,400 changed lines | 12.3 ms | 3.59 ms | 3.4x |
| `hunk.is_valid()`, 160 lines | 0.0331 ms | 0.011 ms | 3x |
| `patch.added` and `patch.removed`, 14,400 changed lines | 0.967 ms | 0.524 ms | 1.8x |
| `hunk.source` and `hunk.target`, 160 lines | 0.0324 ms | 0.0229 ms | 1.4x |
| `str(patch)`, 14,400 changed lines | 1.49 ms | 1.09 ms | 1.3x |
| `str(patch)`, 6 changed lines | 0.0026 ms | 0.002 ms | 1.3x |
| `hunk.source` and `hunk.target`, 6 lines | 0.0017 ms | 0.0019 ms | 0.89x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Views of very short hunks are
slightly slower than in the original, and starting Python with the port takes about 1 ms longer.

## Compatibility

The port keeps the original Python classes and their attributes. It runs the original parser for inputs outside the
Rust path and uses the original code to report parse errors. Wheels support CPython 3.9 and newer. [COMPAT.md](COMPAT.md)
covers the cases that use Python.

The API, Python code and tests come from [unidiff](https://github.com/matiasb/python-unidiff) by Matias Bordese and its
contributors. Both projects use the MIT license. The notices for Rust dependencies are in
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
