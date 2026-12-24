"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import importlib
import subprocess
import sys

import pytest

URL = "https://example.com/some/long/path?with=query&and=more"
STYLES = "image.styles"
DRAWERS = ["SquareModuleDrawer", "GappedSquareModuleDrawer", "CircleModuleDrawer", "RoundedModuleDrawer"]
MASKS = ["RadialGradiantColorMask", "SquareGradiantColorMask", "HorizontalGradiantColorMask"]


@pytest.fixture(params=["qrcode", "oxiport_qrcode"], ids=["original", "port"])
def library(request):
    pytest.importorskip("qrcode")
    return lambda name="": importlib.import_module(f"{request.param}.{name}".rstrip("."))


def symbol(library, text=URL, cls=None):
    qr = (cls or library().QRCode)()
    qr.add_data(text)
    qr.make()
    return qr


@pytest.mark.parametrize("text", [URL, "x" * 1500], ids=["link", "1500 letters"])
def test_matrix(benchmark, library, text):
    benchmark(lambda: symbol(library, text).get_matrix())


def test_make(benchmark, library):
    benchmark(library().make, URL)


def test_make_and_save_png(benchmark, library, tmp_path):
    benchmark(lambda: library().make(URL).save(tmp_path / "code.png"))


def test_pure_png(benchmark, library, tmp_path):
    factory = library("image.pure").PyPNGImage
    benchmark(lambda: library().make(URL, image_factory=factory).save(tmp_path / "code.png"))


def test_ascii(benchmark, library):
    benchmark(lambda: symbol(library).get_ascii())


@pytest.mark.parametrize("factory", ["SvgPathImage", "SvgImage"])
def test_svg(benchmark, library, factory):
    cls = getattr(library("image.svg"), factory)
    benchmark(lambda: library().make(URL, image_factory=cls).to_string())


@pytest.mark.parametrize("drawer", DRAWERS)
def test_shapes(benchmark, library, drawer):
    qr, factory = symbol(library), library("image.styledpil").StyledPilImage
    cls = getattr(library(f"{STYLES}.moduledrawers.pil"), drawer)
    benchmark(lambda: qr.make_image(image_factory=factory, module_drawer=cls()))


@pytest.mark.parametrize("mask", MASKS)
def test_gradients(benchmark, library, mask):
    qr, factory = symbol(library), library("image.styledpil").StyledPilImage
    cls = getattr(library(f"{STYLES}.colormasks"), mask)
    benchmark(lambda: qr.make_image(image_factory=factory, color_mask=cls()))


def test_subclass(benchmark, library):
    base = library().QRCode
    cls = type("Mine", (base,), {"map_data": lambda self, *args: base.map_data(self, *args)})
    benchmark(lambda: symbol(library, cls=cls).get_matrix())


def test_import(benchmark, library):
    command = [sys.executable, "-c", f"import {library().__name__}"]
    benchmark(subprocess.run, command, check=True)
