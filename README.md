# ua

[![Crates.io](https://img.shields.io/crates/v/ua.svg)](https://crates.io/crates/ua)
[![Docs.rs](https://docs.rs/ua/badge.svg)](https://docs.rs/ua)
[![License](https://img.shields.io/crates/l/ua.svg)](#license)

Cross-platform `User-Agent` generator in Rust with best-effort installed browser detection.

`ua` inspects the current host OS, CPU architecture, and installed browsers to build realistic `User-Agent` strings using real installed browser versions when available. It supports **Windows**, **macOS**, and **Linux** with **zero external dependencies** across all platforms.

## Features

- **Zero dependencies**: Built purely on the Rust standard library and direct OS interfaces—no third-party crates.
- **Cross-platform detection**: Detects OS family (`Windows`, `macOS`, `Linux`), OS version (best-effort), and CPU architecture (`x86_64`, `aarch64`, `armv7`, `x86`).
- **Installed browser discovery (best-effort)**:
  - **Windows**: Scans common `ProgramFiles`, `ProgramFiles(x86)`, and `LOCALAPPDATA` paths and reads `.exe` `FileVersion` metadata directly via `version.dll` (Win32 FFI).
  - **macOS**: Scans `/Applications/*.app` bundles and reads `CFBundleShortVersionString` from `Info.plist` via `plutil` (with `PlistBuddy` fallback).
  - **Linux**: Checks browser binaries in `PATH` (`--version`), plus Flatpak (`flatpak list`) and Snap (`snap list`) installations.
- **Supported browser families**:
  - Chromium family: Google Chrome, Microsoft Edge, Chromium, Brave, Opera
  - Mozilla Firefox
  - Apple Safari (`BestEffort` mode only)
- **Configurable strictness**:
  - `UaStrictness::Real` — requires a detected browser with a parseable version (skips Safari when real-capable browsers are available).
  - `UaStrictness::BestEffort` — uses detected versions when available and falls back to conservative defaults when version extraction fails.
- **Composable API**: Use the one-line `build_user_agent` helper or inspect platform and browser details directly with `platform_info`, `detect_browsers`, and `choose_best_browser`.

## Installation

Add `ua` to your `Cargo.toml`:

```toml
[dependencies]
ua = "1.0.0"
```

Or run:

```sh
cargo add ua
```

> **Note:** This crate uses Rust edition `2024`.

## Quick Start

```rust
use ua::{AgentError, UaStrictness, build_user_agent};

fn main() -> Result<(), AgentError> {
    let ua = build_user_agent(UaStrictness::BestEffort)?;
    println!("{ua}");
    Ok(())
}
```

### Strict (`Real`) Mode

Use `UaStrictness::Real` when you want to ensure the generated `User-Agent` is derived from an actual detected browser version rather than a fallback:

```rust
use ua::{AgentError, UaStrictness, build_user_agent};

fn main() -> Result<(), AgentError> {
    match build_user_agent(UaStrictness::Real) {
        Ok(ua) => println!("Real UA: {ua}"),
        Err(AgentError::NoBrowsersDetected) => {
            // Decide how to handle headless/container environments explicitly
            eprintln!("No supported browsers found on this machine");
        }
        Err(err) => return Err(err),
    }
    Ok(())
}
```

### Inspecting Platform & Installed Browsers

If you want custom selection logic or visibility into what was detected:

```rust
use ua::{AgentError, choose_best_browser, detect_browsers, platform_info};

fn main() -> Result<(), AgentError> {
    let platform = platform_info()?;
    println!("Platform: {:?}", platform);

    let browsers = detect_browsers();
    for browser in &browsers {
        println!(
            "- {} ({:?}) version={:?} path={:?}",
            browser.name, browser.kind, browser.version, browser.path
        );
    }

    if let Some(best) = choose_best_browser(&platform, &browsers) {
        println!("Preferred browser: {}", best.name);
    }

    Ok(())
}
```

## How Detection Works

| Platform | Detection Sources | Version Source |
| :--- | :--- | :--- |
| **Windows** | `ProgramFiles`, `ProgramFiles(x86)`, `LOCALAPPDATA` (Chrome, Edge, Firefox, Brave, Opera) | PE `VS_FIXEDFILEINFO` via `version.dll` (`GetFileVersionInfoW` / `VerQueryValueW`) |
| **macOS** | `/Applications/*.app` (Safari, Chrome, Edge, Firefox, Brave, Opera, Chromium) | `Info.plist` (`CFBundleShortVersionString` via `plutil` / `PlistBuddy`) |
| **Linux** | `PATH` binaries, Flatpak (`flatpak list`), Snap (`snap list`) | `<browser> --version` (stdout/stderr), Flatpak/Snap metadata |

### Browser Preference Order

When multiple browsers are installed, `ua` selects one based on OS-specific preference:

- **Windows**: Edge → Chrome → Brave → Opera → Chromium → Firefox → Safari
- **macOS**: Safari → Chrome → Brave → Opera → Chromium → Firefox → Edge *(in `Real` mode, Safari is skipped in favor of real-capable browsers)*
- **Linux**: Chrome → Chromium → Firefox → Edge → Brave → Opera → Safari

## Strictness & Error Handling

`build_user_agent` returns `Result<String, AgentError>`:

- `AgentError::UnknownOs` — current OS is not Windows, macOS, or Linux.
- `AgentError::UnknownArch(String)` — CPU architecture is not recognized (`x86_64`, `aarch64`, `armv7`, `x86`).
- `AgentError::NoBrowsersDetected` — no supported browsers were found (returned in both modes so callers can choose their own fallback).
- `AgentError::UnknownBrowserVersion(String)` — returned in `Real` mode when a browser is found but its version cannot be parsed.
- `AgentError::RealSafariNotSupported` — returned in `Real` mode when Safari is the only selectable browser (Safari's WebKit token mapping cannot be reliably derived from the app version alone).

## Non-Goals & Responsible Use

- This crate generates `User-Agent` headers only and does **not** perform full browser fingerprint emulation. For more browser-like HTTP behavior, consider pairing it with appropriate `Sec-CH-UA` and `Sec-Fetch-*` headers.
- Browser-like headers can reduce false positives in legitimate automation, but can also be misused. Please use this crate responsibly and in compliance with applicable terms of service and policies.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
