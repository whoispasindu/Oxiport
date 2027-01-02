"""Python implementation of Arcfour encryption algorithm.
See https://en.wikipedia.org/wiki/RC4
This code is in the public domain.

"""

from collections.abc import Sequence


class Arcfour:
    def __init__(self, key: Sequence[int]) -> None:
        if type(key) is bytes and type(self) is _original and _guard is not None and _guard.ready():
            made = _fast.library.schedule_key(key)
            if made is not None:
                self.s = made
                (self.i, self.j) = (0, 0)
                return
        # because Py3 range is not indexable
        s = list(range(256))
        j = 0
        klen = len(key)
        for i in range(256):
            j = (j + s[i] + key[i % klen]) % 256
            (s[i], s[j]) = (s[j], s[i])
        self.s = s
        (self.i, self.j) = (0, 0)

    def process(self, data: bytes) -> bytes:
        (i, j) = (self.i, self.j)
        s = self.s
        if (
            type(data) is bytes and len(data) >= 64 and type(self) is _original
            and type(s) is list and type(i) is int and type(j) is int
            and 0 <= i < 256 and 0 <= j < 256 and _guard is not None and _guard.ready()
        ):
            made = _fast.library.arcfour(s, data, i, j)
            if made is not None:
                result, self.i, self.j = made
                return result
        r = b""
        for c in iter(data):
            i = (i + 1) % 256
            j = (j + s[i]) % 256
            (s[i], s[j]) = (s[j], s[i])
            k = s[(s[i] + s[j]) % 256]
            r += bytes((c ^ k,))
        (self.i, self.j) = (i, j)
        return r

    encrypt = decrypt = process

from oxiport_pdfminer import _fast

_original = Arcfour
_guard = _fast.library.Guard(_fast.is_same)
if _guard is not None:
    _guard.watch(globals(), ["Arcfour"])
    _guard.watch(vars(Arcfour), [])
