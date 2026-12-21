# oxiport-icalendar

A drop-in replacement for [icalendar](https://github.com/collective/icalendar) with its reading and writing loops
written in Rust. It keeps the `icalendar` 7.3.3 API, classes, methods, arguments, and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/icalendar/) shows every benchmark and the main differences.

```sh
pip install oxiport-icalendar
```

```diff
-import icalendar
+import oxiport_icalendar as icalendar
```

```python
from datetime import datetime
from zoneinfo import ZoneInfo

import oxiport_icalendar as icalendar

cal = icalendar.Calendar()
cal.add("version", "2.0")
cal.add("prodid", "-//Example//My Calendar//EN")

event = icalendar.Event()
event.add("summary", "Team meeting")
event.add("dtstart", datetime(2026, 1, 15, 9, 0, tzinfo=ZoneInfo("UTC")))
event.add("dtend", datetime(2026, 1, 15, 10, 0, tzinfo=ZoneInfo("UTC")))
cal.add_component(event)

raw = cal.to_ical()
parsed = icalendar.Calendar.from_ical(raw)
```

The command line tool is installed as `oxiport-icalendar`.

## What runs in Rust

- Splitting and unfolding content lines, and folding lines at 75 UTF-8 bytes when writing.
- Parsing ordinary content lines and parameters into `Component` trees, including `vText`, `vUri`, `vCalAddress`,
  `vUnknown`, `vInt`, `vDDDTypes` (dates, datetimes, and durations), `vDDDLists`, `vUTCOffset`, `vCategory`, and
  `vRecur`.
- Writing ordinary `Component` trees, `Parameters`, and those value types.

## What uses the original Python code

Everything else is the original `icalendar` 7.3.3 Python code, including `walk`, `start`/`end` properties, jCal
conversion, alarms, timezone provider lookups, custom components, custom value types, `FREEBUSY`,
strict content lines, unusual lines, and any code that runs after a method on a component or value class is replaced.

## Speed

| Operation | icalendar | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Read 500 events | 106.4 ms | 6.39 ms | 17x |
| Read 1 event | 0.274 ms | 0.0314 ms | 8.7x |
| Write 500 events | 53.6 ms | 1.84 ms | 29x |
| Write 1 event | 0.149 ms | 0.0125 ms | 12x |
| Build 500 events in Python and write them | 75 ms | 25.9 ms | 2.9x |
| Walk 500 events and read start and end | 1.81 ms | 1.79 ms | 1x |
| Start Python and import the library | 294 ms | 293 ms | 1x |

Median times on an Intel Core i5-13420H with Windows 11 and CPython 3.12, the lower of two runs. Run `pytest bench` to
measure it on your machine.

Making events in Python and reading their fields runs the original Python code, so those steps are not faster.

## Compatibility

[COMPAT.md](COMPAT.md) lists the known differences and the paths that fall back to Python.

The package supports Python 3.10 and newer.

## Credits and license

The API and the Python code come from [icalendar](https://github.com/collective/icalendar) by the `icalendar` authors
and contributors.

Released under the BSD-2-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
