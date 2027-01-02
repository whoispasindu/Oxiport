"""Lazy reference cache backed by a frozen Rust representation."""

import copy
import sys
from collections.abc import Sequence


class References(Sequence):
    """Holds compiled references and builds the original list on first inspection."""

    def __init__(self, metric, prepared, tokenizer=None):
        self._metric = metric
        self._prepared = prepared
        self._tokenizer = tokenizer
        self._items = None

    def _build(self):
        if self._items is None:
            extract = self._metric._extract_reference_info
            self._items = [extract(refs) for refs in self._prepared.segments()]
        return self._items

    def __bool__(self):
        if self._items is not None:
            return bool(self._items)
        return not self._prepared.is_empty()

    def __len__(self):
        return len(self._build())

    def __getitem__(self, index):
        return self._build()[index]

    def __iter__(self):
        return iter(self._build())

    def __reversed__(self):
        return reversed(self._build())

    def __contains__(self, value):
        return value in self._build()

    def index(self, value, start=0, stop=sys.maxsize):
        return self._build().index(value, start, stop)

    def count(self, value):
        return self._build().count(value)

    def __eq__(self, other):
        if isinstance(other, References):
            return self._build() == other._build()
        if isinstance(other, list):
            return self._build() == other
        return NotImplemented

    def __repr__(self):
        return repr(self._build())

    def __copy__(self):
        return self._build().copy()

    def __deepcopy__(self, memo):
        return copy.deepcopy(self._build(), memo)

    def __reduce__(self):
        return (list, (self._build(),))
