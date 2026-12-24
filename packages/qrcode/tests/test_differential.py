"""Compares the port with the original on random symbols and images."""

from __future__ import annotations

import importlib
import random
import warnings
from decimal import Decimal
from types import SimpleNamespace
from typing import Any

import pytest

ALPHABETS = ["0123456789", "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:", "abcXYZ01,;&=?#/", "αβ日本😀é\n\0", "0"]
MODULES = {
    "main": "main",
    "util": "util",
    "pil": "image.pil",
    "styled": "image.styledpil",
    "svg": "image.svg",
    "masks": "image.styles.colormasks",
    "stamps": "image.styles.moduledrawers.pil",
    "shapes": "image.styles.moduledrawers.svg",
}
STAMPS = ["Square", "GappedSquare", "Circle", "GappedCircle", "Rounded"]
GRADIENTS = ["Radial", "Square", "Horizontal", "Vertical"]
COLORS = ["black", "white", "red", "#11223344", "Transparent", (1, 2, 3), (1, 2, 3, 100), None, "nocolor", "BLACK"]


def load(name: str) -> SimpleNamespace:
    pytest.importorskip("qrcode")
    return SimpleNamespace(**{key: importlib.import_module(f"{name}.{path}") for key, path in MODULES.items()})


@pytest.fixture(scope="module")
def libraries() -> list[SimpleNamespace]:
    return [load("qrcode"), load("oxiport_qrcode")]


def random_text(rng: random.Random) -> str:
    size = rng.choice([0, 1, 2, 3, 7, 19, 20, 21, 40, 90, 300])
    parts = rng.randrange(1, 4)
    return "".join("".join(rng.choices(rng.choice(ALPHABETS), k=size // parts + 1)) for _ in range(parts))[:size]


def random_options(rng: random.Random) -> dict[str, Any]:
    options: dict[str, Any] = {"error_correction": rng.randrange(4), "border": rng.choice([0, 1, 4])}
    if rng.random() < 0.4:
        options["version"] = rng.choice([1, 2, 6, 7, 9, 10, 14, 27, 40, 41])
    if rng.random() < 0.4:
        options["mask_pattern"] = rng.randrange(9)
    return options


def described(value: Any) -> Any:
    if hasattr(value, "to_string"):
        return type(value).__name__, value.to_string()
    if hasattr(value, "tobytes"):
        return type(value).__name__, value.mode, value.size, value.tobytes()
    return value


def attempt(function: Any, *args: Any) -> Any:
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            return described(function(*args))
        except Exception as error:
            return type(error).__name__, str(error)


def state(qr: Any) -> dict[str, Any]:
    return vars(qr) | {"data_list": [(piece.mode, piece.data) for piece in qr.data_list]}


def random_step(rng: random.Random) -> Any:
    text, size, fit = random_text(rng), rng.choice([0, 1, 4, 20]), rng.random() < 0.7
    value, start = rng.choice([None, 1, 5, 10, 27]), rng.choice([None, 1, 9, 10, 41])
    tty, invert = rng.random() < 0.3, rng.random() < 0.5
    return rng.choice(
        [
            lambda qr: qr.add_data(text, optimize=size),
            lambda qr: qr.add_data(text.encode()),
            lambda qr: qr.make(fit=fit),
            lambda qr: qr.get_matrix(),
            lambda qr: qr.get_ascii(tty, invert),
            lambda qr: qr.best_fit(start),
            lambda qr: setattr(qr, "version", value),
            lambda qr: qr.clear(),
            lambda qr: qr.version,
        ]
    )


@pytest.mark.parametrize("seed", range(150))
def test_symbols(libraries, seed):
    rng = random.Random(seed)
    options, steps = random_options(rng), [random_step(rng) for _ in range(5)]
    results = [attempt(lambda library: library.main.QRCode(**options) and None, library) for library in libraries]
    assert results[0] == results[1]
    if results[0] is not None:
        return
    ours, theirs = (library.main.QRCode(**options) for library in reversed(libraries))
    for step in steps:
        assert attempt(step, ours) == attempt(step, theirs)
        assert state(ours) == state(theirs)


def random_image(rng: random.Random) -> Any:
    def color() -> tuple[int, ...]:
        return tuple(rng.choice([0, 255, rng.randrange(256)]) for _ in range(rng.choice([3, 3, 4])))

    kind = rng.choice(["pil", "styled", "styled", "svg"])
    if kind == "pil":
        colors = dict(fill_color=rng.choice(COLORS), back_color=rng.choice(COLORS))
        return lambda library: (library.pil.PilImage, colors)
    if kind == "svg":
        factory = rng.choice(["SvgFragmentImage", "SvgImage", "SvgPathImage", "SvgPathFillImage"])
        shapes = rng.choices(["SvgSquareDrawer", "SvgCircleDrawer"], k=2)
        ratio = rng.choice([Decimal(1), Decimal("0.8"), Decimal(1) / 3])
        if "Path" in factory:
            shapes = [name.replace("Svg", "SvgPath") for name in shapes]
        return lambda library: (
            getattr(library.svg, factory),
            {
                name: getattr(library.shapes, shape)(size_ratio=ratio)
                for name, shape in zip(["module_drawer", "eye_drawer"], shapes, strict=True)
            },
        )
    names = [f"{name}ModuleDrawer" for name in STAMPS] + ["VerticalBarsDrawer", "HorizontalBarsDrawer"]
    body, eyes, gradient = rng.choice(names), rng.choice(names), rng.choice(GRADIENTS)
    colors = color(), color(), color()
    return lambda library: (
        library.styled.StyledPilImage,
        {
            "module_drawer": getattr(library.stamps, body)(),
            "eye_drawer": getattr(library.stamps, eyes)(),
            "color_mask": getattr(library.masks, f"{gradient}GradiantColorMask")(*colors),
        },
    )


@pytest.mark.parametrize("seed", range(120))
def test_images(libraries, seed):
    rng = random.Random(seed)
    text, choose = random_text(rng)[:60], random_image(rng)
    size, border = rng.choice([1, 2, 3, 5, 10]), rng.choice([0, 1, 4])

    def draw(library: SimpleNamespace) -> Any:
        qr = library.main.QRCode(box_size=size, border=border)
        qr.add_data(text)
        factory, options = choose(library)
        return qr.make_image(image_factory=factory, **options)

    theirs, ours = (attempt(draw, library) for library in libraries)
    assert ours == theirs


@pytest.mark.parametrize("version", range(1, 41))
def test_every_version(libraries, version):
    for level in range(4):
        theirs, ours = (library.main.QRCode(version=version, error_correction=level) for library in libraries)
        for qr in (theirs, ours):
            qr.add_data(f"version {version}")
            qr.mask_pattern = version % 8 if version > 12 else None
            qr.make()
        assert ours.modules == theirs.modules
        assert ours.data_cache == theirs.data_cache
