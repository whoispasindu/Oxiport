# oxiport-croniter

A drop-in replacement for [croniter](https://github.com/pallets-eco/croniter) 8.0.1 that expands cron expressions and
searches for fire times in Rust.

```sh
pip install oxiport-croniter
```

```diff
-from croniter import croniter
+from oxiport_croniter import croniter
```

```python
from datetime import datetime

itr = croniter("*/5 * * * *", datetime(2024, 1, 15, 10, 3))
print(itr.get_next(datetime))
# 2024-01-15 10:05:00
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/croniter/) has the release details.

## Speed

| Operation | croniter | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `croniter("*/5 * * * *", base)` | 0.0194 ms | 0.003 ms | 6.5x |
| `croniter(...)`, a complex expression with six fields | 0.0595 ms | 0.0038 ms | 16x |
| `croniter.is_valid(...)`, the same expression | 0.0545 ms | 0.0031 ms | 18x |
| `croniter.match("*/5 9-17 * * mon-fri", base)` | 0.0658 ms | 0.0113 ms | 5.8x |
| 100 x `get_next`, every 5 minutes (naive) | 0.907 ms | 0.168 ms | 5.4x |
| 100 x `get_next`, weekdays at 9:00 (naive) | 1.39 ms | 0.166 ms | 8.4x |
| 100 x `get_next`, 13th or Friday (naive) | 2.19 ms | 0.166 ms | 13x |
| 100 x `get_next`, 2nd Friday (naive) | 1.78 ms | 0.187 ms | 9.5x |
| 100 x `get_next`, every 5 minutes (UTC) | 1.37 ms | 0.186 ms | 7.4x |
| 100 x `get_next`, weekdays at 9:00 (UTC) | 1.88 ms | 0.184 ms | 10x |
| 100 x `get_next`, 13th or Friday (UTC) | 3.14 ms | 0.186 ms | 17x |
| 100 x `get_next`, 2nd Friday (UTC) | 2.35 ms | 0.217 ms | 11x |
| 100 x `get_next`, every 5 minutes (`ZoneInfo`) | 1.47 ms | 0.312 ms | 4.7x |
| 100 x `get_next`, weekdays at 9:00 (`ZoneInfo`) | 2.03 ms | 0.344 ms | 5.9x |
| 100 x `get_next`, 13th or Friday (`ZoneInfo`) | 3.56 ms | 0.483 ms | 7.4x |
| 100 x `get_next`, 2nd Friday (`ZoneInfo`) | 2.87 ms | 0.967 ms | 3x |
| `croniter_range`, one month of hours | 6.18 ms | 1.25 ms | 4.9x |
| `croniter("H H * * *", base, hash_id="x")` | 0.012 ms | 0.012 ms | 1x |
| `croniter("0 0 * * fri#2", base)` | 0.0132 ms | 0.0147 ms | 0.9x |
| `croniter.is_valid("99 * * * *")` | 0.0032 ms | 0.0043 ms | 0.75x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Building a schedule with `#`,
and rejecting an invalid expression, are about 1 µs slower than in the original. Hashed and strict expressions run at
its speed.

## Compatibility

The port keeps the original Python classes, constants, exceptions, and error messages. It runs the original Python code
for inputs outside the Rust path and for all error reporting. Wheels support CPython 3.11 and newer.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/croniter/COMPAT.md) covers the cases that use Python.

The API, Python code, and tests come from [croniter](https://github.com/pallets-eco/croniter) by Matsumoto Taichi,
kiorky, Ash Berlin-Taylor, Jarek Potiuk, and contributors. Both projects use the MIT license. The notices for Rust
dependencies are in `THIRD-PARTY-LICENSES.txt`.
