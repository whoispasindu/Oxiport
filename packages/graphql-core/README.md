# oxiport-graphql-core

A drop-in replacement for [graphql-core](https://github.com/graphql-python/graphql-core) 3.3.3.
Rust parses GraphQL queries and schemas, prints syntax trees and removes ignored characters.

```sh
pip install oxiport-graphql-core
```

Change one import.

```diff
-from graphql import parse, print_ast
+from oxiport_graphql import parse, print_ast
```

```python
document = parse("{ hero { name } }")
print(print_ast(document))
```

```graphql
{
  hero {
    name
  }
}
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/graphql-core/) has the release details.

## Speed

| Operation | graphql-core | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `strip_ignored_characters` | 0.0822 ms | 0.0054 ms | 15x |
| `parse` with `no_location=True`, same query | 0.153 ms | 0.0271 ms | 5.6x |
| `print_ast`, 19 KB schema | 8.17 ms | 2.13 ms | 3.8x |
| `print_ast`, same query | 0.126 ms | 0.0369 ms | 3.4x |
| `parse`, 350-character query | 0.167 ms | 0.0539 ms | 3.1x |
| `parse`, 19 KB schema | 12.2 ms | 5.14 ms | 2.4x |
| `parse_value` | 0.0248 ms | 0.0131 ms | 1.9x |
| `parse`, `{ hello }` | 0.0097 ms | 0.0085 ms | 1.1x |
| `graphql_sync`, 50 objects | 0.73 ms | 0.72 ms | 1x |
| `validate` | 0.344 ms | 0.354 ms | 0.97x |
| `build_schema`, small schema | 0.328 ms | 0.366 ms | 0.9x |
| `parse`, syntax error | 0.0192 ms | 0.0258 ms | 0.74x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Building schemas, validating
and running queries stay in Python and run at about the original's speed. A syntax error is found twice, so reporting it
takes about 7 µs longer.

## Compatibility

The package supports CPython 3.10 and newer. It keeps the original Python classes and error messages.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/graphql-core/COMPAT.md) lists the cases that use Python.

The API, Python code, tests and examples come from
[GraphQL-core](https://github.com/graphql-python/graphql-core) by Christoph Zwerschke,
Syrus Akbary and the GraphQL contributors. Both projects use the MIT license.
The Rust dependency notices are in `THIRD-PARTY-LICENSES.txt`.
