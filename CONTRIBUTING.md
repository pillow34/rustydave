# Contributing to Rusty Dave

Thanks for your interest in improving Rusty Dave! Contributions of all sizes are welcome: bug reports, playtesting feedback, documentation and code.

## Getting started

You need a recent stable Rust toolchain (the project uses the 2024 edition).

```bash
git clone https://github.com/pillow34/rustydave.git
cd rustydave
cargo run            # play (add -- --ascii for ASCII graphics)
cargo test           # run the test suite
cargo run --bin validate_levels   # check generated levels
cargo run --bin print_level -- 1  # print a level without playing it
```

## Before opening a pull request

- Run `cargo fmt` and make sure `cargo clippy --all-targets -- -D warnings` is clean.
- Run `cargo test`. New behaviour and bug fixes should come with tests.
- If you touch level generation, run the level validator and say in the PR which seed range you checked.
- Keep PRs focused: one issue or one logical change per PR.
- Reference the issue you are addressing (for example, `Closes #5`).

CI runs formatting, Clippy and tests on Linux, macOS and Windows for every pull request.

## Reporting bugs

Please use the bug report template and include your operating system, terminal emulator, how you launched the game, and steps to reproduce. A screenshot or the level seed/number helps a lot.

## Code of conduct

By participating you agree to follow our [Code of Conduct](CODE_OF_CONDUCT.md).
