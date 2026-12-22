#
# Copyright (C) 2009-2020 the sqlparse authors and contributors
# <see AUTHORS file>
#
# This module is part of python-sqlparse and is released under
# the BSD License: https://opensource.org/licenses/BSD-3-Clause

"""SQL Lexer"""
import operator
import re
import weakref

# This code is based on the SqlLexer in pygments.
# http://pygments.org/
# It's separated from the rest of pygments to increase performance
# and to allow some customizations.
from io import TextIOBase
from threading import Lock

from oxiport_sqlparse import _core, _live, keywords, tokens
from oxiport_sqlparse.utils import consume


_FLAGS = re.IGNORECASE | re.UNICODE
_STANDARD_REGEX = tuple(keywords.SQL_REGEX)
_known_lexers = weakref.WeakKeyDictionary()


class _KnownLexer:
    """The rules and keywords of a lexer, copied for the Rust code."""

    def __init__(self, rules, tables):
        self._rules = list(rules)
        self._tables = list(tables)
        self._state = keywords.KeywordTable.state
        self._copies = [dict(table) for table in tables]
        self.lexicon = (_core.Lexicon.build(self._copies)
                        if _are_standard(rules) else None)

    def is_current(self, rules, tables):
        return (self._state is keywords.KeywordTable.state
                and self._rules == rules
                and len(self._tables) == len(tables)
                and all(map(operator.is_, self._tables, tables))
                and all(type(table) is keywords.KeywordTable or table == copy
                        for table, copy in zip(tables, self._copies)))


def _are_standard(rules):
    if len(rules) != len(_STANDARD_REGEX):
        return False
    for (match, action), (rx, tt) in zip(rules, _STANDARD_REGEX):
        pattern = re.compile(rx, _FLAGS)
        if (getattr(match, '__self__', None) != pattern
                or match != match.__self__.match or action is not tt):
            return False
    return True


def known_lexicon(lexer):
    """Return the keywords of a lexer for the Rust code, or None if it has
    rules, keywords or methods that only the Python code supports."""
    if (_live.replaced or type(lexer) is not Lexer
            or _methods(lexer) != _STANDARD_METHODS):
        return None
    rules = getattr(lexer, '_SQL_REGEX', None)
    tables = getattr(lexer, '_keywords', None)
    if (type(rules) is not list or type(tables) is not list
            or not all(type(table) in (dict, keywords.KeywordTable)
                       for table in tables)):
        return None
    known = _known_lexers.get(lexer)
    if known is None or not known.is_current(rules, tables):
        known = _known_lexers[lexer] = _KnownLexer(rules, tables)
    return known.lexicon


def _methods(lexer):
    return [getattr(method, '__func__', None)
            for method in (lexer.get_tokens, lexer.is_keyword)]


def read_text(text, encoding=None):
    """Return the text of a string, some bytes or a text file."""
    if isinstance(text, TextIOBase):
        text = text.read()

    if isinstance(text, str):
        return text
    elif isinstance(text, bytes):
        if encoding:
            return text.decode(encoding)
        try:
            return text.decode('utf-8')
        except UnicodeDecodeError:
            return text.decode('unicode-escape')
    raise TypeError(f"Expected text or file-like object, got {type(text)!r}")


