# oxiport-xmltodict

A drop-in replacement for [xmltodict](https://github.com/martinblech/xmltodict) with its core written in Rust. It has the
same functions, arguments, error messages and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/xmltodict/) shows every benchmark and the main differences.

```sh
pip install oxiport-xmltodict
```

```diff
-import xmltodict
+import oxiport_xmltodict as xmltodict
```

```python
xmltodict.parse('<order id="7"><item>spam</item><item>eggs</item></order>')
# {'order': {'@id': '7', 'item': ['spam', 'eggs']}}

xmltodict.unparse({"order": {"@id": "7", "item": ["spam", "eggs"]}}, pretty=True)
```

## Speed

| Operation | xmltodict | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Read a document with 2 elements | 0.0121 ms | 0.0032 ms | 3x |
| Read 1,000 items | 7.76 ms | 0.781 ms | 9x |
| Read 1,000 items, indented | 8.81 ms | 1.04 ms | 8x |
| Read 1,000 items from a binary file object | 7.86 ms | 0.794 ms | 9x |
| Read 1,000 items with namespaces | 3.03 ms | 0.801 ms | 3x |
| Read item by item with a callback | 7.54 ms | 2.98 ms | 2x |
| Read with a postprocessor | 8.36 ms | 3.72 ms | 2x |
| Read item by item from a file object | 7.64 ms | 7.69 ms | 1x |
| Write a document with 2 elements | 0.0082 ms | 0.0042 ms | 1.9x |
| Write 1,000 items | 14.6 ms | 0.543 ms | 26x |
| Write 1,000 items, indented | 16.1 ms | 0.584 ms | 27x |
| Write with a preprocessor | 14.8 ms | 15.1 ms | 1x |
| Start Python and import the library | 176 ms | 179 ms | 1x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, xmltodict 1.1.1, on Dec 22, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. The
document has 1,000 items with 4 elements each, 97 KB in all. Starting Python alone takes about 50 ms.

Some input goes through the original Python code at about its speed, such as compressed files and dictionaries with
objects of your own classes. COMPAT.md lists those cases.

## Compatibility

All 329 upstream tests of xmltodict 1.1.1 also pass here, unmodified. Random documents and dictionaries with random
options are also compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/xmltodict/COMPAT.md) lists the known differences.

Wheels support CPython 3.11 and newer.

## Credits and license

The API and the Python code come from [xmltodict](https://github.com/martinblech/xmltodict) by Martin Blech and
contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
