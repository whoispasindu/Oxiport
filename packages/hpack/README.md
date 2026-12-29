# oxiport-hpack

A drop-in replacement for [hpack](https://github.com/python-hyper/hpack) 4.2.0 that encodes and decodes HTTP/2 headers
and Huffman strings in Rust.

```sh
pip install oxiport-hpack
```

```diff
-from hpack import Encoder, Decoder
+from oxiport_hpack import Encoder, Decoder
```

```python
encoder = Encoder()
decoder = Decoder()
block = encoder.encode([(":method", "GET"), (":scheme", "https"), (":path", "/")])
print(decoder.decode(block))
# [(':method', 'GET'), (':scheme', 'https'), (':path', '/')]
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/hpack/) has the release details.

## Speed

| Operation | hpack | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Encode a browser request, new `Encoder` | 0.0715 ms | 0.0063 ms | 11x |
| Encode a browser request, warm `Encoder` | 0.0157 ms | 0.0036 ms | 4.4x |
| Encode a browser request from a generator, warm `Encoder` | 0.0163 ms | 0.0064 ms | 2.5x |
| Decode a browser request, new `Decoder` | 0.0782 ms | 0.007 ms | 11x |
| Decode a browser request, warm `Decoder` | 0.0174 ms | 0.0035 ms | 5x |
| Encode a response with long cookies | 0.167 ms | 0.0065 ms | 26x |
| Decode a response with long cookies | 0.166 ms | 0.0082 ms | 20x |
| Huffman encode, 1 KB | 0.21 ms | 0.0014 ms | 153x |
| Huffman decode, 1 KB | 0.131 ms | 0.0039 ms | 34x |
| Encode one short header, warm `Encoder` | 0.0011 ms | 0.0013 ms | 0.9x |
| Encode one short header from a generator | 0.0013 ms | 0.0016 ms | 0.83x |
| Decode a block with an error | 0.0021 ms | 0.0031 ms | 0.68x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Encoding a single short header
and reporting a decoding error are slower than in the original, by about 1 µs or less.

## Compatibility

The port keeps the original Python classes and dynamic table state. It runs the original Python code for inputs outside
the Rust path, when DEBUG logging is enabled, and when reporting decoding errors. Wheels support CPython 3.10 and
newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/hpack/COMPAT.md) covers the cases that use Python.

The API, Python code and tests come from [hpack](https://github.com/python-hyper/hpack) by Cory Benfield and its
contributors. The Huffman decoding table is derived from nghttp2 by Tatsuhiro Tsujikawa. Both projects use the MIT
license. The notices for Rust dependencies are in `THIRD-PARTY-LICENSES.txt`.
