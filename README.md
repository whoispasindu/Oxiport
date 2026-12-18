# Oxiport

Rust-powered drop-in replacements for slow Python libraries. Change one import, keep the same API.

| Package | Replaces | Upstream tests | Speed |
| --- | --- | --- | --- |
| [oxiport-pyspellchecker](packages/pyspellchecker) | [pyspellchecker](https://github.com/barrust/pyspellchecker) 0.9.1 | 59 of 59 pass | up to 104x |

Each package has its own license, kept from the library it replaces.

## Development

You need [Rust](https://rustup.rs) and [uv](https://docs.astral.sh/uv/).

```sh
uv venv
uv pip install maturin ruff --group packages/pyspellchecker/pyproject.toml:dev
maturin develop --release -m packages/pyspellchecker/Cargo.toml
pytest packages/pyspellchecker/tests
```

[AGENTS.md](AGENTS.md) has the layout, commands and rules.
