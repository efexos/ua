use ua::{
    AgentError, Arch, BrowserInfo, BrowserKind, OsFamily, PlatformInfo, ProductUa, SemVerish,
    UaCache, UaFormat, UaStrictness, UserAgentBuilder,
};

#[test]
fn builder_reduced_and_full_with_explicit_browser() {
    let mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64).with_os_version("15.1.0");
    let chrome = BrowserInfo::new(BrowserKind::Chrome, "Google Chrome").with_version("131.0.6778.86");

    let reduced = ua::builder()
        .platform(mac.clone())
        .browser(chrome.clone())
        .strictness(UaStrictness::Real)
        .format(UaFormat::Reduced)
        .build()
        .unwrap();

    assert_eq!(
        reduced.as_str(),
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    );
    #[cfg(feature = "client-hints")]
    assert!(reduced.client_hints.is_some());

    let full = UserAgentBuilder::new()
        .platform(mac)
        .browser(chrome)
        .strictness(UaStrictness::Real)
        .format(UaFormat::Full)
        .build()
        .unwrap();

    assert_eq!(
        full.as_str(),
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_1_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.6778.86 Safari/537.36"
    );
}

#[test]
fn builder_rejects_safari_in_real_mode_and_supports_core_from_str() {
    let mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
    let safari = BrowserInfo::new(BrowserKind::Safari, "Safari").with_version("18.1");

    let err = UserAgentBuilder::new()
        .platform(mac)
        .browser(safari)
        .strictness(UaStrictness::Real)
        .build()
        .unwrap_err();
    assert_eq!(err, AgentError::RealSafariNotSupported);

    assert_eq!("chrome".parse::<BrowserKind>().unwrap(), BrowserKind::Chrome);
    assert_eq!("macos".parse::<OsFamily>().unwrap(), OsFamily::MacOS);
    assert_eq!("full".parse::<UaFormat>().unwrap(), UaFormat::Full);
    assert_eq!("real".parse::<UaStrictness>().unwrap(), UaStrictness::Real);

    let ver: SemVerish = "131.0.6778.86".parse().unwrap();
    assert_eq!(ver, SemVerish::chromium(131, 0, 6778, 86));

    let plat = PlatformInfo::new(OsFamily::Linux, Arch::X86_64);
    let app_ua = ProductUa::new("my-crawler", "2.0.0")
        .platform(&plat)
        .url("https://example.com/bot")
        .build()
        .unwrap();
    assert_eq!(
        app_ua,
        "my-crawler/2.0.0 (Linux; x86_64; +https://example.com/bot)"
    );

    let cache = UaCache::new();
    let p1 = cache.platform().unwrap().clone();
    let p2 = cache.platform().unwrap().clone();
    assert_eq!(p1, p2);
}

#[cfg(feature = "presets")]
#[test]
fn builder_fallback_preferences_and_preset_helpers() {
    use ua::{Preset, PresetRotator};

    let mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);

    let fallback = UserAgentBuilder::new()
        .platform(mac.clone())
        .browsers(Vec::new())
        .strictness(UaStrictness::BestEffort)
        .prefer(BrowserKind::Firefox)
        .version(SemVerish::simple(134, 0))
        .fallback_auto()
        .build()
        .unwrap();
    assert_eq!(fallback.browser.kind, BrowserKind::Firefox);
    assert!(fallback.as_str().contains("Firefox/134.0"));

    let missing_req = UserAgentBuilder::new()
        .platform(mac)
        .browsers(Vec::new())
        .strictness(UaStrictness::BestEffort)
        .require(BrowserKind::Vivaldi)
        .fallback_auto()
        .build()
        .unwrap_err();
    assert_eq!(missing_req, AgentError::BrowserNotFound(BrowserKind::Vivaldi));

    for &preset in Preset::all() {
        let built = preset.build();
        assert_eq!(preset.browser_kind(), built.browser.kind);
        assert_eq!(preset.os(), built.platform.os);
    }

    assert_eq!("chrome-macos".parse::<Preset>().unwrap(), Preset::ChromeMacOS);

    let r1 = PresetRotator::with_seed(Preset::mobile().to_vec(), 99);
    let r2 = PresetRotator::with_seed(Preset::mobile().to_vec(), 99);
    let seq1: Vec<_> = r1.take(4).collect();
    let seq2: Vec<_> = r2.take(4).collect();
    assert_eq!(seq1, seq2);

    #[cfg(feature = "detect")]
    assert!(ua::user_agent().starts_with("Mozilla/5.0"));
}

#[cfg(all(feature = "presets", feature = "parse"))]
#[test]
fn roundtrip_presets_through_parser() {
    use ua::{Engine, Preset, parse_user_agent};

    for &preset in Preset::all() {
        let generated = preset.build();
        let parsed = parse_user_agent(generated.as_str());
        assert_eq!(parsed.browser, generated.browser.kind, "preset {}", preset.name());
        assert_eq!(parsed.os, generated.platform.os, "preset {}", preset.name());
        assert_eq!(parsed.device, generated.platform.device, "preset {}", preset.name());
        assert!(!parsed.is_bot);
        if generated.browser.kind.is_chromium_family() && generated.platform.os != OsFamily::Ios {
            assert!(parsed.is_reduced, "preset {} should be reduced", preset.name());
            assert_eq!(parsed.engine, Engine::Blink);
        }
    }
}

#[cfg(feature = "parse")]
#[test]
fn parser_recognizes_bots() {
    use ua::{DeviceClass, parse_user_agent};

    let parsed =
        parse_user_agent("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)");
    assert!(parsed.is_bot);
    assert_eq!(parsed.device, DeviceClass::Bot);
    assert_eq!(parsed.version, Some(SemVerish::simple(2, 1)));
}

#[cfg(all(feature = "client-hints", feature = "presets"))]
#[test]
fn client_hints_and_fetch_headers_consistency() {
    use ua::{ClientHints, FetchMode, Preset};

    let win11 = PlatformInfo::new(OsFamily::Windows, Arch::X86_64).with_os_version("10.0.22631");
    let edge = BrowserInfo::new(BrowserKind::Edge, "Microsoft Edge").with_version("131.0.2903.51");

    let generated = UserAgentBuilder::new()
        .platform(win11)
        .browser(edge)
        .build()
        .unwrap();

    let hdrs = generated.headers_with_fetch(FetchMode::Navigate);
    assert!(hdrs.iter().any(|(k, _)| *k == "User-Agent"));
    assert!(hdrs.iter().any(|(k, _)| *k == "Sec-CH-UA"));
    assert!(hdrs.iter().any(|(k, v)| *k == "Sec-Fetch-Mode" && v == "navigate"));

    let high = generated.high_entropy_headers();
    assert!(
        high.iter()
            .any(|(k, v)| *k == "Sec-CH-UA-Platform-Version" && v == "\"15.0.0\"")
    );

    let ff = Preset::FirefoxLinux.build();
    assert!(ff.client_hints.is_none());
    assert_eq!(ff.headers().len(), 1);
    let ff_fetch = ff.high_entropy_headers_with_fetch(FetchMode::Cors);
    assert!(ff_fetch.iter().any(|(k, v)| *k == "Sec-Fetch-Mode" && v == "cors"));
    assert!(!ff_fetch.iter().any(|(k, _)| k.starts_with("Sec-CH-UA")));
    assert!(ClientHints::from_browser(&ff.platform, BrowserKind::Firefox, ff.version).is_none());
}
