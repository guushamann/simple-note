Home Assistant local add-on wrapper for simple-note (aarch64).
Build the binary with `cargo zigbuild --release --target aarch64-unknown-linux-musl`, copy it next to
the Dockerfile as `simple-note`, replace the `__PASSWORD__` / `__API_TOKEN__` placeholders in config.yaml,
and put the folder in `/addons/simple_note`.
