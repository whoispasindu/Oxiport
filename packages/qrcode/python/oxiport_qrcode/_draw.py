"""Draws images with the Rust code, unless the program changed the library: then the original Python code runs."""

from __future__ import annotations

import sys

from oxiport_qrcode._fast import HOOKS, IS_HOME, _core
from oxiport_qrcode._guard import is_plain, is_unchanged, stock_name

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable
    from typing import Any

    from oxiport_qrcode.main import QRCode

    Part = tuple[int, int, int, bytes, bytes, int]
    Look = tuple[bytes, float] | list[Part]

_MASK_HOOKS = frozenset(HOOKS - {"__getattr__"})
_PLACE = _MASK_HOOKS | {"needs_context", "needs_drawrect", "drawrect", "pixel_box"}
_CONTEXT = _PLACE | {"drawrect_context", "is_eye"}
_SIZES = frozenset(("border", "box_size", "width", "modules", "_img"))
_NEIGHBORS = HOOKS | {"active_with_neighbors", "is_constrained", "modules", "modules_count"}
_DRAWER = HOOKS | {"drawrect", "needs_neighbors", "coords", "el", "subpath"}
_MASK = HOOKS | {
    "apply_mask",
    "get_fg_pixel",
    "get_bg_pixel",
    "interp_num",
    "interp_color",
    "extrap_num",
    "extrap_color",
}
_NORTH, _WEST, _EAST, _SOUTH, _ALWAYS = 1 << 1, 1 << 3, 1 << 5, 1 << 7, 0
_STYLES = "image.styles.moduledrawers"
_REFUSED = (AttributeError, IndexError, KeyError, TypeError, ValueError, OverflowError)


def _is_plain_image(image: Any) -> bool:
    return type(image) is sys.modules["PIL.Image"].Image


def _is_plain_pen(pen: Any, image: Any) -> bool:
    """Whether an object draws on an image the way that Pillow does it for `ImageDraw.Draw(image)`."""
    drawing = sys.modules["PIL.ImageDraw"].ImageDraw
    return type(pen) is drawing and pen.im is image.im and pen.mode == image.mode and "rectangle" not in vars(pen)


def _is_image_ready(im: Any, methods: frozenset[str], *modules: str) -> bool:
    return is_unchanged("image.base", *modules) and is_plain(im, methods, _SIZES)


def _draw_plain(qr: QRCode, im: Any) -> bool:
    """What `PilImage` does."""
    image, color = im._img, im.fill_color
    if not (_is_plain_image(image) and _is_plain_pen(im._idr, image) and type(color) in (str, tuple, int)):
        return False
    if type(color) is int and image.mode != "1":
        return False
    if not _is_image_ready(im, _PLACE, "image.pil") or im.border < 0:
        return False
    if image.width != image.height:
        return False
    pixels = _core.coverage(qr.modules, qr.modules_count, im.border, im.box_size, image.width)
    if pixels is None:
        return False
    mask = sys.modules["PIL.Image"].frombytes("1", image.size, pixels)
    image.paste(color, (0, 0, *image.size), mask)
    return True


def _picture(im: Any, picture: Any) -> tuple[int, bytes]:
    if picture.mode != im._img.mode:
        raise ValueError(picture.mode)
    return picture.width, picture.tobytes()


def _part(im: Any, place: tuple[int, int], plain: Any, rounded: Any, needed: int) -> Part:
    (width, pixels), (other_width, other_pixels) = _picture(im, plain), _picture(im, rounded)
    if width != other_width:
        raise ValueError(width)
    return (*place, width, pixels, other_pixels, needed)


def _rectangle(im: Any, drawer: Any) -> Look:
    image = im._img
    if not _is_plain_pen(drawer.imgDraw, image):
        raise ValueError("draws on another image")
    color = sys.modules["PIL.Image"].new(image.mode, (1, 1), im.paint_color)
    has_margin = stock_name(type(drawer)) == "GappedSquareModuleDrawer"
    return color.tobytes(), float(drawer.delta if has_margin else 0)


def _circle(im: Any, drawer: Any) -> Look:
    return [_part(im, (0, 0), drawer.circle, drawer.circle, _ALWAYS)]


