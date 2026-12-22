"""Stands in for the Rust code in subinterpreters, where the original Python code does all the work."""

from importlib.metadata import version

__version__ = version("oxiport-dateparser")


def _leave_to_python(*args):
    return None


prepare = get_date_data = is_applicable = translate = find_zone = sanitize = (
    _leave_to_python
)
