# Compatibility with GenSON 1.4.0

The tests in `tests/upstream` come from the GenSON 1.4.0 release. The test setup directs their imports and CLI
subprocesses to the port. The differential suite compares the port with an installed GenSON 1.4.0.
On Windows, 110 upstream tests pass and the POSIX terminal test is skipped.

## Package names

- Python classes live under `oxiport_genson`. Pickles and tracebacks use that name.
- `__version__` reports 1.4.0. `__oxiport_version__` reports 0.1.0.
- The command is named `oxiport-genson`. Module invocation shows `usage: genson`.
- Debuggers and profilers see the Python method calls that enter Rust.

## Python paths

Python still handles seed schemas, JSON output, warnings, and the command line. Rust checks the original method and
constant bindings before it runs. An in-place edit to a function's code keeps its binding.

Subclasses of input types, unsupported values, lone surrogates, large integers, and deep input run in Python.
Custom node classes and enum strategies also use Python. Adding data to an object with pattern properties uses
Python. Seeded tuples, typeless strategies, and ordinary pattern properties can be serialized in Rust.

When Rust declines an addition, Python handles it from the start. If Python raises an error partway through,
it keeps the work it already did. Other interpreters in the same process use Python.

GenSON was written by Jon Wolverton with contributions from David Kay, KOLANICH, YehudaCorsia, Brad Sokol,
John Vandenberg, shtutzim, and Mike Ralphson.
