"""Rust-powered drop-in replacement for ExifRead."""

import io
import logging
import re
import sys
from typing import Any, BinaryIO, Dict, Optional  # noqa: UP035

try:
    from oxiport_exifread import _core

    if not _core.is_home():
        from oxiport_exifread import _plain as _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    from oxiport_exifread import _plain as _core

from oxiport_exifread import _live
from oxiport_exifread.core.exceptions import ExifNotFound, InvalidExif
from oxiport_exifread.core.exif_header import ExifHeader
from oxiport_exifread.core.find_exif import determine_type, get_endian_str
from oxiport_exifread.core.ifd_tag import IfdTag
from oxiport_exifread.core.xmp import find_xmp_data
from oxiport_exifread.exif_log import get_logger
from oxiport_exifread.serialize import convert_types
from oxiport_exifread.tags import DEFAULT_STOP_TAG, IGNORE_TAGS
from oxiport_exifread.tags.exif import EXIF_TAGS
from oxiport_exifread.tags.fields import FIELD_DEFINITIONS, FieldType
from oxiport_exifread.tags.makernote import apple, canon, casio, dji, fujifilm, nikon, olympus, sony
from oxiport_exifread.tags.str_utils import make_string, make_string_uc
from oxiport_exifread.utils import Ratio

__version__ = __upstream_version__ = "3.5.1"
__oxiport_version__ = _core.__version__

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

_read = _core.Reader(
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
    if _live.is_changed() or logger.isEnabledFor(logging.DEBUG):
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


def _extract_xmp_data(hdr: ExifHeader, fh: BinaryIO):
    # Easy we already have them
    xmp_tag = hdr.tags.get("Image ApplicationNotes")
    if xmp_tag:
        logger.debug("XMP present in Exif")
        xmp_bytes = bytes(xmp_tag.values)
    # We need to look in the entire file for the XML
    else:
        xmp_bytes = find_xmp_data(fh)
    if xmp_bytes:
        hdr.parse_xmp(xmp_bytes)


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
) -> Dict[str, Any]:  # noqa: UP006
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
    if result is not None:
        (tags,) = result
        if tags is None:
            return {}
        if xmp:
            hdr = ExifHeader(fh, "", 0, 0, strict, debug, details, truncate_tags)
            hdr.tags = tags
            _extract_xmp_data(hdr, fh)
            if builtin_types:
                return convert_types(tags)
        return tags

    if auto_seek:
        fh.seek(0)

    try:
        offset, endian_bytes, fake_exif = determine_type(fh)
    except ExifNotFound as err:
        logger.warning(err)
        return {}
    except InvalidExif as err:
        logger.debug(err)
        return {}

    endian_str, endian_type = get_endian_str(endian_bytes)
    # deal with the EXIF info we found
    logger.debug("Endian format is %s (%s)", endian_str, endian_type)

    hdr = ExifHeader(fh, endian_str, offset, fake_exif, strict, debug, details, truncate_tags)
    thumb_ifd = 0
    for ctr, ifd in enumerate(hdr.list_ifd()):
        if ctr == 0:
            ifd_name = "Image"
        elif ctr == 1:
            ifd_name = "Thumbnail"
            thumb_ifd = ifd
        else:
            ifd_name = f"IFD {ctr}"
        logger.debug("IFD %d (%s) at offset %s:", ctr, ifd_name, ifd)
        hdr.dump_ifd(ifd=ifd, ifd_name=ifd_name, stop_tag=stop_tag)
    # EXIF IFD
    exif_off = hdr.tags.get("Image ExifOffset")
    if exif_off:
        logger.debug("Exif SubIFD at offset %s:", exif_off.values[0])
        hdr.dump_ifd(ifd=exif_off.values[0], ifd_name="EXIF", stop_tag=stop_tag)

    # EXIF SubIFD
    sub_ifds = hdr.tags.get("Image SubIFDs")
    if details and sub_ifds:
        for subifd_id, subifd_offset in enumerate(sub_ifds.values):
            logger.debug("Exif SubIFD%d at offset %d:", subifd_id, subifd_offset)
            hdr.dump_ifd(ifd=subifd_offset, ifd_name=f"EXIF SubIFD{subifd_id}", stop_tag=stop_tag)

    # deal with MakerNote contained in EXIF IFD
    # (Some apps use MakerNote tags but do not use a format for which we
    # have a description, do not process these).
    if details and "EXIF MakerNote" in hdr.tags and "Image Make" in hdr.tags:
        try:
            hdr.decode_maker_note()
        except ValueError as err:
            if not strict:
                logger.debug("Failed to decode EXIF MakerNote: %s", str(err))
            else:
                raise err

    # extract thumbnails
    if thumb_ifd and extract_thumbnail:
        hdr.extract_tiff_thumbnail(thumb_ifd)
        hdr.extract_jpeg_thumbnail()

    # parse XMP tags (experimental)
    if debug and details:
        _extract_xmp_data(hdr=hdr, fh=fh)

    if builtin_types:
        return convert_types(hdr.tags)

    return hdr.tags


_live.watch_modules(*(name for name in sys.modules if name.startswith(__name__) and "._" not in name))
_live.watch_contents(vars(ExifHeader), vars(IfdTag), vars(Ratio), FIELD_DEFINITIONS)
