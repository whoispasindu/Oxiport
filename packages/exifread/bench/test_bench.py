"""Benchmarks of the port against the original on the original's own test photos."""

from __future__ import annotations

import contextlib
import io
import logging
from pathlib import Path

import pytest

import oxiport_exifread

original = pytest.importorskip("exifread")

MODULES = {"original": original, "port": oxiport_exifread}
PHOTOS = Path(__file__).resolve().parent.parent / "tests" / "upstream" / "resources"
NAMES = [
    "jpg/Sony_alpha_a58.JPG",
    "raw/sony_alpha_a7iii_raw_image.ARW",
    "jpg/Konica_Minolta_DiMAGE_Z3.jpg",
    "jpg/Nikon_D70.jpg",
    "heic/mobile/iphone_13_pro_max.heic",
    "jpg/Canon_40D.jpg",
    "jpg/Pentax_K10D.jpg",
    "jpg/orientation/landscape_1.jpg",
    "jpg/xmp/no_exif.jpg",
]

pytestmark = pytest.mark.skipif(not PHOTOS.is_dir(), reason="the original's test photos are not here")


@pytest.fixture(params=MODULES)
def library(request):
    return MODULES[request.param]


@pytest.fixture(autouse=True)
def quiet_log():
    logger = logging.getLogger("exifread")
    logger.setLevel(logging.ERROR)
    yield
    logger.setLevel(logging.NOTSET)


@pytest.mark.parametrize("name", NAMES)
def test_photo(benchmark, library, name):
    benchmark.group = name
    with open(PHOTOS / name, "rb") as fh:
        benchmark.extra_info["tags"] = len(library.process_file(fh))
        rounds = 10 if "Sony_alpha" in name else 200
        benchmark.pedantic(library.process_file, args=(fh,), rounds=rounds, warmup_rounds=2)


@pytest.mark.parametrize("options", [{"builtin_types": True}, {"details": False}], ids=str)
def test_options(benchmark, library, options):
    benchmark.group = f"Pentax_K10D.jpg {options}"
    with open(PHOTOS / "jpg/Pentax_K10D.jpg", "rb") as fh:
        benchmark.pedantic(library.process_file, args=(fh,), kwargs=options, rounds=200, warmup_rounds=2)


def test_original_code_path(benchmark, library):
    """A file object of an unknown class always runs the original's code."""
    benchmark.group = "Pentax_K10D.jpg in a custom file class"

    class CustomFile(io.BytesIO):
        pass

    fh = CustomFile((PHOTOS / "jpg/Pentax_K10D.jpg").read_bytes())
    benchmark.pedantic(library.process_file, args=(fh,), rounds=200, warmup_rounds=2)


@pytest.mark.parametrize("source", ["opened files", "memory"])
def test_every_photo(benchmark, library, source):
    """Read all the sample photos, skipping the ones the original raises an error for."""
    benchmark.group = f"every photo from {source}"
    paths = [p for p in sorted(PHOTOS.rglob("*")) if p.suffix not in {".rst", ".txt", ""}]
    with contextlib.ExitStack() as stack:
        if source == "memory":
            files = [io.BytesIO(p.read_bytes()) for p in paths]
        else:
            files = [stack.enter_context(open(p, "rb")) for p in paths]

        def read_all():
            for fh in files:
                try:
                    library.process_file(fh)
                except Exception:
                    continue

        benchmark.extra_info["photos"] = len(files)
        benchmark.pedantic(read_all, rounds=3 if library is original else 20, warmup_rounds=0)
