# Nirisnow internals

Rust backend contributed by `//meow`. See [setup](../README.md).

- `niri.rs` reads the compositor event stream and resolves tile geometry.
- `physics.rs` handles snow accumulation, shedding and icicles.
- `renderer.rs` draws the overlay with EGL and GLES.
- `config.rs` loads the TOML configuration.
- `main.rs` connects Wayland outputs, the event loop and diagnostics.

Run `cargo test --locked` from the parent directory. The unit tests run without a compositor.
