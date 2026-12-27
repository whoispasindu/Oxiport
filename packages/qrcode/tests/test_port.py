"""Rules of the port, and bugs that were found while it was written."""

from __future__ import annotations

import contextlib
import copy
import pickle
import sys
import typing

import pytest
from PIL import Image, ImageDraw

import oxiport_qrcode as qrcode
from oxiport_qrcode import _core, _draw, _fast, _guard, constants, main, util
from oxiport_qrcode.console_scripts import get_factory
from oxiport_qrcode.image import styledpil, svg
from oxiport_qrcode.image.pil import PilImage
from oxiport_qrcode.image.styles import colormasks
from oxiport_qrcode.image.styles.moduledrawers import pil as drawers

URL = "https://example.com/some/long/path?with=query&and=more"


@pytest.fixture
def calls(monkeypatch):
    """The answers of the Rust code, by function."""
    answers = []

    class Counting:
        def __getattr__(self, name):
            def call(*args):
                answer = getattr(_core, name)(*args)
                answers.append((name, answer is not None))
                return answer

            return call

    monkeypatch.setattr(_fast, "_core", Counting())
    monkeypatch.setattr(_draw, "_core", Counting())
    return answers


def made(cls=qrcode.QRCode, **options):
    qr = cls(**options)
    qr.add_data(URL)
    qr.make()
    return qr


def test_rust_makes_symbols(calls):
    qr = made()
    assert qr.version == 4
    assert calls == [("make", True)]
    qr.get_ascii()
    qr.best_fit()
    assert calls[1:] == [("draw_text", True), ("fit", True)]


@pytest.mark.parametrize("factory", [PilImage, styledpil.StyledPilImage, svg.SvgPathImage])
def test_rust_draws_images(calls, factory):
    made().make_image(image_factory=factory)
    assert [answer for _, answer in calls] == [True, True]


def test_rust_colors_images(calls):
    mask = colormasks.RadialGradiantColorMask()
    made().make_image(image_factory=styledpil.StyledPilImage, color_mask=mask)
    assert calls[-1] == ("tint", True)


def test_subclass_that_overrides_nothing_important_is_fast(calls):
    class Mine(qrcode.QRCode):
        def clear(self):
            super().clear()
            self.extra = 1

    assert made(Mine).get_matrix() == made().get_matrix()
    assert calls == [("make", True)] * 2


@pytest.mark.parametrize("name", ["makeImpl", "map_data", "setup_type_info", "best_mask_pattern", "best_fit"])
def test_overridden_methods_run(name):
    seen = []

    def method(self, *args, **kwargs):
        seen.append(name)
        return getattr(super(Mine, self), name)(*args, **kwargs)

    Mine = type("Mine", (qrcode.QRCode,), {name: method})
    assert made(Mine).get_matrix() == made().get_matrix()
    assert seen


def test_replaced_method_of_an_object_runs():
    qr = qrcode.QRCode()
    seen = []
    original = qr.map_data
    qr.map_data = lambda *args: (seen.append(args), original(*args))
    qr.add_data(URL)
    qr.make()
    assert len(seen) == 9


def test_replaced_function_runs(monkeypatch):
    before = made().modules
    monkeypatch.setattr(util, "lost_point", lambda modules: 0)
    assert made().modules == made(mask_pattern=0).modules != before


def test_new_name_that_hides_a_built_in_is_used(monkeypatch):
    before = made(mask_pattern=0).modules
    monkeypatch.setattr(main, "range", lambda *numbers: list(range(*numbers))[:10], raising=False)
    with contextlib.suppress(IndexError):
        assert made(mask_pattern=0).modules != before


def test_changed_table_is_used(monkeypatch):
    before = made().modules
    monkeypatch.setattr(main, "precomputed_qr_blanks", {})
    util.PATTERN_POSITION_TABLE[3][1] = 24
    try:
        assert made().modules != before
    finally:
        util.PATTERN_POSITION_TABLE[3][1] = 26


def test_changed_blank_is_used(monkeypatch):
    before = made().modules
    blank = copy.deepcopy(main.precomputed_qr_blanks[4])
    blank[0][0] = False
    monkeypatch.setitem(main.precomputed_qr_blanks, 4, blank)
    after = made().modules
    assert after[0][0] is False
    assert after[1:] == before[1:]


