"""Joins the original Python code with the Rust code."""

from io import StringIO
from types import GeneratorType, MethodType

try:
    from oxiport_pygments import _core as core
    if not core.is_home():
        from oxiport_pygments import _plain as core
except ImportError as error:
    if 'subinterpreter' not in str(error):
        raise
    from oxiport_pygments import _plain as core


def note(function, kind, *data):
    """Tell the Rust code what a function does. Copies of the note on other functions do not count."""
    function._oxiport_note = function, kind, data
    return function


def is_method(method, function):
    """Whether a method of an object still runs the given function."""
    return getattr(method, '__func__', None) is function


class Pairs:
    """The types and texts of the tokens in a text. Formatters can take them before they become Python objects."""

    __slots__ = ('lexer', 'text', 'tokens')

    def __init__(self, lexer, text):
        self.lexer = lexer
        self.text = text
        self.tokens = ()

    def get(self):
        """Return the tokens, always the same iterator, or None if only Python can lex the text."""
        if self.tokens == ():
            self.tokens = self._find()
        return self.tokens

    def _find(self):
        method = self.lexer.get_tokens_unprocessed
        if type(method) is not MethodType or method.__self__ is not self.lexer:
            return None
        function, kind, data = getattr(method.__func__, '_oxiport_note', (None, None, None))
        if function is not method.__func__ or kind != 'tokens':
            return None
        return data[0](self.lexer, self.text, True)


def source(stream):
    """Return the Rust iterator behind a stream of `Lexer.get_tokens`, or else the stream."""
    frame = stream.gi_frame if type(stream) is GeneratorType else None
    pairs = frame and frame.f_locals.get('pairs')
    return type(pairs) is Pairs and pairs.get() or stream


def write_colors(formatter, tokensource, outfile, marks, breaks):
    """Write the tokens with Rust code if possible. Return the tokens that are left."""
    if formatter.linenos or type(outfile) is not StringIO:
        return tokensource
    return core.write_terminal(source(tokensource), outfile, marks, breaks) or ()
