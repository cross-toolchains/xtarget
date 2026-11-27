//! Wide-acceptance parser handling Rust, LLVM/Clang, and GNU/GCC target triples,
//! version suffixes (`.2.31`, `android24`, `ios16.0`), and shorthand aliases.

use std::str::FromStr;

use target_lexicon::{Architecture, Environment, OperatingSystem, Triple, Vendor};

use crate::rust_cfg::has_token;
use crate::{Libc, ParseError, Target, TargetOs, TargetQualifier};

/// Parses a standard Rust, LLVM/Clang, GNU/GCC, or Zig target triple (with optional
/// version qualifiers) into a normalized [`Target`].
pub fn parse_target(raw: &str) -> Result<Target, ParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ParseError {
            input: raw.to_string(),
            message: "target string is empty".to_string(),
        });
    }

    // 1. Strip optional version/baseline qualifiers (glibc `.2.31`, Android API, Apple OS version).
    let (base, qualifier) = extract_qualifiers(trimmed);

    // 2. Normalize equivalent GNU/GCC, LLVM, and Zig triple variants.
    let canonical = normalize_to_rust_triple(&base);

    // 3. Parse into `target_lexicon::Triple` (direct first, then fallback normalization
    //    for brand-new or vendor-specific targets not yet in `target-lexicon`).
    let triple = parse_lexicon_triple(&canonical).map_err(|msg| ParseError {
        input: raw.to_string(),
        message: msg,
    })?;

    Ok(build_target(canonical, triple, qualifier))
}

/// Parses a target triple or convenient CLI shorthand alias (e.g. `"linux"`, `"msvc"`, `"ohos"`).
pub fn parse_target_loose(raw: &str) -> Result<Target, ParseError> {
    let trimmed = raw.trim();
    if let Some(expanded) = expand_shorthand(trimmed) {
        return parse_target(expanded);
    }
    parse_target(raw)
}

/// Constructs a compact, language-agnostic [`Target`] by resolving only the core
/// platform semantics (`TargetOs` and `Libc`) once during parsing.
pub(crate) fn build_target(
    canonical: String,
    triple: Triple,
    qualifier: TargetQualifier,
) -> Target {
    let tokens: Vec<&str> = canonical.split('-').collect();
    let os = resolve_os(&triple, &tokens);
    let libc = resolve_libc(os, &triple, &tokens);
    let qualifier = if qualifier.is_empty() {
        None
    } else {
        Some(Box::new(qualifier))
    };

    Target {
        canonical,
        triple,
        os,
        libc,
        qualifier,
    }
}