def test_blanks_are_stored(monkeypatch):
    monkeypatch.setattr(main, "precomputed_qr_blanks", {})
    qr = made(version=8)
    ((version, blank),) = main.precomputed_qr_blanks.items()
    assert version == 8
    assert {cell for row in blank for cell in row} == {True, False, None}
    assert len(blank) == qr.modules_count == 49


def test_modules_are_new_lists_of_bools():
    first, second = made(), made()
    assert first.modules == second.modules
    assert first.modules[0] is not second.modules[0]
    assert {type(cell) for row in first.modules for cell in row} == {bool}
    assert {type(byte) for byte in first.data_cache} == {int}


def test_kept_data_is_used_again():
    qr = made(version=4)
    cache = qr.data_cache
    qr.make()
    assert qr.data_cache is cache
    qr.data_cache = [0] * len(cache)
    before = qr.modules
    qr.make()
    assert qr.data_cache == [0] * len(cache)
    assert qr.modules != before


def test_data_with_a_wrong_length():
    class Long(list):
        def __len__(self):
            return 2**62

    qr = qrcode.QRCode(version=1)
    qr.add_data("x")
    qr.make()
    before = qr.modules
    qr.data_cache = Long(qr.data_cache)
    qr.make(fit=False)
    assert qr.modules == before


def test_too_much_data():
    qr = qrcode.QRCode()
    qr.add_data("x" * 3000)
    with pytest.raises(qrcode.main.exceptions.DataOverflowError, match="Data too large for a QR code"):
        qr.make()
    assert qr.data_cache is None


def test_python_draws_rectangles_that_end_before_they_start(calls):
    drawer = drawers.GappedSquareModuleDrawer(0.3)
    with contextlib.suppress(ValueError):
        made(box_size=2).make_image(image_factory=styledpil.StyledPilImage, module_drawer=drawer)
    assert calls[-1] == ("stamp", False)


@pytest.mark.parametrize("ratio", [float("nan"), 1e19, -1e19])
def test_python_draws_strange_rectangles(calls, ratio):
    drawer = drawers.GappedSquareModuleDrawer(ratio)
    with contextlib.suppress(ValueError, OverflowError):
        made(box_size=3).make_image(image_factory=styledpil.StyledPilImage, module_drawer=drawer)
    assert calls[-1] == ("stamp", False)


def test_only_the_counted_modules_are_drawn():
    qr = made()
    whole = qr.make_image()
    qr.modules_count = 17
    part = qr.make_image()
    size = 17 * qr.box_size
    place = (40, 40, 40 + size, 40 + size)
    assert part.crop(place).tobytes() == whole.crop(place).tobytes()
    assert part.size == (size + 80, size + 80)


def test_huge_boxes_on_a_small_image():
    class Small(PilImage):
        def new_image(self, **kwargs):
            self.pixel_size = 100
            image = super().new_image(**kwargs)
            self.pixel_size = (self.width + self.border * 2) * self.box_size
            return image

    assert made(box_size=4_194_304).make_image(image_factory=Small).size == (100, 100)


def test_far_too_many_rows():
    qr = made()
    text = qr.get_ascii()
    qr.modules = qr.modules + [[]] * 10**6
    assert qr.get_ascii() == text


@pytest.mark.parametrize(
    "call",
    [
        lambda dark: _core.stamp(dark, b"", 0, 4, 10, (b"", 0.0), (b"", 0.0)),
        lambda dark: _core.tint(b"abc", 4, 2**62, (0, 0, 0), (1, 1, 1), b"x"),
        lambda dark: _core.coverage(dark, 33, 0, 2**29, 33 * 2**29),
        lambda dark: _core.draw_text([None] * 10**6, 21, 4, False, False),
    ],
)
def test_impossible_arguments(call):
    assert call(made().modules) is None


