# oxiport-python-multipart

A drop-in replacement for [python-multipart](https://github.com/Kludex/python-multipart) 0.0.37 that parses multipart
bodies, query strings, and option headers in Rust.

```sh
pip install oxiport-python-multipart
```

```diff
-from python_multipart import create_form_parser
+from oxiport_python_multipart import create_form_parser
```

```python
fields = []
parser = create_form_parser(
    {"Content-Type": b"multipart/form-data; boundary=bound"},
    on_field=fields.append,
    on_file=None,
)
parser.write(b'--bound\r\nContent-Disposition: form-data; name="user"\r\n\r\nalice\r\n--bound--\r\n')
parser.finalize()
print(fields[0].field_name, fields[0].value)
# b'user' b'alice'
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/python-multipart/) has the release details.

## Speed

| Operation | python-multipart | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Form with 30 fields, `FormParser` | 0.262 ms | 0.0293 ms | 9x |
| `parse_options_header`, 200 headers | 0.84 ms | 0.143 ms | 5.9x |
| Login form, `FormParser` | 0.0302 ms | 0.0091 ms | 3.3x |
| Form with 30 fields, `MultipartParser` with Starlette's callbacks | 0.154 ms | 0.0464 ms | 3.3x |
| URL-encoded form with 30 fields, `FormParser` | 0.0355 ms | 0.0123 ms | 2.9x |
| 8 MB upload in 64 KB pieces, `MultipartParser` | 1.2 ms | 0.587 ms | 2x |
| 1 MB of line breaks in 64 KB pieces, `MultipartParser` | 0.123 ms | 0.0642 ms | 1.9x |
| Form with 30 fields in 100-byte pieces, `FormParser` | 0.457 ms | 0.238 ms | 1.9x |
| URL-encoded form with 30 fields, `QuerystringParser` | 0.0265 ms | 0.0182 ms | 1.5x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Error handling, file storage
and the Base64 decoder stay in Python and run at the original's speed.

## Compatibility

The port keeps the original Python classes, callbacks, and exceptions. It falls back to the original Python code for
unusual inputs and errors. Wheels support CPython 3.11 and newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/python-multipart/COMPAT.md) lists the cases that use
Python.

The API, Python code, and tests come from [python-multipart](https://github.com/Kludex/python-multipart) by Andrew
Dunham, Marcelo Trylesinski, and its contributors. Both projects use the Apache-2.0 license. The notices for Rust
dependencies are in `THIRD-PARTY-LICENSES.txt`.