def _corners(im: Any, drawer: Any) -> Look:
    size, square = drawer.corner_width, drawer.SQUARE
    return [
        _part(im, (0, 0), square, drawer.NW_ROUND, _WEST | _NORTH),
        _part(im, (size, 0), square, drawer.NE_ROUND, _NORTH | _EAST),
        _part(im, (size, size), square, drawer.SE_ROUND, _EAST | _SOUTH),
        _part(im, (0, size), square, drawer.SW_ROUND, _SOUTH | _WEST),
    ]


def _vertical(im: Any, drawer: Any) -> Look:
    lower = (drawer.delta, drawer.half_height)
    return [
        _part(im, (drawer.delta, 0), drawer.SQUARE, drawer.ROUND_TOP, _NORTH),
        _part(im, lower, drawer.SQUARE, drawer.ROUND_BOTTOM, _SOUTH),
    ]


def _horizontal(im: Any, drawer: Any) -> Look:
    right = (drawer.half_width, drawer.delta)
    return [
        _part(im, (0, drawer.delta), drawer.SQUARE, drawer.ROUND_LEFT, _WEST),
        _part(im, right, drawer.SQUARE, drawer.ROUND_RIGHT, _EAST),
    ]


_LOOKS: dict[str, Callable[[Any, Any], Look]] = {
    "SquareModuleDrawer": _rectangle,
    "GappedSquareModuleDrawer": _rectangle,
    "CircleModuleDrawer": _circle,
    "GappedCircleModuleDrawer": _circle,
    "RoundedModuleDrawer": _corners,
    "VerticalBarsDrawer": _vertical,
    "HorizontalBarsDrawer": _horizontal,
}


def _drawer_name(im: Any, drawer: Any) -> str:
    """The class of a drawer that belongs to an image and does what the library does."""
    name = stock_name(type(drawer))
    if name is None or drawer.img is not im or not _DRAWER.isdisjoint(vars(drawer)):
        raise ValueError("another drawer")
    return name


def _look(im: Any, drawer: Any) -> Look:
    return _LOOKS[_drawer_name(im, drawer)](im, drawer)


def _is_context_ready(qr: QRCode, im: Any, *modules: str) -> bool:
    return (
        _is_image_ready(im, _CONTEXT, "main", f"{_STYLES}.base", *modules)
        and is_plain(qr, _NEIGHBORS - {"modules", "modules_count"}, frozenset(("modules", "modules_count")))
        and im.width == qr.modules_count == len(qr.modules)
        and all(len(row) == im.width for row in qr.modules)
    )


def _draw_styled(qr: QRCode, im: Any) -> bool:
    """What `StyledPilImage` does."""
    image = im._img
    if not (_is_plain_image(image) and image.mode in ("RGB", "RGBA")):
        return False
    if not _is_context_ready(qr, im, "image.styledpil", f"{_STYLES}.pil"):
        return False
    looks = _look(im, im.module_drawer), _look(im, im.eye_drawer)
    pixels = _core.stamp(qr.modules, image.tobytes(), len(image.mode), im.border, im.box_size, *looks)
    if pixels is None:
        return False
    image.frombytes(pixels)
    return True


def _coordinates(im: Any, drawer: Any) -> list[Any]:
    """The corners and middles of the cells on the diagonal, which have every row and every column."""
    return [drawer.coords(im.pixel_box(i, i)) for i in range(im.width)]


def _square_path(im: Any, drawer: Any) -> tuple[list[tuple[str, str, str]], list[tuple[str, str, str]]]:
    columns, rows = [], []
    for place in _coordinates(im, drawer):
        x0, y0, x1, y1 = (im.units(each, text=False) for each in place[:4])
        columns.append((f"M{x0},", f"H{x1}V", f"H{x0}z"))
        rows.append((f"{y0}", f"{y1}", ""))
    return columns, rows


def _circle_path(im: Any, drawer: Any) -> tuple[list[tuple[str, str, str]], list[tuple[str, str, str]]]:
    columns, rows = [], []
    radius = im.units(drawer.box_half, text=False)
    for place in _coordinates(im, drawer):
        x0, x1, yh = (im.units(each, text=False) for each in (place.x0, place.x1, place.yh))
        arc = f"A{radius},{radius} 0 0 0 "
        columns.append((f"M{x0},", f"{arc}{x1},", f"{arc}{x0},"))
        rows.append((f"{yh}", f"{yh}", f"{yh}z"))
    return columns, rows


_PATHS = {"SvgPathSquareDrawer": _square_path, "SvgPathCircleDrawer": _circle_path}


