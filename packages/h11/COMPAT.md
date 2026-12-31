# Compatibility with h11 0.16.0

The tests in `tests/upstream` come from the h11 0.16.0 release. A small package named `h11_port` directs their relative
imports to the port. Differential tests compare the two libraries on random messages, pieces and errors.

## Known differences

- `__version__` reports 0.16.0. `__oxiport_version__` reports 0.1.0.
- Classes live under `oxiport_h11`. Tracebacks use that name.
- Packages that import `h11` directly, such as httpcore and Uvicorn, keep using the original.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guard checks replaced functions, methods and constants. Editing a function's `__code__` in place keeps its binding.

## Python paths

- All errors: the original's Python code raises them, so messages and states are identical.
- Incomplete headers, header blocks longer than 64 KB, folded header lines, trailers with fields, the end of the stream
  and protocol switches.
- `Data`, `EndOfMessage` and `ConnectionClosed` events, `send_with_data_passthrough`, `receive_data` and
  `start_next_cycle`.
- Subclasses of input types and connections with replaced readers or writers.
- In programs with subinterpreters, the Rust extension runs in its home interpreter. Other interpreters use Python.
