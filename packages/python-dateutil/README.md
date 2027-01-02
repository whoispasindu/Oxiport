# oxiport-python-dateutil

A drop-in replacement for [python-dateutil](https://github.com/dateutil/dateutil) 4.0.0 with Rust fast paths for
`parser.parse`, `isoparse`, `rrule` iteration and `relativedelta` date arithmetic.

```sh
pip install oxiport-python-dateutil
```

```diff
-from dateutil import parser, rrule, relativedelta
+from oxiport_dateutil import parser, rrule, relativedelta
```

```python
from datetime import datetime
from oxiport_dateutil.parser import parse, isoparse
from oxiport_dateutil.relativedelta import relativedelta

print(parse("Thu, 25 Sep 2003 10:49:41 -0300"))
print(isoparse("2024-03-15T14:30:45+02:00"))
print(datetime(2024, 1, 31) + relativedelta(months=1))
```

The [package page](https://oxiport.whoispasindu.workers.dev/tools/python-dateutil/) has the release details.

## Speed

| Operation | python-dateutil | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `parser.parse`, ISO date and time | 0.0313 ms | 0.0061 ms | 5.1x |
| `parser.parse`, RFC 2822 | 0.0403 ms | 0.0063 ms | 6.4x |
| `parser.parse`, date in words | 0.0406 ms | 0.0051 ms | 8x |
| `parser.parse`, fuzzy sentence | 0.0559 ms | 0.0058 ms | 9.6x |
| `parser.isoparse` | 0.0053 ms | 0.0014 ms | 3.8x |
| `rrule` weekly, 100 dates | 0.227 ms | 0.0361 ms | 6.3x |
| `rrule` last Friday of 100 months | 0.427 ms | 0.0444 ms | 9.6x |
| `rrule` hourly, 1,000 dates | 1.51 ms | 0.336 ms | 4.5x |
| `date + relativedelta(months=1)` | 0.0021 ms | 0.001 ms | 2.1x |
| `relativedelta(date1, date2)` | 0.0037 ms | 0.0012 ms | 3.1x |
| `datetime.astimezone` with a `gettz` zone | 0.0108 ms | 0.0108 ms | 1x |
| `datetime + relativedelta` with float days | 0.0019 ms | 0.0023 ms | 0.85x |
| `parser.parse`, text without a date | 0.0075 ms | 0.0105 ms | 0.72x |
| `parser.isoparse`, invalid date | 0.0016 ms | 0.0023 ms | 0.71x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Errors and `relativedelta`
with float days are up to 3 µs slower than in the original. Time zone lookups, `easter`, `rrulestr` and all constructors
stay in Python and run at its speed.

## Compatibility

The port keeps the original Python classes, lazy submodule loading and error messages. Inputs outside the Rust fast
paths run through the original Python code unchanged. Wheels support CPython 3.11 and newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/python-dateutil/COMPAT.md)
lists the cases that use Python.

The API, Python code and tests come from [python-dateutil](https://github.com/dateutil/dateutil) by Gustavo Niemeyer,
Tomi Pieviläinen, Yaron de Leeuw, Paul Ganssle and dateutil contributors. Both projects use the BSD-3-Clause license.
Upstream contributions since December 2017 are also available under Apache-2.0. The notices for Rust dependencies are in
`THIRD-PARTY-LICENSES.txt`.
