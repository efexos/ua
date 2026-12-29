# ua

[![Crates.io](https://img.shields.io/crates/v/ua.svg)](https://crates.io/crates/ua)
[![Docs.rs](https://docs.rs/ua/badge.svg)](https://docs.rs/ua)
[![License](https://img.shields.io/crates/l/ua.svg)](#license)

Zero-dependency, cross-platform `User-Agent` generator, `Sec-CH-UA*` Client Hints builder, `User-Agent` parser, curated presets, and installed browser detector for Rust.

Built purely on the Rust standard library and direct OS interfaces—**zero third-party dependencies** across Windows, macOS, Linux, and BSD.

## Features

- **Zero dependencies**: Pure `std` + direct OS interfaces (`version.dll` / `advapi32.dll` / `ntdll.dll` on Windows; `Info.plist` / LaunchServices on macOS; `PATH` / Flatpak / Snap / `xdg-settings` on Linux & BSD).
- **Modern UA formats**: Generate either Chrome 110+ **Reduced** (`UaFormat::Reduced`, default) or **Full** (`UaFormat::Full`) User-Agent strings.
- **Consistent Client Hints (`Sec-CH-UA*` & `Sec-Fetch-*`)**: Automatically generates matching low- and high-entropy Client Hints (with deterministic GREASE brands) for Chromium-family browsers, and omits them for Firefox/Safari.
- **Fluent `UserAgentBuilder`**: Prefer or require specific browsers, prioritize the OS default browser, override platforms/versions, use `OnceLock`-backed caching, or fall back to built-in presets in headless/CI containers.
- **Curated Presets & Rotation**: Built-in desktop & mobile (`Android`, `iOS`) presets (`Preset`) plus a deterministic or entropy-seeded `PresetRotator`.
- **Zero-dep `User-Agent` Parser**: `parse_user_agent` extracts browser family, version, rendering engine, OS/version, CPU arch, device class, reduced-UA status, and bot/CLI detection.
- **RFC 9110 `ProductUa` Builder**: Validated `product/version (comment; +url)` generator for honest CLI tools, SDKs, and crawlers.
- **Feature-gated & Modular**: Enable only what you need (`detect`, `client-hints`, `parse`, `presets`, `cli`).

## Installation

```toml
[dependencies]
ua = "2.0.0"
```

Or with minimal features (e.g. without OS browser detection):

```toml
[dependencies]
ua = { version = "2.0.0", default-features = false, features = ["client-hints", "presets"] }
```

> **Note:** Uses Rust edition `2024`.

## Quick Start

### Zero-Boilerplate One-Liner

```rust
let ua = ua::user_agent();
println!("{ua}");
```

### Fluent Builder & Client Hints

```rust
use ua::{FetchMode, UaFormat, UaStrictness};

fn main() -> Result<(), ua::AgentError> {
    let generated = ua::builder()
        .strictness(UaStrictness::BestEffort)
        .format(UaFormat::Reduced)
        .prefer_default_browser(true)
        .fallback_auto()
        .build()?;

    for (name, value) in generated.headers_with_fetch(FetchMode::Navigate) {
        println!("{name}: {value}");
    }
    Ok(())
}
```

### One-Liner (Strict or Best-Effort)

```rust
use ua::{UaStrictness, build_user_agent};

fn main() -> Result<(), ua::AgentError> {
    let ua = build_user_agent(UaStrictness::BestEffort)?;
    println!("{ua}");
    Ok(())
}
```

### Parsing a `User-Agent`

```rust
use ua::parse_user_agent;

let parsed = parse_user_agent(
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
);
println!("{} {:?} on {} (reduced={})", parsed.browser, parsed.version, parsed.os, parsed.is_reduced);
```

### RFC 9110 App / Bot `User-Agent`

```rust
use ua::{ProductUa, platform_info};

fn main() -> Result<(), ua::AgentError> {
    let plat = platform_info()?;
    let ua = ProductUa::new("my-cli", "1.0.0")
        .platform(&plat)
        .url("https://example.com")
        .build()?;
    println!("{ua}");
    Ok(())
}
```

## CLI Usage

Enable the `cli` feature:

```sh
cargo run --features cli -- --headers --fallback
cargo run --features cli -- --list
cargo run --features cli -- --browser chrome --default --fallback
cargo run --features cli -- --parse "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0"
```

## Feature Flags

| Feature | Default | Description |
| :--- | :--- | :--- |
| `detect` | Yes | OS browser & default-browser detection + `cached_browsers` / `build_user_agent` |
| `client-hints` | Yes | `ClientHints`, `FetchMode`, and `GeneratedUa::headers*` methods |
| `parse` | Yes | `parse_user_agent` and `ParsedUserAgent` |
| `presets` | Yes | Built-in `Preset` profiles, `PresetRotator`, and builder `fallback_*` methods |
| `cli` | No | Enables the `ua` CLI binary (`src/main.rs`) |

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
