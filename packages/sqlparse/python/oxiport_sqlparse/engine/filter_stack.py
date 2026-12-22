#
# Copyright (C) 2009-2020 the sqlparse authors and contributors
# <see AUTHORS file>
#
# This module is part of python-sqlparse and is released under
# the BSD License: https://opensource.org/licenses/BSD-3-Clause

"""filter"""

from oxiport_sqlparse import _core, fast, lexer
from oxiport_sqlparse.engine import grouping
from oxiport_sqlparse.engine.statement_splitter import StatementSplitter
from oxiport_sqlparse.exceptions import SQLParseError
from oxiport_sqlparse.filters import StripTrailingSemicolonFilter


class FilterStack:
    def __init__(self, strip_semicolon=False):
        self.preprocess = []
        self.stmtprocess = []
        self.postprocess = []
        self._grouping = False
        if strip_semicolon:
            self.stmtprocess.append(StripTrailingSemicolonFilter())

    def enable_grouping(self):
        self._grouping = True

    def run(self, sql, encoding=None):
        try:
            # Output: Stream processed Statements
            for stmt in self._statements(sql, encoding):
                for filter_ in self.stmtprocess:
                    filter_.process(stmt)

                for filter_ in self.postprocess:
                    stmt = filter_.process(stmt)

                yield stmt
        except RecursionError as err:
            raise SQLParseError('Maximum recursion depth exceeded') from err

    def _statements(self, sql, encoding):
        lexicon = None if self.preprocess else fast.lexicon(
            is_splitting=not self._grouping)
        if lexicon is not None:
            sql, encoding = lexer.read_text(sql, encoding), None
            found = _core.statements(sql, lexicon)
            if found is not None:
                while item := found.next(
                        fast.limits() if self._grouping else None):
                    stmt, is_grouped = item
                    if self._grouping and not is_grouped:
                        stmt = grouping.group(stmt)
                    yield stmt
                return

        stream = lexer.tokenize(sql, encoding)
        # Process token stream
        for filter_ in self.preprocess:
            stream = filter_.process(stream)

        for stmt in StatementSplitter().process(stream):
            if self._grouping:
                stmt = grouping.group(stmt)
            yield stmt