fn resolve_os(triple: &Triple, tokens: &[&str]) -> TargetOs {
    // 1. GPU compute architectures
    if matches!(
        triple.architecture,
        Architecture::Nvptx64 | Architecture::AmdGcn
    ) || matches!(
        tokens.first().copied(),
        Some("nvptx64" | "amdgcn" | "spirv")
    ) {
        return TargetOs::Gpu;
    }

    // 2. WebAssembly architectures
    if matches!(
        triple.architecture,
        Architecture::Wasm32 | Architecture::Wasm64
    ) {
        if triple.operating_system == OperatingSystem::Emscripten || has_token(tokens, "emscripten")
        {
            return TargetOs::Emscripten;
        }
        if matches!(
            triple.operating_system,
            OperatingSystem::Wasi | OperatingSystem::WasiP1 | OperatingSystem::WasiP2
        ) || tokens.iter().any(|t| t.starts_with("wasi"))
        {
            return TargetOs::Wasi;
        }
        return TargetOs::WasmFreestanding;
    }

    // 3. OpenHarmony & Android (distinguished via Environment on Linux-kernel targets)
    if triple.environment == Environment::Ohos || has_token(tokens, "ohos") {
        return TargetOs::Ohos;
    }
    if matches!(
        triple.environment,
        Environment::Android | Environment::Androideabi
    ) || has_token(tokens, "android")
        || has_token(tokens, "androideabi")
    {
        return TargetOs::Android;
    }

    // 4. Console / handheld vendors
    if triple.vendor == Vendor::Nintendo
        || has_token(tokens, "nintendo")
        || has_token(tokens, "sony")
        || has_token(tokens, "horizon")
        || has_token(tokens, "vex")
    {
        return TargetOs::Console;
    }

    // 5. Typed `target_lexicon::OperatingSystem` matching first
    match triple.operating_system {
        OperatingSystem::Linux => return TargetOs::Linux,
        OperatingSystem::Darwin(_) | OperatingSystem::MacOSX(_) => return TargetOs::MacOs,
        OperatingSystem::IOS(_) => return TargetOs::Ios,
        OperatingSystem::TvOS(_) => return TargetOs::TvOs,
        OperatingSystem::WatchOS(_) => return TargetOs::WatchOs,
        OperatingSystem::VisionOS(_) => return TargetOs::VisionOs,
        OperatingSystem::Windows => return TargetOs::Windows,
        OperatingSystem::Cygwin => return TargetOs::Cygwin,
        OperatingSystem::Freebsd => return TargetOs::FreeBsd,
        OperatingSystem::Netbsd => return TargetOs::NetBsd,
        OperatingSystem::Openbsd => return TargetOs::OpenBsd,
        OperatingSystem::Dragonfly => return TargetOs::DragonFly,
        OperatingSystem::Illumos => return TargetOs::Illumos,
        OperatingSystem::Solaris => return TargetOs::Solaris,
        OperatingSystem::Aix => return TargetOs::Aix,
        OperatingSystem::Fuchsia => return TargetOs::Fuchsia,
        OperatingSystem::Redox => return TargetOs::Redox,
        OperatingSystem::Haiku => return TargetOs::Haiku,
        OperatingSystem::Hurd => return TargetOs::Hurd,
        OperatingSystem::L4re => return TargetOs::L4Re,
        OperatingSystem::VxWorks => return TargetOs::VxWorks,
        OperatingSystem::Espidf => return TargetOs::EspIdf,
        OperatingSystem::Hermit => return TargetOs::Hermit,
        OperatingSystem::SolidAsp3 => return TargetOs::SolidAsp3,
        OperatingSystem::Uefi => return TargetOs::Uefi,
        OperatingSystem::None_ => return TargetOs::BareMetal,
        _ => {}
    }

    // 6. Exact `-`-split token fallback for newest OSes not yet in `target-lexicon 0.13`
    for &tok in tokens.iter().skip(1) {
        match tok {
            "cygwin" => return TargetOs::Cygwin,
            "uefi" => return TargetOs::Uefi,
            "espidf" => return TargetOs::EspIdf,
            "vxworks" => return TargetOs::VxWorks,
            "nuttx" => return TargetOs::NuttX,
            "hermit" => return TargetOs::Hermit,
            "trusty" => return TargetOs::Trusty,
            "rtems" => return TargetOs::Rtems,
            "teeos" => return TargetOs::TeeOs,
            "solid_asp3" => return TargetOs::SolidAsp3,
            "lynxos178" | "lynxos" => return TargetOs::LynxOs,
            "helenos" => return TargetOs::HelenOs,
            "managarm" => return TargetOs::Managarm,
            "l4re" => return TargetOs::L4Re,
            "nto" => return TargetOs::Qnx,
            "hurd" => return TargetOs::Hurd,
            "haiku" => return TargetOs::Haiku,
            "aix" => return TargetOs::Aix,
            "illumos" => return TargetOs::Illumos,
            "solaris" => return TargetOs::Solaris,
            "fuchsia" => return TargetOs::Fuchsia,
            "redox" => return TargetOs::Redox,
            "none" | "elf" | "freestanding" => return TargetOs::BareMetal,
            _ if tok.starts_with("qnx") => return TargetOs::Qnx,
            _ if tok.starts_with("rtems") => return TargetOs::Rtems,
            _ => {}
        }
    }

    TargetOs::Other
}