def _square_places(im: Any, drawer: Any) -> tuple[tuple[str, ...], list[tuple[str, str]], tuple[str, ...]]:
    places = [(im.units(place.x0), im.units(place.y0)) for place in _coordinates(im, drawer)]
    return ("x", "y", "width", "height"), places, (drawer.unit_size, drawer.unit_size)


def _circle_places(im: Any, drawer: Any) -> tuple[tuple[str, ...], list[tuple[str, str]], tuple[str, ...]]:
    places = [(im.units(place.xh), im.units(place.yh)) for place in _coordinates(im, drawer)]
    return ("cx", "cy", "r"), places, (drawer.radius,)


_ELEMENTS = {"SvgSquareDrawer": _square_places, "SvgCircleDrawer": _circle_places}


def _append_elements(qr: QRCode, im: Any, drawers: tuple[Any, Any], names: tuple[str, str]) -> None:
    plans = [(*_ELEMENTS[name](im, drawer), drawer.tag) for name, drawer in zip(names, drawers, strict=True)]
    found, is_eye = [], im.is_eye
    for i, row in enumerate(qr.modules):
        for j, is_dark in enumerate(row):
            if is_dark:
                keys, places, rest, tag = plans[is_eye(i, j)]
                found.append((tag, dict(zip(keys, (places[j][0], places[i][1], *rest), strict=True))))
    add, parent = sys.modules[type(im).units.__module__].ET.SubElement, im._img
    for tag, attributes in found:
        add(parent, tag, attributes)


def _draw_svg(qr: QRCode, im: Any) -> bool:
    """What `SvgFragmentImage` and the classes that extend it do."""
    if not _is_context_ready(qr, im, "image.svg", f"{_STYLES}.svg") or not is_plain(im, frozenset(("units",))):
        return False
    drawers = im.module_drawer, im.eye_drawer
    names = _drawer_name(im, drawers[0]), _drawer_name(im, drawers[1])
    if names[0] in _ELEMENTS and names[1] in _ELEMENTS:
        _append_elements(qr, im, drawers, names)
        return True
    paths = _core.subpaths(qr.modules, *(_PATHS[name](im, each) for name, each in zip(names, drawers, strict=True)))
    if paths is None:
        return False
    im._subpaths.extend(paths)
    return True


_PAINTERS = {"PilImage": _draw_plain, "StyledPilImage": _draw_styled, "SvgFragmentImage": _draw_svg}


def draw(qr: QRCode, im: Any) -> bool:
    """Draw all dark cells of a symbol, or nothing if the original has to do it."""
    if not IS_HOME:
        return False
    for cls in type(im).__mro__:
        painter = _PAINTERS.get(stock_name(cls) or "")
        if painter is not None:
            try:
                return painter(qr, im)
            except _REFUSED:
                return False
    return False


def tint(mask: Any, image: Any, use_cache: Any) -> bool:
    """Do what `QRColorMask.apply_mask` does, or nothing if the original has to do it."""
    if not IS_HOME or use_cache is not False or not _is_plain_image(image) or image.mode not in ("RGB", "RGBA"):
        return False
    if not is_unchanged("image.styles.colormasks") or not is_plain(mask, _MASK):
        return False
    try:
        pixels = _tinted(mask, image)
    except _REFUSED:
        return False
    if pixels is None:
        return False
    image.frombytes(pixels)
    return True


_GRADIENTS = {
    "RadialGradiantColorMask": ("center_color", "edge_color"),
    "SquareGradiantColorMask": ("center_color", "edge_color"),
    "HorizontalGradiantColorMask": ("left_color", "right_color"),
    "VerticalGradiantColorMask": ("top_color", "bottom_color"),
}


def _tinted(mask: Any, image: Any) -> bytes | None:
    names = (stock_name(cls) for cls in type(mask).__mro__)
    name = next((name for name in names if name in _GRADIENTS or name == "ImageColorMask"), "")
    if name in _GRADIENTS:
        colors = [getattr(mask, each) for each in _GRADIENTS[name]]
        source = (name, *colors)
    else:
        picture, colors = mask.color_img, []
        if not _is_plain_image(picture) or (picture.mode, picture.size) != (image.mode, image.size):
            return None
        source = picture.tobytes()
    if any(type(color) is not tuple for color in (mask.back_color, mask.paint_color, *colors)):
        return None
    return _core.tint(image.tobytes(), len(image.mode), image.width, mask.back_color, mask.paint_color, source)
