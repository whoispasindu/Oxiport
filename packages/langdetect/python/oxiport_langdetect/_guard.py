"""Notices when a program has changed something that the Rust code repeats."""

from __future__ import annotations

import builtins
import copyreg
import io
import os
import random
from os import path

from . import detector, detector_factory
from .utils import lang_profile, ngram, unicode_block

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

_CLASSES = (detector.Detector, ngram.NGram, lang_profile.LangProfile, random.Random)
for _cls in _CLASSES:
    copyreg._slotnames(_cls)

_DETECTOR, _NGRAM, _PROFILE, _RANDOM = [dict(vars(cls)) for cls in _CLASSES]
_VIETNAMESE = list(ngram.NGram.NORMALIZED_VI_CHARS)
_BLOCKS = list(unicode_block._unicode_blocks)
_BLOCK_COUNT = unicode_block.NUM_BLOCKS
_UNICODE_BLOCK = unicode_block.unicode_block
_NGRAM_CLASS = ngram.NGram
_RANDOM_CLASS = random.Random
_ADD_PROFILE = detector_factory.DetectorFactory.add_profile
_JSON = detector_factory.json
_LOADERS = _JSON.load, _JSON.loads
_ANNOTATIONS = frozenset(("__annotations__", "__annotate__", "__annotate_func__", "__annotations_cache__"))
_OPEN = io.open
_DETECTOR_NAMES = frozenset(
    (
        "_words",
        "_random",
        "langlist",
        "seed",
        "text",
        "langprob",
        "alpha",
        "n_trial",
        "max_text_length",
        "prior_map",
        "verbose",
    )
)


def _is_same(cls: type, saved: dict[str, Any]) -> bool:
    """Whether a class is as it was. Asking for its annotations may add something to it."""
    found = vars(cls)
    if found == saved:
        return True
    return {key: found[key] for key in found.keys() - _ANNOTATIONS} == {
        key: saved[key] for key in saved.keys() - _ANNOTATIONS
    }


def is_random_unchanged() -> bool:
    """Whether detectors still make the original generator of random numbers."""
    return detector.random is random and random.Random is _RANDOM_CLASS and _is_same(_RANDOM_CLASS, _RANDOM)


def is_plain_random(value: Any) -> bool:
    """Whether this is a generator of numbers with nothing of its own added."""
    return type(value) is _RANDOM_CLASS and value.__dict__.keys() == {"gauss_next"}


def is_text_unchanged() -> bool:
    """Whether text is still cleaned and split the way the Rust code does it."""
    return (
        _is_same(detector.Detector, _DETECTOR)
        and _is_same(_NGRAM_CLASS, _NGRAM)
        and type(_NGRAM_CLASS.N_GRAM) is int
        and _NGRAM_CLASS.NORMALIZED_VI_CHARS == _VIETNAMESE
        and detector.NGram is _NGRAM_CLASS
        and detector.unicode_block is _UNICODE_BLOCK
        and ngram.unicode_block is _UNICODE_BLOCK
        and unicode_block.NUM_BLOCKS == _BLOCK_COUNT
        and unicode_block._unicode_blocks == _BLOCKS
    )


def is_plain_detector(instance: Any) -> bool:
    """Whether this is a detector with nothing of its own added."""
    return type(instance) is detector.Detector and instance.__dict__.keys() == _DETECTOR_NAMES


def is_loading_unchanged(factory: Any) -> bool:
    """Whether the Rust code may fill this factory, which must be new."""
    state = factory.__dict__.get("_words")
    return (
        type(factory) is detector_factory.DetectorFactory
        and factory.__dict__.keys() <= {"_words", "langlist", "seed"}
        and factory.__dict__.get("langlist") == []
        and type(factory.langlist) is list
        and state is not None
        and state.model is None
        and not state.has_table
        and type(factory).add_profile is _ADD_PROFILE
        and detector_factory.LangProfile is lang_profile.LangProfile
        and _is_same(lang_profile.LangProfile, _PROFILE)
        and detector_factory.json is _JSON
        and (_JSON.load, _JSON.loads) == _LOADERS
        and detector_factory.os is os
        and detector_factory.path is path
        and "open" not in vars(detector_factory)
        and builtins.open is _OPEN
        and io.open is _OPEN
    )
