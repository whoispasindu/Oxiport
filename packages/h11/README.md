# oxiport-h11

A Rust-powered drop-in replacement for [h11](https://github.com/python-hyper/h11) 0.16.0. It reads and writes HTTP/1.1
messages. You send and receive the bytes yourself.

```sh
pip install oxiport-h11
```

```diff
-import h11
+import oxiport_h11 as h11
```

```python
server = h11.Connection(h11.SERVER)
server.receive_data(b"GET / HTTP/1.1\r\nHost: example.org\r\n\r\n")
request = server.next_event()
server.next_event()  # EndOfMessage()

wire = server.send(h11.Response(status_code=200, headers=[("Content-Length", "2")]))
wire += server.send(h11.Data(data=b"hi"))
wire += server.send(h11.EndOfMessage())
# b'HTTP/1.1 200 \r\nContent-Length: 2\r\n\r\nhi'
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/h11/) has the release details.

## Speed

| Operation | h11 | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `Request(...)`, 5 headers | 0.0077 ms | 0.0026 ms | 3x |
| Server: read a GET request with 12 headers, answer it | 0.0487 ms | 0.0175 ms | 2.8x |
| `Response(...)`, 8 headers | 0.0091 ms | 0.0033 ms | 2.8x |
| Client: send a request, read the answer | 0.0398 ms | 0.0168 ms | 2.4x |
| Read a request that arrives in three parts | 0.0322 ms | 0.0135 ms | 2.4x |
| Read a chunked answer with 50 chunks | 0.209 ms | 0.106 ms | 2x |
| Read a 100 KB upload in 16 KB pieces | 0.0412 ms | 0.0244 ms | 1.7x |
| Send a chunked answer with 50 chunks | 0.129 ms | 0.105 ms | 1.2x |
| Send one small chunk | 0.0013 ms | 0.0014 ms | 0.99x |
| Reject an invalid request | 0.0066 ms | 0.01 ms | 0.66x |
| `next_event()` while the request is incomplete | 0.0009 ms | 0.0024 ms | 0.39x |
| `next_event()` while the connection is paused | 0.0003 ms | 0.0009 ms | 0.34x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Asking for an event when there
is none, and rejecting an invalid message, are 1 to 4 µs slower than in the original.

## Compatibility

The classes and the state of a connection stay the original's Python objects. Rust checks headers, reads messages and
writes them. Errors and rare messages run the original's Python code. Wheels support CPython 3.9 and newer.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/h11/COMPAT.md) lists the cases that use Python.

The API, Python code and tests come from [h11](https://github.com/python-hyper/h11) by Nathaniel J. Smith and its
contributors. Both projects use the MIT license. The notices for Rust dependencies are in
`THIRD-PARTY-LICENSES.txt`.
