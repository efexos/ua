use ua::{FetchMode, Preset, ProductUa, UaFormat, UaStrictness};

fn main() -> Result<(), ua::AgentError> {
    println!("=== Zero-Boilerplate One-Liner ===");
    println!("{}", ua::user_agent());

    let generated = ua::builder()
        .strictness(UaStrictness::BestEffort)
        .format(UaFormat::Reduced)
        .prefer_default_browser(true)
        .fallback_auto()
        .build()?;

    println!("\n=== Generated Browser Headers ===");
    for (name, value) in generated.headers_with_fetch(FetchMode::Navigate) {
        println!("{name}: {value}");
    }

    println!("\n=== Preset Mobile UA ===");
    let mobile = Preset::ChromeAndroid.build();
    println!("User-Agent: {}", mobile.as_str());

    println!("\n=== RFC 9110 App UA ===");
    let app = ProductUa::new("example-cli", "2.0.0")
        .platform(&generated.platform)
        .url("https://example.com")
        .build()?;
    println!("User-Agent: {app}");

    Ok(())
}
