# Contributing

Bug reports, ideas and pull requests are welcome.

## Try a change

```sh
cargo run -p skill-hunter-core --example serve
```

This opens the screens at `http://localhost:4747` without the desktop window. In this mode the files in `ui/` are read from disk, so a reload shows your change. To keep your own library out of it, set `SKILL_HUNTER_HOME` to an empty folder first.

`cargo run -p skill-hunter` opens the real window.

## Before a pull request

```sh
cargo test --workspace
```

- Keep one change per pull request, and say what it does for the person using the app.
- Words on screen are short and plain. No jargon where a common word works.
- Nothing may delete a skill, a remark or a backup without the user pressing a button that says so.
- The connector must never offer a tool that deletes.
- Tests use a temporary folder. They never touch your own library or go online.

## Build the setup file

```sh
cargo install tauri-cli --version "^2"
cd app
cargo tauri build --config release.conf.json --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

The file is in `target/release/bundle/nsis`. The second `--config` skips the signature that only official releases have.

## Make a release (maintainers)

1. Change `version` in `Cargo.toml` and run `cargo check`, so `Cargo.lock` follows.
2. Write `docs/releases/<version>.md`. The app shows this text to people before they update.
3. Push a tag: `git tag v1.0.1 && git push origin v1.0.1`. GitHub tests, builds, signs and publishes.