fn resolve_libc(os: TargetOs, triple: &Triple, tokens: &[&str]) -> Libc {
    match os {
        TargetOs::Android => Libc::Bionic,
        TargetOs::Ohos => Libc::Ohos,
        TargetOs::Windows => {
            if triple.environment == Environment::Msvc || has_token(tokens, "msvc") {
                Libc::Msvc
            } else if triple.environment == Environment::GnuLlvm || has_token(tokens, "gnullvm") {
                Libc::Ucrt
            } else {
                Libc::Msvcrt
            }
        }
        TargetOs::Linux => match triple.environment {
            Environment::Musl
            | Environment::Musleabi
            | Environment::Musleabihf
            | Environment::Muslabi64 => Libc::Musl,
            Environment::Uclibc | Environment::Uclibceabi | Environment::Uclibceabihf => {
                Libc::Uclibc
            }
            Environment::Gnu
            | Environment::Gnueabi
            | Environment::Gnueabihf
            | Environment::Gnuabi64
            | Environment::Gnux32
            | Environment::GnuIlp32 => Libc::Glibc,
            _ => {
                let last = tokens.last().copied().unwrap_or("");
                if last.starts_with("musl") {
                    Libc::Musl
                } else if last.starts_with("uclibc") {
                    Libc::Uclibc
                } else if last.starts_with("gnu") {
                    Libc::Glibc
                } else {
                    Libc::System
                }
            }
        },
        TargetOs::Managarm => Libc::Mlibc,
        TargetOs::L4Re => Libc::Uclibc,
        TargetOs::Hurd => Libc::Glibc,
        TargetOs::EspIdf => Libc::Newlib,
        TargetOs::Wasi => Libc::WasiLibc,
        TargetOs::BareMetal | TargetOs::Uefi | TargetOs::Gpu | TargetOs::WasmFreestanding => {
            Libc::None
        }
        _ => Libc::System,
    }
}

fn expand_shorthand(input: &str) -> Option<&'static str> {
    match input.to_ascii_lowercase().as_str() {
        "msvc" => Some("x86_64-pc-windows-msvc"),
        "mingw" | "gnullvm" => Some("x86_64-pc-windows-gnullvm"),
        "linux" => Some("x86_64-unknown-linux-gnu"),
        "musl" => Some("x86_64-unknown-linux-musl"),
        "macos" | "darwin" => Some("aarch64-apple-darwin"),
        "ios" => Some("aarch64-apple-ios"),
        "ios-sim" => Some("aarch64-apple-ios-sim"),
        "android" => Some("aarch64-linux-android"),
        "ohos" | "openharmony" => Some("aarch64-unknown-linux-ohos"),
        "wasm" | "wasi" => Some("wasm32-wasip1"),
        _ => None,
    }
}

fn extract_qualifiers(input: &str) -> (String, TargetQualifier) {
    let mut qualifier = TargetQualifier::default();
    let mut base = input.to_string();

    // glibc baseline suffix: `<triple>.<major>.<minor>` (e.g. `x86_64-unknown-linux-gnu.2.31`).
    if let Some((left, minor)) = base.rsplit_once(".2.")
        && !minor.is_empty()
        && minor.chars().all(|c| c.is_ascii_digit() || c == '.')
        && left.contains("-linux-gnu")
    {
        qualifier.glibc = Some(format!("2.{minor}"));
        base = left.to_string();
    }

    // Android API suffix: `aarch64-linux-android24` or `armv7a-linux-androideabi24`.
    for marker in ["-linux-androideabi", "-linux-android"] {
        if let Some(pos) = base.find(marker) {
            let after_idx = pos + marker.len();
            let suffix = &base[after_idx..];
            if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(api) = suffix.parse::<u32>() {
                    qualifier.android_api = Some(api);
                    base.truncate(after_idx);
                }
                break;
            }
        }
    }

    // Apple deployment version suffix: `aarch64-apple-ios16.0`, `aarch64-apple-darwin23.0`,
    // `aarch64-apple-ios16.0-simulator` / `aarch64-apple-ios16.0-sim`.
    for os_marker in [
        "-apple-ios",
        "-apple-darwin",
        "-apple-tvos",
        "-apple-watchos",
        "-apple-visionos",
    ] {
        if let Some(pos) = base.find(os_marker) {
            let after_idx = pos + os_marker.len();
            let rest = &base[after_idx..];
            if rest.starts_with(|c: char| c.is_ascii_digit()) {
                let ver_end = rest
                    .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                    .unwrap_or(rest.len());
                let ver = &rest[..ver_end];
                let tail = &rest[ver_end..];
                if !ver.is_empty() && (tail.is_empty() || tail.starts_with('-')) {
                    qualifier.min_os_version = Some(ver.to_string());
                    let normalized_tail = if tail == "-simulator" { "-sim" } else { tail };
                    base = format!("{}{}", &base[..after_idx], normalized_tail);
                }
                break;
            }
        }
    }

    (base, qualifier)
}

