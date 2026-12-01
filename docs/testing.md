---
title: Testing
weight: 10
---

Run these checks from the package directory:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo doc --locked --no-deps --all-features
cargo package --locked --list
```

Set `RUSTDOCFLAGS` to `-D warnings` when running the documentation commands. In POSIX shells, prefix each command with `RUSTDOCFLAGS='-D warnings'`. In PowerShell, first run `$env:RUSTDOCFLAGS = '-D warnings'`.

README.md and all Markdown pages in docs/ participate in rustdoc tests. Setup lines prefixed with `# ` compile and execute but are hidden in rendered rustdoc. Assertions check the examples' results.

Check the minimum supported Rust version:

```sh
rustup toolchain install 1.99.0 --profile minimal
cargo +1.99.0 test --locked --all-targets --all-features
cargo +1.99.0 test --locked --doc --all-features
```

Check security advisories:

```sh
cargo install cargo-audit --locked
cargo audit
```

CI runs stable checks on Linux, macOS and Windows, and the MSRV and audit checks on Linux. An audit requires access to the RustSec advisory database.

The integration tests boot a real application, verify provider defaults, deliver signed requests to a local HTTP server, and exercise retry and extension contracts through Laravel's HTTP/queue fakes. No database, external service or GitHub token is required. Keep Cargo.lock committed. All runtime dependencies come from crates.io.

Start test applications with `Application::configure().for_testing(env!("CARGO_MANIFEST_DIR"))` before adding the package provider. This gives each application isolated test settings and a controllable clock. Keep native HTTP, queue and event fakes active in named variables while exercising delivery, including custom dispatchers and jobs.

Worker-attempt tests set `QUEUE_CONNECTION` to `discard` before creating the application. The native `app.job(...)` helper uses the default connection name, and the `sync` test default intentionally makes webhook failures final rather than retrying. No actual queue worker is needed for a direct attempt test.

Timestamp headers and absolute `Retry-After` dates use Laravel's clock. Call `app.travel_to(timestamp)` with a fixed date, fake a response with a literal HTTP date, then assert the exact delay with `app.job(job).await.assert_released_after(duration)`. Numeric `Retry-After` values remain relative seconds. Elapsed request duration still uses a monotonic clock and does not freeze with application time.
