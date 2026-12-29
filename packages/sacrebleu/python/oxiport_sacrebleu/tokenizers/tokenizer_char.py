from functools import lru_cache
from .. import _fast
from .tokenizer_base import BaseTokenizer


class TokenizerChar(BaseTokenizer):
    def signature(self):
        return 'char'

    def __init__(self):
        pass

    @lru_cache(maxsize=2**16)
    def __call__(self, line):
        """Tokenizes all the characters in the input line.

        :param line: a segment to tokenize
        :return: the tokenized line
        """
        made = _fast.library.tokenize_char(self, line)
        if made is not None:
            return made
        return " ".join((char for char in line))
