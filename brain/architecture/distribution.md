# Distribution

Antenne ships as one file, `antenne.wasm`, a WebAssembly component for `wasm32-wasip2` built with
`opt-level = "s"`, LTO and stripped symbols.

## CI

`.github/workflows/ci.yml` runs on GitHub-hosted `ubuntu-24.04` runners on every pull request and every push to
`master`. The repo is public, and the MarcDownHQ self-hosted runner only takes private repos: a fork's pull request
would otherwise run its code on that machine. `jdx/mise-action` installs what `.mise.toml` pins: Rust with clippy, rustfmt,
llvm-tools and the `wasm32-wasip2` target, cargo-llvm-cov and ShellCheck. Two jobs: `check` (the gate in
[testing.md](testing.md), ending with the component build) and `coverage`.

## Releases

`.github/workflows/release.yml` runs on a `v*` tag (or by hand with an existing tag). It checks the tag matches the
`version` in `Cargo.toml`, runs the tests, builds the component, writes `antenne.wasm.sha256`, takes the release
notes from the `CHANGELOG.md` section of that version, and publishes the component, checksum and `update.json`.
The manifest points at the tagged asset and includes its version and SHA-256. Release jobs run
one at a time and reject tags older than the current public release to keep the feed current.

The component carries one `nightglass.update` custom section containing the crate version and
the public URL of `releases/latest/download/update.json`. This leaves the WIT exports unchanged.
Nightglass checks the feed on request and asks before replacing an installed component.

## Install

Nightglass versions with automatic source setup add Antenne on first installation through **Sources → Plugins**.
For a manual copy into the plugins folder, reload plugins and add the source. When both the host and the plugin
support progressive loading, channels appear before the replay catalogue is complete.

## Sources

- [Component metadata](../../src/wasm.rs)
- [.github/workflows/ci.yml](../../.github/workflows/ci.yml)
- [.github/workflows/release.yml](../../.github/workflows/release.yml)
- [Cargo.toml](../../Cargo.toml)
- [.mise.toml](../../.mise.toml)
- [rust-toolchain.toml](../../rust-toolchain.toml)
