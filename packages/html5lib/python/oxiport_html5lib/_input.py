"""Stream reading and encoding helpers for the Rust parser."""

from ._inputstream import ContentAttrParser, EncodingBytes


class Replay:
    """Replays saved chunks to the original stream reader after a decline."""

    def __init__(self, chunks, stream, eof=None):
        self._chunks = chunks
        self._index = 0
        self._stream = stream
        self._eof = eof
        self._sent_eof = eof is None

    def read(self, size=-1):
        if self._index < len(self._chunks):
            chunk = self._chunks[self._index]
            self._index += 1
            return chunk
        if not self._sent_eof:
            self._sent_eof = True
            return self._eof
        return self._stream.read(size)


def read_chunks(stream):
    """Read 10240-character chunks from stream.dataStream as the original stream does."""
    data_stream = stream.dataStream
    read = data_stream.read
    chunks = []
    while True:
        data = read(10240)
        if not data:
            return chunks, data_stream, data
        chunks.append(data)
        if type(data) is not str:
            return chunks, data_stream, None


def change_encoding(stream, charset, content):
    """Apply a meta charset or content-type change and report whether still tentative."""
    if charset is not None:
        stream.changeEncoding(charset)
    elif content is not None:
        data = EncodingBytes(content.encode("utf-8"))
        codec = ContentAttrParser(data).parse()
        stream.changeEncoding(codec)
    return stream.charEncoding[1] == "tentative"
