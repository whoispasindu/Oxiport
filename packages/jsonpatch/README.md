# oxiport-jsonpatch

A drop-in replacement for [jsonpatch](https://github.com/stefankoegl/python-json-patch), which makes and applies JSON
Patches (RFC 6902), with its comparing and patching in Rust. It has the same classes, functions and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/jsonpatch/) shows every benchmark and the main differences.

```sh
pip install oxiport-jsonpatch
```

```diff
-import jsonpatch
+import oxiport_jsonpatch as jsonpatch
```

```python
patch = jsonpatch.make_patch({"name": "Ann", "tags": ["a"]}, {"name": "Bob", "tags": ["a", "b"]})
patch.to_string()
# '[{"op": "replace", "path": "/name", "value": "Bob"}, {"op": "add", "path": "/tags/1", "value": "b"}]'
jsonpatch.apply_patch({"name": "Ann"}, [{"op": "remove", "path": "/name"}])
# {}
```

## Speed

| Operation | jsonpatch | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `make_patch`, 200 shuffled numbers | 2.95 ms | 0.268 ms | 11x |
| `make_patch`, equal settings | 0.124 ms | 0.013 ms | 9.5x |
| `JsonPatch(...)`, 100 operations | 0.112 ms | 0.0126 ms | 8.9x |
| `apply_patch`, a list of 300 objects | 0.608 ms | 0.0717 ms | 8.5x |
| `make_patch`, two small objects | 0.0578 ms | 0.00771 ms | 7.5x |
| `apply_patch`, 20 operations | 0.0999 ms | 0.0145 ms | 6.9x |
| `apply_patch` in place, 20 operations | 0.0787 ms | 0.0116 ms | 6.8x |
| `make_patch`, lists of 300 objects | 2.83 ms | 0.452 ms | 6.3x |
| `make_patch`, settings with 60 values | 0.149 ms | 0.0243 ms | 6.1x |
| `apply_patch`, 20 operations as JSON text | 0.13 ms | 0.0258 ms | 5x |
| `apply_patch`, one operation | 0.00646 ms | 0.0023 ms | 2.8x |
| `make_patch`, objects with tuples | 0.245 ms | 0.237 ms | 1x |
| Start Python and apply one patch | 83.7 ms | 86.1 ms | 0.97x |

Start-up is slightly slower, because Python also loads the compiled file. `JsonPatch.from_string` with an empty patch
is slower too, by about 20%.

## What runs in Rust

- `make_patch`, `JsonPatch.from_diff` and `JsonPatchWithAppend.from_diff`, with all their options
- `apply_patch` and `JsonPatch.apply`, with the copy of the document they make first
- the check that `JsonPatch(...)` does on its operations
- the objects of a patch given as JSON text; Python's own `json.loads` still reads the text

They do so for plain JSON data: `dict` with `str` keys, `list`, `str`, `int`, `float`, `bool` and `None`. For anything
else, and for `atomic=True`, subclasses, your own `dumps` or `loads` and changed functions, the original Python code
runs. When an operation fails, Rust stops before it and the original code raises the error.

Other packages import `jsonpatch` itself. To let them use the port, give the port that name before you import them:

```python
import sys
import oxiport_jsonpatch

sys.modules["jsonpatch"] = oxiport_jsonpatch
```

## Compatibility

The upstream tests of jsonpatch 1.49 also pass here, unmodified. Random documents and patches are also compared with the
original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/jsonpatch/COMPAT.md) lists the known differences.

Wheels support CPython 3.11 and newer, like the original.

## Credits and license

The API, the Python code and the tests come from
[python-json-patch](https://github.com/stefankoegl/python-json-patch) by Stefan Kögl and its contributors.

Released under the BSD-3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