class Lexer:
    """The Lexer supports configurable syntax.
    To add support for additional keywords, use the `add_keywords` method."""

    _default_instance = None
    _lock = Lock()

    # Development notes:
    # - This class is prepared to be able to support additional SQL dialects
    #   in the future by adding additional functions that take the place of
    #   the function default_initialization().
    # - The lexer class uses an explicit singleton behavior with the
    #   instance-getter method get_default_instance(). This mechanism has
    #   the advantage that the call signature of the entry-points to the
    #   sqlparse library are not affected. Also, usage of sqlparse in third
    #   party code does not need to be adapted. On the other hand, the current
    #   implementation does not easily allow for multiple SQL dialects to be
    #   parsed in the same process.
    #   Such behavior can be supported in the future by passing a
    #   suitably initialized lexer object as an additional parameter to the
    #   entry-point functions (such as `parse`). Code will need to be written
    #   to pass down and utilize such an object. The current implementation
    #   is prepared to support this thread safe approach without the
    #   default_instance part needing to change interface.

    @classmethod
    def get_default_instance(cls):
        """Returns the lexer instance used internally
        by the sqlparse core functions."""
        with cls._lock:
            if cls._default_instance is None:
                cls._default_instance = cls()
                cls._default_instance.default_initialization()
        return cls._default_instance

    def default_initialization(self):
        """Initialize the lexer with default dictionaries.
        Useful if you need to revert custom syntax settings."""
        self.clear()
        self.set_SQL_REGEX(keywords.SQL_REGEX)
        self.add_keywords(keywords.KEYWORDS_COMMON)
        self.add_keywords(keywords.KEYWORDS_ORACLE)
        self.add_keywords(keywords.KEYWORDS_MYSQL)
        self.add_keywords(keywords.KEYWORDS_PLPGSQL)
        self.add_keywords(keywords.KEYWORDS_HQL)
        self.add_keywords(keywords.KEYWORDS_MSACCESS)
        self.add_keywords(keywords.KEYWORDS_SNOWFLAKE)
        self.add_keywords(keywords.KEYWORDS_BIGQUERY)
        self.add_keywords(keywords.KEYWORDS)

    def clear(self):
        """Clear all syntax configurations.
        Useful if you want to load a reduced set of syntax configurations.
        After this call, regexps and keyword dictionaries need to be loaded
        to make the lexer functional again."""
        self._SQL_REGEX = []
        self._keywords = []

    def set_SQL_REGEX(self, SQL_REGEX):
        """Set the list of regex that will parse the SQL."""
        FLAGS = re.IGNORECASE | re.UNICODE
        self._SQL_REGEX = [
            (re.compile(rx, FLAGS).match, tt)
            for rx, tt in SQL_REGEX
        ]

    def add_keywords(self, keywords):
        """Add keyword dictionaries. Keywords are looked up in the same order
        that dictionaries were added."""
        self._keywords.append(keywords)

    def is_keyword(self, value):
        """Checks for a keyword.

        If the given value is in one of the KEYWORDS_* dictionary
        it's considered a keyword. Otherwise, tokens.Name is returned.
        """
        val = value.upper()
        for kwdict in self._keywords:
            if val in kwdict:
                return kwdict[val], value
        else:
            return tokens.Name, value

    def get_tokens(self, text, encoding=None):
        """
        Return an iterable of (tokentype, value) pairs generated from
        `text`. If `unfiltered` is set to `True`, the filtering mechanism
        is bypassed even if filters are defined.

        Also preprocess the text, i.e. expand tabs and strip it if
        wanted and applies registered filters.

        Split ``text`` into (tokentype, text) pairs.

        ``stack`` is the initial stack (default: ``['root']``)
        """
        text = read_text(text, encoding)
        lexicon = known_lexicon(self)
        found = lexicon and _core.tokenize(text, lexicon)
        if found is not None:
            for item in found:
                yield item
            return

        delimited_spans = keywords.find_delimited_spans(text)
        span_openers = delimited_spans.openers

        iterable = enumerate(text)
        for pos, char in iterable:
            # Only positions the lexer actually reaches may open a
            # dollar-quoted literal or a multiline comment; a delimiter
            # inside a string literal or behind a "--" comment is skipped
            # along with its surrounding token and never resolved.
            if pos in span_openers:
                resolved = delimited_spans.resolve(pos)
                if resolved is not None:
                    end, ttype = resolved
                    yield ttype, text[pos:end]
                    consume(iterable, end - pos - 1)
                    continue

            for rexmatch, action in self._SQL_REGEX:
                m = rexmatch(text, pos)

                if not m:
                    continue
                elif isinstance(action, tokens._TokenType):
                    yield action, m.group()
                elif action is keywords.PROCESS_AS_KEYWORD:
                    yield self.is_keyword(m.group())

                consume(iterable, m.end() - pos - 1)
                break
            else:
                yield tokens.Error, char


_STANDARD_METHODS = [Lexer.get_tokens, Lexer.is_keyword]


def tokenize(sql, encoding=None):
    """Tokenize sql.

    Tokenize *sql* using the :class:`Lexer` and return a 2-tuple stream
    of ``(token type, value)`` items.
    """
    return Lexer.get_default_instance().get_tokens(sql, encoding)
