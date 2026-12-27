# oxiport-langchain-text-splitters

A drop-in replacement for [langchain-text-splitters](https://github.com/langchain-ai/langchain), which cuts long texts
into chunks for language models, with its splitting and merging in Rust. It has the same classes, methods and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/langchain-text-splitters/) shows every benchmark and the
main differences.

```sh
pip install oxiport-langchain-text-splitters
```

```diff
-from langchain_text_splitters import RecursiveCharacterTextSplitter
+from oxiport_langchain_text_splitters import RecursiveCharacterTextSplitter
```

```python
splitter = RecursiveCharacterTextSplitter(chunk_size=10, chunk_overlap=2)
splitter.split_text("one two\nthree four\nfive")
# ['one two', 'three', 'four', 'five']
```

## Speed

| Operation | langchain-text-splitters | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `ExperimentalMarkdownSyntaxTextSplitter`, 57 KB | 21 ms | 1.42 ms | 15x |
| `RecursiveJsonSplitter`, 31 KB | 1.52 ms | 0.209 ms | 7.2x |
| Recursive with tiktoken, 15 KB | 10.1 ms | 1.44 ms | 7x |
| Recursive, 300 characters | 0.0161 ms | 0.00297 ms | 5.4x |
| Python code, 24 KB | 0.0668 ms | 0.0157 ms | 4.3x |
| Recursive, 100 KB, chunks of 1,000 | 0.218 ms | 0.0642 ms | 3.4x |
| Recursive, 100 KB, chunks of 500 | 0.235 ms | 0.0768 ms | 3.1x |
| `MarkdownHeaderTextSplitter`, 14 KB | 1.06 ms | 0.363 ms | 2.9x |
| `CharacterTextSplitter`, 100 KB | 0.15 ms | 0.0579 ms | 2.6x |
| `create_documents`, 3 texts of 20 KB | 0.5 ms | 0.303 ms | 1.7x |
| Markdown by its separators, 57 KB | 0.327 ms | 0.246 ms | 1.3x |
| `HTMLHeaderTextSplitter` | 4.2 ms | 4.17 ms | 1x |
| Start Python and split one text | 848 ms | 860 ms | 0.99x |
| Recursive with your own length function, 100 KB | 0.82 ms | 0.861 ms | 0.95x |

A length function of your own is called as often as before, so such splitters are slightly slower than the original.

## What runs in Rust

- `RecursiveCharacterTextSplitter` and `CharacterTextSplitter`, also those for programming languages, Markdown and LaTeX
- `from_tiktoken_encoder` and `from_huggingface_tokenizer`; the tokenizer still counts the tokens, but short pieces that
  occur again in the same call are counted once
- `MarkdownHeaderTextSplitter`, `ExperimentalMarkdownSyntaxTextSplitter` and `RecursiveJsonSplitter`
- the copies of the metadata in `create_documents` and `split_documents`

The original Python code runs for the HTML splitters, `TokenTextSplitter`, the splitters built on NLTK, spaCy, KoNLPy
and Sentence Transformers, custom header patterns, subclasses with methods of their own and changed functions. Python's
own `re` still searches for separators that are regular expressions.

## Compatibility

The upstream unit tests of langchain-text-splitters 1.2.0 also pass here, unmodified. Random texts and options are also
compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/langchain-text-splitters/COMPAT.md) lists the
known differences.

Wheels support CPython 3.11 and newer. Like the original, the package needs `langchain-core`.

## Credits and license

The API, the Python code and the tests come from
[langchain-text-splitters](https://github.com/langchain-ai/langchain/tree/master/libs/text-splitters) by LangChain, Inc.
and its contributors. This package is not made or endorsed by LangChain.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are
in `THIRD-PARTY-LICENSES.txt`.
