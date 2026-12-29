//! Zero-dependency CLI for inspecting platform, installed browsers, UAs, Client Hints, and parsing.

use std::env;
use std::process::ExitCode;

use ua::{
    BrowserKind, FetchMode, Preset, UaFormat, UaStrictness, UserAgentBuilder, detect_browsers,
    detect_default_browser, parse_user_agent, platform_info,
};

enum Action {
    Help,
    Version,
    Presets,
    Platform,
    List,
    Parse(String),
    Generate(CliOptions),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderOutput {
    UserAgentOnly,
    LowEntropy,
    HighEntropy,
}

struct CliOptions {
    strictness: UaStrictness,
    format: UaFormat,
    preferred: Option<BrowserKind>,
    required: Option<BrowserKind>,
    prefer_default: bool,
    fallback: bool,
    preset_name: Option<String>,
    header_output: HeaderOutput,
    fetch_mode: Option<FetchMode>,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            strictness: UaStrictness::BestEffort,
            format: UaFormat::Reduced,
            preferred: None,
            required: None,
            prefer_default: false,
            fallback: false,
            preset_name: None,
            header_output: HeaderOutput::UserAgentOnly,
            fetch_mode: None,
        }
    }
}

fn print_help() {
    println!(
        "ua {} - zero-dependency User-Agent generator & parser

USAGE:
    ua [OPTIONS]

OPTIONS:
    --real                 Require detected browser with parseable version
    --best-effort          Use best-effort detection (default)
    --reduced              Emit modern reduced User-Agent (default)
    --full                 Emit full unreduced User-Agent
    --browser <name>       Prefer browser (chrome, edge, firefox, safari, brave, opera, ...)
    --require <name>       Require specific browser (fails if not detected)
    --default              Prioritize the OS default browser
    --fallback             Fall back to an OS-appropriate preset if no browser is detected
    --preset <name>        Generate UA from a named preset (see --presets)
    --presets              List all built-in presets
    --headers              Print User-Agent and low-entropy Sec-CH-UA* headers
    --high-entropy         Include high-entropy Sec-CH-UA* headers (implies --headers)
    --fetch <mode>         Include Sec-Fetch-* headers (navigate, cors, no-cors, same-origin)
    --list                 List detected installed browsers
    --platform             Print detected OS, version, and CPU architecture
    --parse <ua>           Parse a User-Agent string
    -h, --help             Show this help
    -V, --version          Show crate version",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_args() -> Result<Action, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut opts = CliOptions::default();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--presets" => return Ok(Action::Presets),
            "--platform" => return Ok(Action::Platform),
            "--list" => return Ok(Action::List),
            "--real" => opts.strictness = UaStrictness::Real,
            "--best-effort" => opts.strictness = UaStrictness::BestEffort,
            "--reduced" => opts.format = UaFormat::Reduced,
            "--full" => opts.format = UaFormat::Full,
            "--default" => opts.prefer_default = true,
            "--fallback" => opts.fallback = true,
            "--headers" => {
                if opts.header_output == HeaderOutput::UserAgentOnly {
                    opts.header_output = HeaderOutput::LowEntropy;
                }
            }
            "--high-entropy" => opts.header_output = HeaderOutput::HighEntropy,
            "--browser" => {
                i += 1;
                let val = args.get(i).ok_or("--browser requires a value")?;
                opts.preferred = Some(val.parse::<BrowserKind>().map_err(|e| e.to_string())?);
            }
            "--require" => {
                i += 1;
                let val = args.get(i).ok_or("--require requires a value")?;
                opts.required = Some(val.parse::<BrowserKind>().map_err(|e| e.to_string())?);
            }
            "--preset" => {
                i += 1;
                let val = args.get(i).ok_or("--preset requires a value")?;
                opts.preset_name = Some(val.clone());
            }
            "--fetch" => {
                i += 1;
                let val = args.get(i).ok_or("--fetch requires a value")?;
                opts.fetch_mode = Some(val.parse::<FetchMode>().map_err(|e| e.to_string())?);
                if opts.header_output == HeaderOutput::UserAgentOnly {
                    opts.header_output = HeaderOutput::LowEntropy;
                }
            }
            "--parse" => {
                i += 1;
                let val = args.get(i).ok_or("--parse requires a User-Agent string")?;
                return Ok(Action::Parse(val.clone()));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }

    Ok(Action::Generate(opts))
}

fn print_platform() -> Result<(), String> {
    let plat = platform_info().map_err(|e| e.to_string())?;
    println!("Platform: {plat}");
    println!("OS: {}", plat.os);
    println!("Arch: {}", plat.arch);
    println!(
        "OS Version: {}",
        plat.os_version.as_deref().unwrap_or("unknown")
    );
    println!("Device: {}", plat.device);
    Ok(())
}

fn print_browsers() {
    let default_str = detect_default_browser().map_or_else(|| "none".to_string(), |b| b.to_string());
    println!("Default browser: {default_str}");
    let browsers = detect_browsers();
    if browsers.is_empty() {
        println!("No supported browsers detected.");
        return;
    }
    for b in browsers {
        println!(
            "- {b} ({}) path={}",
            b.kind,
            b.path.as_deref().unwrap_or("none")
        );
    }
}

fn print_parsed(ua: &str) {
    let parsed = parse_user_agent(ua);
    println!("Summary: {parsed}");
    println!("Browser: {}", parsed.browser);
    println!(
        "Version: {}",
        parsed
            .version
            .map_or_else(|| "none".to_string(), |v| v.to_string())
    );
    println!("Engine: {}", parsed.engine);
    if let Some(ev) = parsed.engine_version {
        println!("Engine Version: {ev}");
    }
    println!("OS: {}", parsed.os);
    println!(
        "OS Version: {}",
        parsed.os_version.as_deref().unwrap_or("none")
    );
    println!(
        "Arch: {}",
        parsed
            .arch
            .map_or_else(|| "none".to_string(), |a| a.to_string())
    );
    println!("Device: {}", parsed.device);
    println!("Reduced: {}", parsed.is_reduced);
    println!("Bot: {}", parsed.is_bot);
}

fn print_generated(opts: CliOptions) -> Result<(), String> {
    let generated = if let Some(name) = opts.preset_name {
        let preset = name.parse::<Preset>().map_err(|e| e.to_string())?;
        preset.build_with_format(opts.format)
    } else {
        let mut builder = UserAgentBuilder::new()
            .strictness(opts.strictness)
            .format(opts.format)
            .prefer_default_browser(opts.prefer_default);
        if let Some(pref) = opts.preferred {
            builder = builder.prefer(pref);
        }
        if let Some(req) = opts.required {
            builder = builder.require(req);
        }
        if opts.fallback {
            builder = builder.fallback_auto();
        }
        builder.build().map_err(|e| e.to_string())?
    };

    match (opts.header_output, opts.fetch_mode) {
        (HeaderOutput::UserAgentOnly, None) => println!("{}", generated.as_str()),
        (HeaderOutput::UserAgentOnly | HeaderOutput::LowEntropy, Some(mode)) => {
            for (k, v) in generated.headers_with_fetch(mode) {
                println!("{k}: {v}");
            }
        }
        (HeaderOutput::HighEntropy, Some(mode)) => {
            for (k, v) in generated.high_entropy_headers_with_fetch(mode) {
                println!("{k}: {v}");
            }
        }
        (HeaderOutput::LowEntropy, None) => {
            for (k, v) in generated.headers() {
                println!("{k}: {v}");
            }
        }
        (HeaderOutput::HighEntropy, None) => {
            for (k, v) in generated.high_entropy_headers() {
                println!("{k}: {v}");
            }
        }
    }

    Ok(())
}

fn run() -> Result<(), String> {
    match parse_args()? {
        Action::Help => {
            print_help();
            Ok(())
        }
        Action::Version => {
            println!("ua {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Action::Presets => {
            for p in Preset::all() {
                println!("{p}");
            }
            Ok(())
        }
        Action::Platform => print_platform(),
        Action::List => {
            print_browsers();
            Ok(())
        }
        Action::Parse(ua) => {
            print_parsed(&ua);
            Ok(())
        }
        Action::Generate(opts) => print_generated(opts),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}
