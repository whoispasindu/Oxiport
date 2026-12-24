# Compatibility with langdetect 1.0.9

The upstream tests of `langdetect` 1.0.9 pass here, unmodified. `tests/upstream/` is an unmodified copy of the tests in
the 1.0.9 release, and `tests/conftest.py` points `import langdetect` at the port. Functions, classes, arguments, results,
exceptions, error messages and, for the same seed, probabilities and the state of `Detector.random` match the original.

`tests/test_differential.py` compares random texts, seeds and settings with the original, and every Unicode character.

## Known differences

- **Modules.** The tests that the original ships as `langdetect.tests` are not in the package. The modules no longer
  import `six` or `sys`, so names such as `detector.six` and `detector.xrange` are gone. `__oxiport_version__` is the version of the port.
- **Attributes.** `vars()` of a detector or factory shows `_words` and `_random` instead of `word_lang_prob_map` and
  `random`. Reading, assigning and deleting those two work as before.
- **Monkeypatching.** The library notices when a program replaces something that detection or loading uses, and then does
  what the original does. It does not notice changes to Python itself, such as another `len` or `sum` in `builtins`,
  other functions inside the `random` module, or methods of `random.Random` that were replaced before the library was
  imported.
- **Loading.** A factory gets all its languages at once, not one after the other. Another thread that creates a detector
  while the factory loads finds no profiles ("Need to load profiles."), where the original may find some of them and
  return a wrong language. With either library, call `detect` once before starting threads.
- **Pickles.** A pickled factory or detector holds names of `oxiport_langdetect`, so it cannot be read by the original.
- **Interrupts.** After Ctrl+C in the middle of a detection, the detector is left as before the call, not half done.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- factories that were filled with `add_profile`
- a factory and its detectors, once a program has read or assigned `word_lang_prob_map`
- subclasses of `Detector` or `DetectorFactory`, `set_verbose`, and detectors with attributes of their own
- settings of unusual types, such as whole numbers in `prior_map` set directly, or a `text` that is not a `str`
- seeds other than `None`, `int`, `float`, `str` and `bytes`
- a factory or detector that was unpickled
- everything that a program has replaced, and all interpreters but the first that uses the library, in programs with
  subinterpreters such as `mod_wsgi`
