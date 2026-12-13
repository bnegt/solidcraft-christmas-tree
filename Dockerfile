# Builds the plugin: Rust with the WebAssembly target, and wasm-tools to make the component.
FROM rust:slim
RUN rustup target add wasm32-unknown-unknown && cargo install wasm-tools --locked && rm -rf /usr/local/cargo/registry
