# Source and manifest policy

Source repository: <https://github.com/longbridge/gpui-kit>

Source release: `gpui-kit` 0.12.0, tag `v0.12.0`,
revision `7fa360ad951364126c9d76b4842e2765b054c19f`

The complete `crates/kit` directory is copied without implementation changes.
`Cargo.toml.orig` preserves the original manifest. `SOURCE.json` records SHA-256
hashes for every original file, the source workspace manifest, both retained
licenses, and the generated local manifest. `LICENSE-APACHE` and
`LICENSE-DOCS.md` come from the repository root.

The local `Cargo.toml` expands the source workspace's edition, Clippy lints and
dependency declarations. Source workspace siblings (`gpui-base`,
`gpui-component`, `gpui-kit-assets`) are the same 0.12.0 release on crates.io, as in
the published `gpui-kit` 0.12.0. Moving to another release means refreshing the
facade copy and this tag together.

The behavioral manifest changes are limited to platform feature selection:

- The default feature list drops upstream's `web-threads`, so a default WASM
  build uses the single-threaded browser platform and builds on stable Rust.
  `web-threads` itself is unchanged: enabling it restores upstream's
  worker/atomics support and its nightly `build-std` requirement. Native
  targets are unaffected; every other default (`gpui-pre`, `component`,
  `assets`, `x11`) is kept.
- Native non-mobile platform dependencies retain upstream's features. That
  target predicate explicitly excludes WASM, and the WASM target declares the
  platform and Web dependencies (all optional, `default-features = false`)
  itself, so a native feature request never applies to a browser build.
  No toolchain override or bootstrap environment variable is supplied here.

`MANIFEST.diff` shows the complete difference from the original, including
workspace normalization. Reproduce with Python 3.11 or newer and an unmodified
checkout at the release tag:

```sh
python3.13 vendor/gpui-kit/normalize-manifest.py /path/to/gpui-kit-checkout
```

The script performs no Cargo invocation, network access, or compilation.
