# Glitch Suture: notes for Claude

- `crates/glitch-core` is the DSP (no plugin or GUI code), `crates/glitch-plugin` the VST3/CLAP
  and the vizia editor.
- Commits: only when asked, no Claude attribution, author email from `git config user.email`.
- Parameter IDs, types, enum orders and the order of the lanes are frozen once released: see
  `crates/glitch-plugin/src/compat.rs` and `Lane` in `pattern.rs`.
- Nothing on the audio thread may allocate, lock or add latency.
- To see the UI: build with `--features demo` and set `GLITCH_SNAPSHOT` (see
  `widgets/snapshot.rs`).

```sh
cargo fmt && cargo clippy --workspace --all-targets --features glitch_plugin/demo -- -D warnings && cargo test --workspace
./scripts/validate.sh        # after bundling: clap-validator and pluginval
```
