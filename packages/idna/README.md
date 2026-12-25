# oxiport-idna

A drop-in replacement for [idna](https://github.com/kjd/idna), Internationalized Domain Names in Applications
(IDNA 2008 and UTS #46), with its whole calls in Rust. It has the same functions, exceptions and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/idna/) shows every benchmark and the main differences.

```sh
pip install oxiport-idna
```

```diff
-import idna
+import oxiport_idna as idna
```

```python
idna.encode("münchen.example.com")
# b'xn--mnchen-3ya.example.com'
idna.decode(b"xn--mnchen-3ya.example.com")
# 'münchen.example.com'
idna.uts46_remap("Bücher.Example")
# 'bücher.example'
```

## Speed

| Operation | idna | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `decode`, the long Japanese name | 0.335 ms | 0.0126 ms | 27x |
| `encode`, a Japanese name with 125 characters | 0.226 ms | 0.00979 ms | 23x |
| `encode`, an Arabic name | 0.0401 ms | 0.00235 ms | 17x |
| `encode`, a Cyrillic name | 0.0364 ms | 0.00231 ms | 16x |
| `encode`, `www.example.com` | 0.00332 ms | 0.00049 ms | 6.8x |
| `decode`, `xn--mnchen-3ya.example.com` | 0.0126 ms | 0.00187 ms | 6.7x |
| `encode`, `münchen.example.com` | 0.0106 ms | 0.00165 ms | 6.4x |
| `encode(..., uts46=True)`, `Bücher.Example` | 0.0111 ms | 0.00197 ms | 5.6x |
| `decode`, `www.example.com` | 0.00299 ms | 0.000574 ms | 5.2x |
| `uts46_remap`, a Cyrillic name | 0.00373 ms | 0.00169 ms | 2.2x |
| `check_bidi`, 3 letters | 0.000266 ms | 0.000166 ms | 1.6x |
| `check_label`, 3 letters | 0.000284 ms | 0.000243 ms | 1.2x |
| `uts46_remap`, `WWW.Example.com` | 0.000243 ms | 0.000243 ms | 1x |
| `encode` with an error, `münchen_.com` | 0.00635 ms | 0.00724 ms | 0.88x |
| `encode` with an error, `a..b` | 0.00262 ms | 0.00332 ms | 0.79x |
| `encode` with an error, `foo_bar.com` | 0.00524 ms | 0.00673 ms | 0.78x |
| Start Python and encode one name | 80.8 ms | 81.8 ms | 0.99x |

## What runs in Rust

`encode`, `decode`, `alabel`, `ulabel`, `check_label`, `check_bidi` and `uts46_remap` for input that they accept,
including Punycode. The codec and `oxiport_idna.compat` use these functions.

The original Python code, shipped in this package, does everything else: it raises all errors and warnings, so
exceptions and their attributes are the original's. The command `python -m oxiport_idna` (also `oxiport-idna`) is
Python too.

Programs from other packages, such as requests and httpx, import `idna`. To use the port there, let that name stand
for it before you import them:

```python
import importlib, pkgutil, sys
import oxiport_idna

sys.modules["idna"] = oxiport_idna
for found in pkgutil.walk_packages(oxiport_idna.__path__, "oxiport_idna."):
    if not found.name.endswith("__main__"):
        sys.modules[found.name[8:]] = importlib.import_module(found.name)
```

## Compatibility

The upstream tests of idna 3.22 also pass here, unmodified. Every code point and much random input are compared
with the original. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/idna/COMPAT.md) lists the
known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the rules, the tables and the Python code come from [idna](https://github.com/kjd/idna) by Kim Davies and
contributors.

Released under the BSD 3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