fn normalize_to_rust_triple(base: &str) -> String {
    // Exact GNU / LLVM / MS alias table first.
    match base {
        // GNU/GCC Linux triples (missing `-unknown-` or using `-none-linux-`)
        "x86_64-linux-gnu" => return "x86_64-unknown-linux-gnu".to_string(),
        "x86_64-linux-musl" => return "x86_64-unknown-linux-musl".to_string(),
        "aarch64-linux-gnu" | "aarch64-none-linux-gnu" => {
            return "aarch64-unknown-linux-gnu".to_string();
        }
        "aarch64-linux-musl" => return "aarch64-unknown-linux-musl".to_string(),
        "arm-linux-gnueabihf" | "arm-none-linux-gnueabihf" | "armv7l-linux-gnueabihf" => {
            return "armv7-unknown-linux-gnueabihf".to_string();
        }
        "arm-linux-gnueabi" | "arm-none-linux-gnueabi" => {
            return "armv7-unknown-linux-gnueabi".to_string();
        }
        "arm-linux-musleabihf" => return "armv7-unknown-linux-musleabihf".to_string(),
        "i686-linux-gnu" => return "i686-unknown-linux-gnu".to_string(),
        "i686-linux-musl" => return "i686-unknown-linux-musl".to_string(),
        "riscv64-linux-gnu" | "riscv64-unknown-linux-gnu" => {
            return "riscv64gc-unknown-linux-gnu".to_string();
        }
        "riscv64-linux-musl" | "riscv64-unknown-linux-musl" => {
            return "riscv64gc-unknown-linux-musl".to_string();
        }
        "loongarch64-linux-gnu" => return "loongarch64-unknown-linux-gnu".to_string(),
        "loongarch64-linux-musl" => return "loongarch64-unknown-linux-musl".to_string(),
        "powerpc64le-linux-gnu" => return "powerpc64le-unknown-linux-gnu".to_string(),
        "s390x-linux-gnu" => return "s390x-unknown-linux-gnu".to_string(),

        // Windows MSVC LLVM/MS/Zig shorthand variants
        "x86_64-windows-msvc" | "x64-pc-windows-msvc" => {
            return "x86_64-pc-windows-msvc".to_string();
        }
        "aarch64-windows-msvc" | "arm64-pc-windows-msvc" => {
            return "aarch64-pc-windows-msvc".to_string();
        }
        "i686-windows-msvc" | "x86-pc-windows-msvc" | "x86-windows-msvc" => {
            return "i686-pc-windows-msvc".to_string();
        }

        // Windows MinGW / LLVM-MinGW / Zig triples
        "x86_64-w64-mingw32" | "x86_64-w64-windows-gnu" => {
            return "x86_64-pc-windows-gnullvm".to_string();
        }
        "x86_64-windows-gnu" => return "x86_64-pc-windows-gnu".to_string(),
        "aarch64-w64-mingw32"
        | "aarch64-w64-windows-gnu"
        | "aarch64-windows-gnu"
        | "arm64-pc-windows-gnullvm" => {
            return "aarch64-pc-windows-gnullvm".to_string();
        }
        "i686-w64-mingw32" | "i686-w64-windows-gnu" => {
            return "i686-pc-windows-gnullvm".to_string();
        }
        "x86-windows-gnu" | "i686-windows-gnu" => return "i686-pc-windows-gnu".to_string(),
        "armv7-w64-mingw32" | "armv7-w64-windows-gnu" => {
            return "armv7-pc-windows-gnullvm".to_string();
        }

        // Apple LLVM `arm64` & Zig `macos`/`ios` aliases
        "arm64-apple-darwin" | "aarch64-macos" => return "aarch64-apple-darwin".to_string(),
        "x86_64-macos" => return "x86_64-apple-darwin".to_string(),
        "arm64-apple-ios" | "aarch64-ios" => return "aarch64-apple-ios".to_string(),
        "arm64-apple-ios-sim"
        | "arm64-apple-ios-simulator"
        | "aarch64-apple-ios-simulator"
        | "aarch64-ios-simulator" => {
            return "aarch64-apple-ios-sim".to_string();
        }
        "x86_64-ios-simulator" => return "x86_64-apple-ios-sim".to_string(),

        // Zig BSD / WASM / UEFI / bare-metal triples
        "x86_64-freebsd" => return "x86_64-unknown-freebsd".to_string(),
        "aarch64-freebsd" => return "aarch64-unknown-freebsd".to_string(),
        "x86_64-netbsd" => return "x86_64-unknown-netbsd".to_string(),
        "aarch64-netbsd" => return "aarch64-unknown-netbsd".to_string(),
        "x86_64-openbsd" => return "x86_64-unknown-openbsd".to_string(),
        "aarch64-openbsd" => return "aarch64-unknown-openbsd".to_string(),
        "wasm32-freestanding" => return "wasm32-unknown-unknown".to_string(),
        "wasm64-freestanding" => return "wasm64-unknown-unknown".to_string(),
        "wasm32-wasi" => return "wasm32-wasip1".to_string(),
        "wasm32-emscripten" => return "wasm32-unknown-emscripten".to_string(),
        "x86_64-uefi-msvc" => return "x86_64-unknown-uefi".to_string(),
        "aarch64-uefi-msvc" => return "aarch64-unknown-uefi".to_string(),
        "x86-uefi-msvc" => return "i686-unknown-uefi".to_string(),
        "aarch64-freestanding-none" => return "aarch64-unknown-none".to_string(),
        "riscv64-freestanding-none" => return "riscv64gc-unknown-none-elf".to_string(),

        // Linux x86 Zig alias (`x86` instead of `i686`)
        "x86-linux-gnu" => return "i686-unknown-linux-gnu".to_string(),
        "x86-linux-musl" => return "i686-unknown-linux-musl".to_string(),
        "x86-linux-android" => return "i686-linux-android".to_string(),

        // Android Clang `armv7a` alias
        "armv7a-linux-androideabi" => return "armv7-linux-androideabi".to_string(),

        // OpenHarmony shorthand
        "aarch64-linux-ohos" => return "aarch64-unknown-linux-ohos".to_string(),
        "armv7-linux-ohos" => return "armv7-unknown-linux-ohos".to_string(),
        "x86_64-linux-ohos" => return "x86_64-unknown-linux-ohos".to_string(),

        // Bare-metal GCC shorthand (only lossless 1:1 mappings; keep generic multilib
        // triples like `arm-none-eabi` / `riscv-none-elf` intact without guessing an MCU).
        "aarch64-none-elf" => return "aarch64-unknown-none".to_string(),
        _ => {}
    }

    base.to_string()
}