def test_own_pen():
    class Mixed(PilImage):
        def new_image(self, **kwargs):
            image = Image.new("RGB", (self.pixel_size, self.pixel_size), "white")
            self._idr = ImageDraw.Draw(image, "RGBA")
            self.fill_color = (255, 0, 0, 128)
            return image

    assert made().make_image(image_factory=Mixed).getpixel((45, 45)) == (255, 127, 127)


@pytest.mark.parametrize("factory", [PilImage, styledpil.StyledPilImage])
def test_replaced_method_of_pillow_runs(monkeypatch, factory):
    seen, rectangle = [], ImageDraw.ImageDraw.rectangle
    before = made().make_image(image_factory=factory).tobytes()
    monkeypatch.setattr(
        ImageDraw.ImageDraw, "rectangle", lambda *args, **options: seen.append(rectangle(*args, **options))
    )
    assert made().make_image(image_factory=factory).tobytes() == before
    assert seen


def test_unused_margin():
    drawer = drawers.SquareModuleDrawer()
    drawer.delta = 3
    draw = made().make_image
    before = draw(image_factory=styledpil.StyledPilImage).tobytes()
    assert draw(image_factory=styledpil.StyledPilImage, module_drawer=drawer).tobytes() == before


def test_replaced_method_of_data_runs():
    data = util.QRData("some text")
    data.write = lambda buffer: buffer.put(0, 24)
    qr = qrcode.QRCode()
    qr.add_data(data)
    qr.make()
    plain = qrcode.QRCode()
    plain.add_data("some text")
    assert qr.modules != plain.get_matrix()
    assert qr.data_cache[1:5] != plain.data_cache[1:5]


def test_own_store_of_blanks(monkeypatch):
    class Forgetful(dict):
        def __setitem__(self, key, value):
            pass

    before = made().modules
    monkeypatch.setattr(main, "precomputed_qr_blanks", Forgetful())
    assert made().modules == before
    assert not main.precomputed_qr_blanks


def test_logo_with_transparency():
    logo = Image.new("RGBA", (30, 20), (200, 0, 0, 100))
    image = made(error_correction=constants.ERROR_CORRECT_H).make_image(
        image_factory=styledpil.StyledPilImage,
        embedded_image=logo,
        color_mask=colormasks.HorizontalGradiantColorMask(),
    )
    assert image.mode == "RGBA"
    assert image.getpixel((0, 0)) == (255, 255, 255, 255)


def test_style_of_a_subclass():
    class Red(svg.SvgPathImage):
        background = "yellow"
        QR_PATH_STYLE = {"fill": "red"}

    text = made().make_image(image_factory=Red).to_string()
    assert b'fill="red"' in text
    assert b'fill="yellow"' in text


def test_objects_have_no_new_attributes():
    assert list(vars(made())) == [
        *["_requested_version", "_version", "error_correction", "box_size", "border", "_mask_pattern"],
        *["image_factory", "modules", "modules_count", "data_cache", "data_list"],
    ]


def test_pickling():
    qr = made()
    again = pickle.loads(pickle.dumps(qr))
    assert again.get_matrix() == qr.get_matrix()
    assert copy.deepcopy(qr).get_ascii() == qr.get_ascii()


def test_factory_with_the_name_of_the_original():
    assert get_factory("qrcode.image.svg.SvgImage") is svg.SvgImage


def look_at_types() -> None:
    """Read hints and docstrings as tools do, for which Python adds names to modules and classes."""
    for name, module in list(sys.modules.items()):
        if name.partition(".")[0] == "oxiport_qrcode":
            for value in (module, *vars(module).values()):
                if value is module or isinstance(value, type):
                    with contextlib.suppress(Exception):
                        typing.get_type_hints(value)
                    getattr(value, "__doc__", None)


def slow_check(*arguments: object) -> bool:
    raise AssertionError("checked again")


def test_looking_at_types_is_no_change(monkeypatch):
    look_at_types()
    assert _guard.is_unchanged(*_guard._known)
    assert _guard._sizes == {name: len(module) for name, (module, _) in _guard._known.items()}
    monkeypatch.setattr(_guard, "_is_same", slow_check)
    assert _guard.is_unchanged(*_guard._known)
    monkeypatch.setattr(main, "len", lambda value: 0, raising=False)
    assert not _guard.is_unchanged("main")
