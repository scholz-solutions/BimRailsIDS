# Contributing

Everyone who takes part follows the [code of conduct](.github/CODE_OF_CONDUCT.md).

## Setup

The easiest way is the dev container, which needs Docker: open the repository in VS Code and choose
*Reopen in Container*. It installs all tools except `cargo-deny`, builds the Python extension and sets up
the Git hooks.

Without the container, install [rustup](https://rustup.rs) and
[uv](https://docs.astral.sh/uv/), then run:

```bash
xargs -n1 uv tool install < .devcontainer/requirements-tools.txt  # prek and just
just sync   # Python environment; builds the extension
just hooks  # Git hooks
```

After a change to the Rust dependencies, run `just deny` too. It needs
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny): `cargo install --locked cargo-deny`.

## Making a change

[docs/architecture.md](docs/architecture.md) shows where to find what. `just` lists all
commands. You will need these most often:

```bash
just dev    # rebuild the Python extension after a change to the Rust code
just stubs  # regenerate _core.pyi after a change to the API or its documentation
just fmt    # format everything
just check  # run all hooks and tests
```

[How to change something](docs/architecture.md#how-to-change-something) lists what else has to change, e.g. the
diagram of the model.

The library supports only final versions of IDS. Please do not add a draft, because its content can
still change.

## Tests

The tests use [Hypothesis](https://hypothesis.readthedocs.io). Please do not add tests with handwritten examples. The
[README of the tests](bindings/python/tests/README.md) explains why, and how to run a part of them or reproduce a
failure.
