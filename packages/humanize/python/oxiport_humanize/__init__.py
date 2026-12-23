"""Main package for humanize."""

from __future__ import annotations

__lazy_modules__ = {
    "oxiport_humanize._live",
    "oxiport_humanize._version",
    "oxiport_humanize.filesize",
    "oxiport_humanize.i18n",
    "oxiport_humanize.lists",
    "oxiport_humanize.number",
    "oxiport_humanize.time",
}

from oxiport_humanize.filesize import naturalsize
from oxiport_humanize.i18n import activate, deactivate, decimal_separator, thousands_separator
from oxiport_humanize.lists import natural_list
from oxiport_humanize.number import (
    apnumber,
    clamp,
    fractional,
    intcomma,
    intword,
    metric,
    ordinal,
    scientific,
)
from oxiport_humanize.time import (
    naturaldate,
    naturalday,
    naturaldelta,
    naturaltime,
    precisedelta,
)

from ._live import __version__ as __oxiport_version__
from ._version import __version__

__all__ = [
    "__version__",
    "activate",
    "apnumber",
    "clamp",
    "deactivate",
    "decimal_separator",
    "fractional",
    "intcomma",
    "intword",
    "metric",
    "natural_list",
    "naturaldate",
    "naturalday",
    "naturaldelta",
    "naturalsize",
    "naturaltime",
    "ordinal",
    "precisedelta",
    "scientific",
    "thousands_separator",
]
