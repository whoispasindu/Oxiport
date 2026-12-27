"""Reads sheets and shared strings with the Rust code.

Rust finds the rows. The XML around them, and rows with something rare, go to the original code piece by piece.
If there is an error, the original code starts again and skips what is done, so that it finds the same error.
"""

from xml.etree.ElementTree import XMLPullParser

from oxiport_openpyxl import _fast

_CHUNK = 65536


class _Broken(Exception):
    """The original code has to start again."""


def rows(parser, target=None):
    """The rows of a sheet, as `target` says or as lists of dictionaries."""
    from oxiport_openpyxl.worksheet import _reader

    if not _can_read(parser):
        return parser._parse_events(_reader.iterparse(parser.source))
    return _rows(parser, _fast.core.SheetReader(_fast.types, parser, target), _reader)


def rows_to_bind(reader):
    """The rows that `reader` still has to put into its sheet. Rust does it with the others."""
    from oxiport_openpyxl.worksheet._reader import WorksheetReader

    if type(reader) is WorksheetReader and type(reader.ws._cells) is dict and _can_read(reader.parser):
        return rows(reader.parser, ("cells", reader.ws))
    return reader.parser.parse()


def rows_to_read(sheet, parser, min_col, max_col, values_only):
    """The rows of a sheet that is only read, with their cells or values."""
    from oxiport_openpyxl.worksheet._read_only import ReadOnlyWorksheet

    if type(sheet) is ReadOnlyWorksheet and "_get_row" not in vars(sheet) and _can_read(parser):
        found = rows(parser, ("values" if values_only else "read_only", sheet, min_col, max_col or 0))
    else:
        found = parser.parse()
    for index, row in found:
        yield index, row if type(row) is tuple else sheet._get_row(row, min_col, max_col, values_only)


def strings(source, original):
    """The shared strings. `original` adds those in the events of an XML parser to a list."""
    from oxiport_openpyxl.reader.strings import iterparse

    found = []
    if _fast.core is None or not _fast.reading.is_same() or not _can_restart(source):
        original(iterparse(source), found)
        return found
    start = source.tell()
    try:
        for events in _events(source, _fast.core.StringReader(found)):
            original(events, found)
        return found
    except _Broken:
        source.seek(start)
    found = []
    original(iterparse(source), found)
    return found


def _can_restart(source):
    try:
        return source.seekable()
    except Exception:
        return False


def _can_read(parser):
    from oxiport_openpyxl.worksheet._reader import WorkSheetParser

    return (
        _fast.core is not None
        and type(parser) is WorkSheetParser
        and type(parser.shared_strings) is list
        and not vars(parser).keys() & vars(WorkSheetParser).keys()
        and _can_restart(parser.source)
        and _fast.reading.is_same()
    )


def _handled_tags(module):
    others = (module.CELL_TAG, module.VALUE_TAG, module.FORMULA_TAG, module.DATA_TAG, module.DIMENSION_TAG)
    return {value for name, value in vars(module).items() if name.endswith("_TAG")}.difference(others)


def _rows(parser, reader, module):
    source = parser.source
    tags = _handled_tags(module)
    start = source.tell()
    handled = 0

    def counted(events):
        nonlocal handled
        for event in events:
            handled += event[1].tag in tags
            yield event

    def left(events):
        skip = handled + reader.rows
        for event in events:
            if skip and event[1].tag in tags:
                skip -= 1
                event[1].clear()
            else:
                yield event

    try:
        for found in _events(source, reader):
            if type(found) is tuple:
                yield found
            else:
                yield from parser._parse_events(counted(found))
        return
    except _Broken:
        source.seek(start)
    yield from parser._parse_events(left(module.iterparse(source)))


def _events(source, reader):
    """What `reader` finds: finished rows, and the events of the XML that it leaves to Python."""
    pull = XMLPullParser()
    is_open = True
    while True:
        found = reader.next()
        if found is None:
            if not is_open:
                raise _Broken
            data = _try(source.read, _CHUNK)
            is_open = bool(data)
            _try(reader.feed, data)
        elif type(found) is tuple:
            yield found
        elif found:
            _try(pull.feed, found)
            yield _checked(pull)
        else:
            _try(pull.close)
            yield _checked(pull)
            return


def _checked(pull):
    events = pull.read_events()
    while True:
        try:
            event = next(events)
        except StopIteration:
            return
        except SyntaxError as error:
            raise _Broken from error
        yield event


def _try(work, *arguments):
    try:
        return work(*arguments)
    except Exception as error:
        raise _Broken from error