fn parse_lexicon_triple(canonical: &str) -> Result<Triple, String> {
    if let Ok(triple) = Triple::from_str(canonical) {
        return Ok(triple);
    }

    // Handle valid Rust target triples whose newest arch/vendor/os/env tokens
    // are not yet present in `target-lexicon 0.13` (e.g. `*-apple-visionos-sim`,
    // `*-linux-pauthtest`, `*-managarm-mlibc`, `*-vex-v5`, `*-solid_asp3`,
    // `*-cygwin`, `*-win7-windows-*`, `*-uwp-windows-*`, `*-none-eabihf`, etc.).
    let parts: Vec<&str> = canonical.split('-').collect();
    if parts.len() < 2 {
        return Err(format!(
            "expected `<arch>-<os>` target triple, got `{canonical}`"
        ));
    }

    let arch = parse_arch_best_effort(parts[0])
        .ok_or_else(|| format!("unrecognized architecture `{}`", parts[0]))?;

    let mut triple = Triple::unknown();
    triple.architecture = arch;

    // Best-effort vendor / OS / environment detection from remaining tokens.
    let rest = &parts[1..];
    for (idx, &tok) in rest.iter().enumerate() {
        if idx == 0
            && let Ok(v) = Vendor::from_str(tok)
            && v != Vendor::Unknown
        {
            triple.vendor = v;
            continue;
        }
        if let Some(os) = parse_os_best_effort(tok) {
            triple.operating_system = os;
            continue;
        }
        if let Some(env) = parse_env_best_effort(tok) {
            triple.environment = env;
        }
    }

    // Handle 2-token bare-metal triples like `thumbv7em-none-eabi` or `avr-none`.
    if rest.contains(&"none") && triple.operating_system == OperatingSystem::Unknown {
        triple.operating_system = OperatingSystem::None_;
    }

    Ok(triple)
}

