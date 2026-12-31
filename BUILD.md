# Rust profile tools

The root and task pages are standalone HTML files with embedded WebAssembly. They retain the existing board rules and the huy-task- storage keys. Edit the templates under src and the interaction code in src/web.rs, then regenerate both pages. The build script uses matching wasm-bindgen CLI and crate versions.

Rebuild the browser assets from the repository root with stable Rust. The checked-in output runs directly in a browser and includes its own WebAssembly module.

    rustup target add wasm32-unknown-unknown
    cargo install wasm-bindgen-cli --version 0.2.132 --locked
    rustc --edition=2021 build-web.rs -o build-web
    ./build-web

On Windows use `-o build-web.exe` and run `.\build-web.exe`. The generated loader contains only the WebAssembly module and the bindings provided by wasm-bindgen.

## Profile statistics

    cargo run --locked --bin telemetry

This rewrites the single AUTO block in README.md. It loads all pages of the public repository listing, ignores forks for stars and language counts, and keeps API order to break ties. GH_LOGIN overrides the default profile and GH_TOKEN is optional. The original workflow and schedule use a small Python launcher to enter the same Rust executable. The Python entry point retains the original single-page implementation when Cargo is unavailable. Scheduled actions and the profile README are unchanged by the build.

## Tests

    cargo test --locked
    cargo clippy --locked --all-targets -- -D warnings
    cargo clippy --locked --lib --target wasm32-unknown-unknown -- -D warnings


For the browser regression suite, install Playwright in a Python environment and run the following commands from the repository root after rebuilding.

    python -m playwright install chromium
    python tests/browser.py

Set `CHROMIUM_PATH` to use an existing Chromium executable. The tests serve local files on loopback, compare the original HTML fixtures with the new HTTP and standalone pages, and exercise pointer cancellation, game over, restart, printing and storage failure. The original fixtures under `tests/original` retain the pre-migration pages with trailing whitespace normalized.
