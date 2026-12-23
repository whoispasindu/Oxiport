from .codes import codes


def unidecode(txt: str) -> str:
    if type(txt) is str and txt.isascii():
        return txt
    chars = ""
    for ch in txt:
        codepoint = ord(ch)

        try:
            chars += codes[codepoint]
        except IndexError:
            pass
    return chars