fn parse_arch_best_effort(tok: &str) -> Option<Architecture> {
    if let Ok(a) = Architecture::from_str(tok)
        && a != Architecture::Unknown
    {
        return Some(a);
    }
    // Map Rust-specific CPU sub-variants to their closest `target_lexicon::Architecture`.
    let mapped = if tok.starts_with("aarch64") || tok.starts_with("arm64") {
        "aarch64"
    } else if tok.starts_with("armeb") {
        "armeb"
    } else if tok.starts_with("armv") || tok.starts_with("arm") {
        "armv7"
    } else if tok.starts_with("thumbv") || tok.starts_with("thumb") {
        "thumbv7em"
    } else if tok.starts_with("riscv64") {
        "riscv64gc"
    } else if tok.starts_with("riscv32") || tok == "riscv" {
        "riscv32imac"
    } else if tok.starts_with("x86_64") {
        "x86_64"
    } else if tok.starts_with("i386") || tok.starts_with("i586") || tok.starts_with("i686") {
        "i686"
    } else if tok.starts_with("mips64el") {
        "mips64el"
    } else if tok.starts_with("mips64") {
        "mips64"
    } else if tok.starts_with("mipsel") {
        "mipsel"
    } else if tok.starts_with("mips") {
        "mips"
    } else if tok.starts_with("powerpc64le") {
        "powerpc64le"
    } else if tok.starts_with("powerpc64") {
        "powerpc64"
    } else if tok.starts_with("powerpc") {
        "powerpc"
    } else if tok.starts_with("loongarch64") {
        "loongarch64"
    } else if tok.starts_with("sparcv9") || tok.starts_with("sparc64") {
        "sparc64"
    } else if tok.starts_with("sparc") {
        "sparc"
    } else if tok.starts_with("wasm32") {
        "wasm32"
    } else if tok.starts_with("wasm64") {
        "wasm64"
    } else if tok.starts_with("xtensa") {
        "xtensa"
    } else if tok.starts_with("avr") {
        "avr"
    } else if tok.starts_with("bpf") {
        "bpfel"
    } else if tok.starts_with("nvptx") {
        "nvptx64"
    } else if tok.starts_with("amdgcn") {
        "amdgcn"
    } else if tok.starts_with("loongarch32")
        || tok.starts_with("csky")
        || tok.starts_with("hexagon")
        || tok.starts_with("m68k")
        || tok.starts_with("msp430")
        || tok.starts_with("s390x")
        || tok.starts_with("spirv")
    {
        return Some(Architecture::Unknown);
    } else {
        return None;
    };

    Architecture::from_str(mapped).ok()
}

fn parse_os_best_effort(tok: &str) -> Option<OperatingSystem> {
    if let Ok(os) = OperatingSystem::from_str(tok)
        && os != OperatingSystem::Unknown
    {
        return Some(os);
    }
    match tok {
        "linux" => Some(OperatingSystem::Linux),
        "windows" => Some(OperatingSystem::Windows),
        "darwin" => Some(OperatingSystem::Darwin(None)),
        "ios" => Some(OperatingSystem::IOS(None)),
        "tvos" => Some(OperatingSystem::TvOS(None)),
        "watchos" => Some(OperatingSystem::WatchOS(None)),
        "visionos" => Some(OperatingSystem::VisionOS(None)),
        "freebsd" => Some(OperatingSystem::Freebsd),
        "netbsd" => Some(OperatingSystem::Netbsd),
        "openbsd" => Some(OperatingSystem::Openbsd),
        "dragonfly" => Some(OperatingSystem::Dragonfly),
        "wasi" | "wasip1" | "wasip2" | "wasip3" => Some(OperatingSystem::Wasi),
        "none" | "uefi" => Some(OperatingSystem::None_),
        _ => None,
    }
}

fn parse_env_best_effort(tok: &str) -> Option<Environment> {
    if let Ok(env) = Environment::from_str(tok)
        && env != Environment::Unknown
    {
        return Some(env);
    }
    if tok.starts_with("gnu") {
        Some(Environment::Gnu)
    } else if tok.starts_with("musl") {
        Some(Environment::Musl)
    } else if tok.starts_with("msvc") {
        Some(Environment::Msvc)
    } else if tok.starts_with("ohos") {
        Some(Environment::Ohos)
    } else if tok.starts_with("android") {
        Some(Environment::Android)
    } else if tok == "sim" {
        Some(Environment::Sim)
    } else if tok == "macabi" {
        Some(Environment::Macabi)
    } else {
        None
    }
}
