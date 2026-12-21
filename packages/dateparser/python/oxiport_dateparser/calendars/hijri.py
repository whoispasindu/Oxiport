from oxiport_dateparser.calendars import CalendarBase
from oxiport_dateparser.calendars.hijri_parser import hijri_parser


class HijriCalendar(CalendarBase):
    parser = hijri_parser
