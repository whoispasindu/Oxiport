import sys

try:
    from oxiport_icalendar import _core

    if not _core.is_home():
        from oxiport_icalendar import _plain as _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_icalendar import _plain as _core

from oxiport_icalendar import _live
from oxiport_icalendar.alarms import (
    Alarms,
    AlarmTime,
)
from oxiport_icalendar.cal import (
    Alarm,
    Availability,
    Available,
    Calendar,
    Component,
    ComponentFactory,
    Event,
    FreeBusy,
    Journal,
    LazyCalendar,
    Timezone,
    TimezoneDaylight,
    TimezoneStandard,
    Todo,
)
from oxiport_icalendar.enums import (
    BUSYTYPE,
    CLASS,
    CUTYPE,
    FBTYPE,
    PARTSTAT,
    RANGE,
    RELATED,
    RELTYPE,
    ROLE,
    STATUS,
    TRANSP,
    VALUE,
)
from oxiport_icalendar.error import (
    BrokenCalendarProperty,
    ComponentEndMissing,
    ComponentStartMissing,
    FeatureWillBeRemovedInFutureVersion,
    GloballyUniqueTZIDGuessed,
    ICalParsingError,
    IncompleteAlarmInformation,
    IncompleteComponent,
    InvalidCalendar,
    JCalParsingError,
    LocalTimezoneMissing,
)

# Parameters and helper methods for splitting and joining string with escaped
# chars.
from oxiport_icalendar.parser import (
    Parameters,
    q_join,
    q_split,
)

# Property Data Value Types
from oxiport_icalendar.prop import (
    VPROPERTY,
    AdrFields,
    TypesFactory,
    vAdr,
    vBinary,
    vBoolean,
    vBroken,
    vCalAddress,
    vCategory,
    vDate,
    vDatetime,
    vDDDLists,
    vDDDTypes,
    vDuration,
    vFloat,
    vFrequency,
    vGeo,
    vInt,
    vMonth,
    vN,
    vOrg,
    vPeriod,
    vRecur,
    vSkip,
    vText,
    vTime,
    vUid,
    vUnknown,
    vUri,
    vUTCOffset,
    vWeekday,
    vXmlReference,
)
from oxiport_icalendar.prop.conference import Conference
from oxiport_icalendar.prop.image import Image

# Switching the timezone provider
from oxiport_icalendar.prop.n import NFields
from oxiport_icalendar.timezone import is_utc, use_pytz, use_zoneinfo

from .version import __version__, __version_tuple__, version, version_tuple

__oxiport_version__ = _core.__version__
__upstream_version__ = __version__

_live.watch_modules(
    *(
        name
        for name in sys.modules
        if name.startswith(f"{__name__}.") and "._" not in name
    )
)
_core.prepare(_live.replaced)

__all__ = [
    "BUSYTYPE",
    "CLASS",
    "CUTYPE",
    "FBTYPE",
    "PARTSTAT",
    "RANGE",
    "RELATED",
    "RELTYPE",
    "ROLE",
    "STATUS",
    "TRANSP",
    "VALUE",
    "VPROPERTY",
    "AdrFields",
    "Alarm",
    "AlarmTime",
    "Alarms",
    "Availability",
    "Available",
    "BrokenCalendarProperty",
    "Calendar",
    "Component",
    "ComponentEndMissing",
    "ComponentFactory",
    "ComponentStartMissing",
    "Conference",
    "Event",
    "FeatureWillBeRemovedInFutureVersion",
    "FreeBusy",
    "GloballyUniqueTZIDGuessed",
    "ICalParsingError",
    "Image",
    "IncompleteAlarmInformation",
    "IncompleteComponent",
    "InvalidCalendar",
    "JCalParsingError",
    "Journal",
    "LazyCalendar",
    "LocalTimezoneMissing",
    "NFields",
    "Parameters",
    "Timezone",
    "TimezoneDaylight",
    "TimezoneStandard",
    "Todo",
    "TypesFactory",
    "__version__",
    "__version_tuple__",
    "is_utc",
    "q_join",
    "q_split",
    "use_pytz",
    "use_zoneinfo",
    "vAdr",
    "vBinary",
    "vBoolean",
    "vBroken",
    "vCalAddress",
    "vCategory",
    "vDDDLists",
    "vDDDTypes",
    "vDate",
    "vDatetime",
    "vDuration",
    "vFloat",
    "vFrequency",
    "vGeo",
    "vInt",
    "vMonth",
    "vN",
    "vOrg",
    "vPeriod",
    "vRecur",
    "vSkip",
    "vText",
    "vTime",
    "vUTCOffset",
    "vUid",
    "vUnknown",
    "vUri",
    "vWeekday",
    "vXmlReference",
    "version",
    "version_tuple",
]
