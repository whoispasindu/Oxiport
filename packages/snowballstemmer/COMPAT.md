# Compatibility with snowballstemmer 3.2.1

The release of the original has no tests in it. Its project, Snowball, checks each language with a list of words and their
stems. All 38 lists, 11.7 million words together, also pass here. They are too large for this repository.

`tests/test_differential.py` compares words made from the tables of the stemmers, in all 38 languages, with the original
and with the original's Python code inside the package: the stems, the exceptions and the attributes of the stemmer
afterwards.

## Known differences

- **Changes that go around Python's normal ways.** The port notices a replaced or changed method, table, set, module
  function or attribute, and then runs the original Python code. It does not notice `vars(entry)["result"] = value` on an
  entry of a table, a table entry of another class that says it is equal to the one it replaces, a new `__code__` for a
  method, a new `__bases__` for a stemmer class, or another `len` or `ord` put into `builtins` for the whole program.
- **Tracing.** Debuggers and profilers see `stemWord` and `stemWords`, but not the methods inside `_stem`, which do not
  run for an unchanged stemmer.
- **Ctrl+C.** If `stemWords` is interrupted, the attributes of the stemmer stay as they were before the call. The
  original leaves them as they were at the word it was working on.
- **Lists changed during `stemWords`.** With a list or tuple, the port takes the words before it starts on them. A
  program that changes the list from another thread during the call may get other results than with the original.
- **The same text twice.** A stem that is equal to a constant in the stemmer is that very object in the original. The port
  returns an equal string.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- subclasses of the stemmer classes, and stemmers or classes with anything replaced
- words that are not a plain `str`, contain a lone surrogate or are longer than 100,000 bytes, and very long words that
  make the stemmer move hundreds of millions of characters
- `stemWords` of anything but a list or tuple calls `stemWord` for each word, and a list with one unusual word runs in
  Python as a whole
- `I_` or `B_` attributes set to something that is not an `int` or `bool`
- Turkish words made to call one step of the stemmer more than 50 times inside itself
- subinterpreters
- the stemmer classes used directly while PyStemmer is installed

Each call checks first that nothing in the library was changed, which takes 2 to 6 microseconds. The original can be
quicker than that for a word of one or two letters, or a word in another alphabet than the stemmer's, because it has
nothing to do for them. This matters most for `stemWord`. `stemWords` checks once for the whole list.
