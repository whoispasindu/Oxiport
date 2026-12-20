"""Rust-powered drop-in replacement for ExifRead."""

import io
import logging
import re
from typing import Any, BinaryIO, Optional

from oxiport_exifread import original
from oxiport_exifread._core import Reader
from oxiport_exifread.core.exceptions import ExifNotFound, InvalidExif
from oxiport_exifread.core.exif_header import ExifHeader
from oxiport_exifread.core.find_exif import determine_type, get_endian_str
from oxiport_exifread.core.ifd_tag import IfdTag
from oxiport_exifread.core.xmp import find_xmp_data
from oxiport_exifread.exif_log import get_logger
from oxiport_exifread.serialize import convert_types
from oxiport_exifread.tags import DEFAULT_STOP_TAG, IGNORE_TAGS
from oxiport_exifread.tags.exif import EXIF_TAGS
from oxiport_exifread.tags.fields import FieldType
from oxiport_exifread.tags.makernote import apple, canon, casio, dji, fujifilm, nikon, olympus, sony
from oxiport_exifread.tags.str_utils import make_string, make_string_uc
from oxiport_exifread.utils import Ratio

__version__ = "0.1.0"
__upstream_version__ = "3.5.1"

logger = get_logger()


def _functions(table: Any) -> list[Any]:
    """Find every function in a tag table and the tables inside it."""
    if callable(table):
        return [table]
    if isinstance(table, dict):
        table = table.values()
    elif not isinstance(table, (list, tuple)):
        return []
    return [function for item in table for function in _functions(item)]


_TAG_TABLES = (
    EXIF_TAGS,
    nikon.TAGS_OLD,
    nikon.TAGS_NEW,
    olympus.TAGS,
    casio.TAGS,
    sony.TAGS,
    fujifilm.TAGS,
    apple.TAGS,
    dji.TAGS,
    canon.TAGS,
    canon.OFFSET_TAGS,
    canon.CAMERA_INFO_MODEL_MAP,
)

_read = Reader(
    {
        "IfdTag": IfdTag,
        "Ratio": Ratio,
        "field_types": tuple(FieldType),
        "EXIF_TAGS": EXIF_TAGS,
        "IGNORE_TAGS": IGNORE_TAGS,
        "make_string": make_string,
        "make_string_uc": make_string_uc,
        "nikon_old": nikon.TAGS_OLD,
        "nikon_new": nikon.TAGS_NEW,
        "olympus": olympus.TAGS,
        "casio": casio.TAGS,
        "sony": sony.TAGS,
        "fujifilm": fujifilm.TAGS,
        "apple": apple.TAGS,
        "dji": dji.TAGS,
        "canon": canon.TAGS,
        "canon_offset_tags": canon.OFFSET_TAGS,
        "canon_camera_info": canon.CAMERA_INFO_MODEL_MAP,
        "canon_camera_info_name": canon.CAMERA_INFO_TAG_NAME,
        "re_search": re.search,
        "own_functions": list(set(_functions(_TAG_TABLES))),
    }
).read


def _is_plain(fh: Any) -> bool:
    kind = type(fh)
    if kind in (io.BufferedReader, io.BufferedRandom):
        return type(fh.raw) is io.FileIO
    return kind in (io.BytesIO, io.FileIO)


def _plain_file(fh: Any) -> Any:
    """Unwrap temporary files; return None for a file that Rust can't read exactly."""
    if _is_plain(fh):
        return fh
    for name, attribute in (("SpooledTemporaryFile", "_file"), ("_TemporaryFileWrapper", "file")):
        if type(fh).__name__ == name and type(fh).__module__ == "tempfile":
            fh = getattr(fh, attribute)
    return fh if _is_plain(fh) else None


def _log_warnings(warnings: list[tuple]) -> None:
    for message, *args in warnings:
        if message == "<missing>":
            logger.warning(ExifNotFound(*args))
        else:
            logger.warning(message, *args)


def _read_in_rust(fh: Any, *options: Any) -> Optional[tuple[Optional[dict[str, Any]]]]:
    """Return a 1-tuple with the tags, or None when the original's code has to run."""
    if logger.isEnabledFor(logging.DEBUG):
        return None
    fh = _plain_file(fh)
    if fh is None:
        return None
    result = _read(fh, *options)
    if result is None:
        return None
    tags, warnings = result
    if warnings:
        _log_warnings(warnings)
    return (tags,)


def process_file(
    fh: BinaryIO,
    stop_tag: str = DEFAULT_STOP_TAG,
    details=True,
    strict=False,
    debug=False,
    truncate_tags=True,
    auto_seek=True,
    extract_thumbnail=True,
    builtin_types=False,
) -> dict[str, Any]:
    """
    Process an image file to extract EXIF metadata.

    This is the function that has to deal with all the arbitrary nasty bits
    of the EXIF standard.

    :param fh: the file to process, must be opened in binary mode.
    :param stop_tag: Stop processing when the given tag is retrieved.
    :param details: If `True`, process MakerNotes.
    :param strict: If `True`, raise exceptions on errors.
    :param debug: Output debug information.
    :param truncate_tags: If `True`, truncate the `printable` tag output.
        There is no effect on tag `values`.
    :param auto_seek: If `True`, automatically `seek` to the start of the file.
    :param extract_thumbnail: If `True`, extract the JPEG thumbnail.
        The thumbnail is not always present in the EXIF metadata.
    :param builtin_types: If `True`, convert tags to standard Python types.

    :returns: A `dict` containing the EXIF metadata.
        The keys are a string in the format `"IFD_NAME TAG_NAME"`.
        If `builtin_types` is `False`, the value will be a `IfdTag` class, or bytes.
        IF `builtin_types` is `True`, the value will be a standard Python type.
    """

    xmp = debug and details
    result = _read_in_rust(
        fh, stop_tag, details, strict, truncate_tags, auto_seek, extract_thumbnail, builtin_types and not xmp
    )
    if result is None:
        return original.process_file(
            fh,
            stop_tag,
            details,
            strict,
            debug,
            truncate_tags,
            auto_seek,
            extract_thumbnail,
            builtin_types,
        )
    (tags,) = result
    if tags is None:
        return {}
    if xmp:
        hdr = ExifHeader(fh, "", 0, 0, strict, debug, details, truncate_tags)
        hdr.tags = tags
        original.extract_xmp_data(hdr, fh)
        if builtin_types:
            return convert_types(tags)
    return tags
