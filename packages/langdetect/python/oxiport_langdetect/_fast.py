"""Hands work to the Rust code. Each function returns `False` when the original Python code has to do it."""

from __future__ import annotations

import math
import os
import sys
import threading

from . import _guard, detector, detector_factory
from ._lazy import RandomState
from ._live import _core
from .utils.ngram import NGram

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

_HUGE = 2**62
_EXACT = 2**53
_MOST_TRIALS = 100_000
_WORD_MASK = 2 * sys.maxsize + 1
_LOCK = threading.Lock()

_TABLES = _core and _core.Tables(
    NGram.LATIN1_EXCLUDED,
    NGram.TO_NORMALIZE_VI_CHARS,
    NGram.DMARK_CLASS,
    NGram.NORMALIZED_VI_CHARS,
    sys.version_info >= (3, 12),
    (math.cos, math.sin, math.log, math.sqrt),
)


def new_random(instance: Any) -> None:
    """Give a new detector its generator of random numbers, made only when it is needed."""
    if type(instance) is detector.Detector and _guard.is_random_unchanged():
        instance.__dict__["_random"] = RandomState()
    else:
        instance.random = detector.random.Random()


def append(instance: Any, text: Any) -> bool:
    """`Detector.append`."""
    if not (_core and type(text) is str and _guard.is_plain_detector(instance) and _guard.is_text_unchanged()):
        return False
    limit = instance.max_text_length
    if type(instance.text) is not str or type(limit) is not int or not -_HUGE < limit < _HUGE:
        return False
    instance.text += _core.append(_TABLES, text, limit)
    return True


def _seed_key(seed: Any) -> bytes | None:
    """The bytes that `random.Random.seed` turns into its key, or `None` for a seed that is left to it."""
    kind = type(seed)
    if seed is None:
        return os.urandom(2496)
    if kind is int:
        number = abs(seed)
    elif kind is float and not math.isnan(seed):
        number = hash(seed) & _WORD_MASK
    elif kind is str or kind is bytes:
        from hashlib import sha512

        try:
            data = seed.encode() if kind is str else seed
        except UnicodeEncodeError:
            return None
        number = int.from_bytes(data + sha512(data).digest(), "big")
    else:
        return None
    return number.to_bytes(max(1, (number.bit_length() + 31) // 32) * 4, "little")


def _settings(instance: Any, size: int) -> tuple[Any, ...] | None:
    """The settings of a detector, if all have the usual types."""
    alpha, trials, langlist, prior = instance.alpha, instance.n_trial, instance.langlist, instance.prior_map
    if not (type(alpha) is float or (type(alpha) is int and -_EXACT < alpha < _EXACT)):
        return None
    if type(trials) is not int or trials > _MOST_TRIALS:
        return None
    if type(langlist) is not list or not 0 < len(langlist) <= size:
        return None
    if prior is not None and not (
        type(prior) is list and len(prior) == len(langlist) and all(type(value) is float for value in prior)
    ):
        return None
    return float(alpha), max(trials, 0), len(langlist), prior


def _inputs(instance: Any) -> tuple[Any, ...] | None:
    """The model, the generator and the settings, if the Rust code can detect."""
    if not (_core and _guard.is_plain_detector(instance) and _guard.is_text_unchanged()):
        return None
    words, generator = instance.__dict__["_words"], instance.__dict__["_random"]
    if words.has_table or words.model is None or not _guard.is_random_unchanged():
        return None
    if generator.made and not _guard.is_plain_random(generator.value):
        return None
    if instance.verbose is not False or type(instance.text) is not str:
        return None
    settings = _settings(instance, words.model.size)
    return None if settings is None else (words.model, generator, settings)


def detect(instance: Any) -> bool:
    """`Detector._detect_block`."""
    inputs = _inputs(instance)
    key = None if inputs is None else _seed_key(instance.seed)
    if key is None:
        return False
    model, generator, settings = inputs
    result = _core.detect(_TABLES, model, instance.text, NGram.CJK_MAP, settings, key)
    if result is None:
        return False
    cleaned, probabilities, twister = result
    if cleaned is not None:
        instance.text = cleaned
    if probabilities is None:
        raise detector.LangDetectException(detector.ErrorCode.CantDetectError, "No features in text.")
    instance.langprob = probabilities
    if generator.made:
        generator.value.setstate(twister.state())
    else:
        generator.saved = twister
    return True


def _commit(factory: Any, builder: Any) -> bool:
    """Fill the factory, unless another thread has used it in the meantime."""
    names, model = builder.names(), builder.finish()
    with _LOCK:
        if not _guard.is_loading_unchanged(factory):
            return False
        factory.__dict__["_words"].model = model
        factory.langlist.extend(names)
    return True


def _read(filename: str) -> bytes | None:
    try:
        with open(filename, "rb") as file:
            return file.read()
    except OSError:
        return None


def load_files(factory: Any, directory: Any, list_files: list[Any]) -> bool:
    """The loop of `DetectorFactory.load_profile`."""
    if not (_core and isinstance(directory, (str, os.PathLike)) and type(os.fspath(directory)) is str):
        return False
    if not _guard.is_loading_unchanged(factory):
        return False
    builder = _core.Builder(len(list_files))
    path = detector_factory.path
    filename, is_reading = "", False
    try:
        for name in list_files:
            if name.startswith("."):
                continue
            filename = path.join(directory, name)
            is_reading = path.isfile(filename)
            if is_reading:
                data = _read(filename)
                if data is None or not builder.add_bytes(data):
                    return False
                is_reading = False
    except BaseException:
        if not _commit(factory, builder):
            return False
        if not is_reading:
            raise
        raise detector_factory.LangDetectException(
            detector_factory.ErrorCode.FormatError, f'Profile format error in "{filename}"'
        ) from None
    return _commit(factory, builder)


def load_texts(factory: Any, profiles: Any) -> bool:
    """The loop of `DetectorFactory.load_json_profile`."""
    if not (_core and type(profiles) in (list, tuple)):
        return False
    if not _guard.is_loading_unchanged(factory):
        return False
    builder = _core.Builder(len(profiles))
    return all(builder.add_text(text) for text in profiles) and _commit(factory, builder)
