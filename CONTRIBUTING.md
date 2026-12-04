# Contributing to rumenx-langid

Thanks for helping with rumenx-langid.

## Setup

1. Fork the repository.
2. Clone your fork.
3. Create a branch for the change.

Rust 1.85 or newer is required.

## Tests and checks

```bash
make quality
make coverage
```

`make quality` checks formatting, runs Clippy with warnings denied, and runs the tests. The PHP package in the same family must keep the same default thresholds and the same results on `tests/fixtures/samples.json`.

## Profiles

The files in `data/` are ranked trigram profiles built from public-domain UDHR translations. In the packages workspace, regenerate them with `langid/tools/build_profiles.py` and copy the result into both crates.

## Pull requests

- Add tests for new behavior.
- Update the README and the wiki pages when the public API changes.
- Use a conventional commit such as `feat:`, `fix:`, `test:`, or `docs:`.

## Issues

Use the [GitHub issue tracker](https://github.com/RumenDamyanov/rust-langid/issues). Include the Rust version and a short sample that shows the result you expected.

## Code of Conduct

Be respectful and inclusive. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
