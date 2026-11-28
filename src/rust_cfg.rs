//! On-demand derivation of hardware properties (`endian`, `pointer_width`) and
//! Rust `#[cfg(target_* = "...")]` metadata ([`RustCfg`]).
//!
//! Kept decoupled from [`Target`]'s stored fields so [`Target`] remains a
//! compact, language-agnostic cross-compilation target (~64 bytes).

use target_lexicon::{Architecture, Endianness, Environment, PointerWidth, Triple, Vendor};

use crate::{RustCfg, TargetFamily, TargetOs};

pub(crate) fn has_token(tokens: &[&str], expected: &str) -> bool {
    tokens.contains(&expected)
}

/// Zero-allocation, `const`-compatible exact `-`-delimited token check on a triple string.
pub(crate) const fn has_token_str(canonical: &str, expected: &str) -> bool {
    let bytes = canonical.as_bytes();
    let exp = expected.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i <= bytes.len() {
        if i == bytes.len() || bytes[i] == b'-' {
            if i - start == exp.len() {
                let mut j = 0;
                let mut eq = true;
                while j < exp.len() {
                    if bytes[start + j] != exp[j] {
                        eq = false;
                        break;
                    }
                    j += 1;
                }
                if eq {
                    return true;
                }
            }
            start = i + 1;
        }
        i += 1;
    }
    false
}

/// Zero-allocation, `const`-compatible `TargetFamily` resolution.
pub(crate) const fn resolve_families_str(os: TargetOs, canonical: &str) -> &'static [TargetFamily] {
    match os {
        TargetOs::Windows => &[TargetFamily::Windows],
        TargetOs::Emscripten => &[TargetFamily::Unix, TargetFamily::Wasm],
        TargetOs::Wasi => &[TargetFamily::Wasm],
        TargetOs::WasmFreestanding => {
            // `wasm32-wali-linux-musl` (WebAssembly Linux Interface) has both `unix` and `wasm`.
            if has_token_str(canonical, "linux") || has_token_str(canonical, "wali") {
                &[TargetFamily::Unix, TargetFamily::Wasm]
            } else {
                &[TargetFamily::Wasm]
            }
        }
        TargetOs::Linux
        | TargetOs::Android
        | TargetOs::Ohos
        | TargetOs::MacOs
        | TargetOs::Ios
        | TargetOs::TvOs
        | TargetOs::WatchOs
        | TargetOs::VisionOs
        | TargetOs::FreeBsd
        | TargetOs::NetBsd
        | TargetOs::OpenBsd
        | TargetOs::DragonFly
        | TargetOs::Illumos
        | TargetOs::Solaris
        | TargetOs::Aix
        | TargetOs::Fuchsia
        | TargetOs::Redox
        | TargetOs::Haiku
        | TargetOs::Hurd
        | TargetOs::Qnx
        | TargetOs::Cygwin
        | TargetOs::VxWorks
        | TargetOs::EspIdf
        | TargetOs::NuttX
        | TargetOs::L4Re
        | TargetOs::Managarm
        | TargetOs::Rtems
        | TargetOs::LynxOs => &[TargetFamily::Unix],
        TargetOs::Console => {
            // Nintendo 3DS & Sony Vita ship POSIX/newlib layers and set `target_family = "unix"` in rustc.
            if has_token_str(canonical, "3ds") || has_token_str(canonical, "vita") {
                &[TargetFamily::Unix]
            } else {
                &[]
            }
        }
        TargetOs::Other => {
            if has_token_str(canonical, "qurt") {
                &[TargetFamily::Unix]
            } else {
                &[]
            }
        }
        _ => &[],
    }
}

/// Resolves target byte order (hardware/ABI property reusable across all languages).
pub(crate) fn resolve_endian(triple: &Triple, canonical: &str) -> Endianness {
    let first = canonical.split('-').next().unwrap_or("");
    if first.starts_with("aarch64_be")
        || first.starts_with("armeb")
        || first.starts_with("thumbeb")
        || first.starts_with("s390x")
        || first.starts_with("m68k")
        || first.starts_with("sparc")
        || first.starts_with("bpfeb")
        || (first.starts_with("powerpc") && !first.contains("le"))
        || (first.starts_with("mips") && !first.contains("el"))
    {
        return Endianness::Big;
    }
    triple.endianness().unwrap_or(Endianness::Little)
}

/// Resolves target pointer width in bits (`16`, `32`, or `64`; reusable across all languages).
pub(crate) fn resolve_pointer_width(triple: &Triple, canonical: &str) -> u8 {
    let first = canonical.split('-').next().unwrap_or("");
    let last = canonical.rsplit('-').next().unwrap_or("");
    if first.starts_with("avr") || first.starts_with("msp430") {
        return 16;
    }
    if last.ends_with("x32")
        || last.ends_with("ilp32")
        || first.contains("arm64_32")
        || first.starts_with("loongarch32")
        || first.starts_with("csky")
        || first.starts_with("hexagon")
        || first.starts_with("m68k")
        || first.starts_with("xtensa")
        || first.starts_with("wasm32")
    {
        return 32;
    }
    if first.starts_with("bpf") || first.starts_with("nvptx64") || first.starts_with("amdgcn") {
        return 64;
    }
    match triple.pointer_width() {
        Ok(PointerWidth::U16) => 16,
        Ok(PointerWidth::U32) => 32,
        Ok(PointerWidth::U64) => 64,
        Err(_) => 64,
    }
}

/// Resolves the complete [`RustCfg`] projection for a [`Target`] on demand.
pub(crate) fn resolve_rust_cfg(os: TargetOs, triple: &Triple, canonical: &str) -> RustCfg {
    let tokens: Vec<&str> = canonical.split('-').collect();
    RustCfg {
        arch: resolve_rust_arch(triple, &tokens),
        os: resolve_rust_os(os, &tokens),
        env: resolve_rust_env(os, triple, &tokens),
        abi: resolve_rust_abi(os, triple, &tokens),
        vendor: resolve_rust_vendor(triple, &tokens),
        families: resolve_families_str(os, canonical),
        endian: resolve_endian(triple, canonical),
        pointer_width: resolve_pointer_width(triple, canonical),
    }
}

fn resolve_rust_arch(triple: &Triple, tokens: &[&str]) -> &'static str {
    let first = tokens.first().copied().unwrap_or("");
    if first.starts_with("x86_64") {
        return "x86_64";
    }
    if first.starts_with("i386") || first.starts_with("i586") || first.starts_with("i686") {
        return "x86";
    }
    if first.starts_with("arm64ec") {
        return "arm64ec";
    }
    if first.starts_with("aarch64") || first.starts_with("arm64") {
        return "aarch64";
    }
    if first.starts_with("arm") || first.starts_with("thumb") {
        return "arm";
    }
    if first.starts_with("riscv64") {
        return "riscv64";
    }
    if first.starts_with("riscv32") {
        return "riscv32";
    }
    if first.starts_with("loongarch64") {
        return "loongarch64";
    }
    if first.starts_with("loongarch32") {
        return "loongarch32";
    }
    if first.starts_with("powerpc64") {
        return "powerpc64";
    }
    if first.starts_with("powerpc") {
        return "powerpc";
    }
    if first.starts_with("mipsisa64r6") {
        return "mips64r6";
    }
    if first.starts_with("mipsisa32r6") {
        return "mips32r6";
    }
    if first.starts_with("mips64") {
        return "mips64";
    }
    if first.starts_with("mips32") || first.starts_with("mips") {
        return "mips";
    }
    if first.starts_with("sparc64") || first.starts_with("sparcv9") {
        return "sparc64";
    }
    if first.starts_with("sparc") {
        return "sparc";
    }
    if first.starts_with("wasm32") {
        return "wasm32";
    }
    if first.starts_with("wasm64") {
        return "wasm64";
    }
    if first.starts_with("s390x") {
        return "s390x";
    }
    if first.starts_with("avr") {
        return "avr";
    }
    if first.starts_with("bpf") {
        return "bpf";
    }
    if first.starts_with("csky") {
        return "csky";
    }
    if first.starts_with("hexagon") {
        return "hexagon";
    }
    if first.starts_with("m68k") {
        return "m68k";
    }
    if first.starts_with("msp430") {
        return "msp430";
    }
    if first.starts_with("nvptx64") {
        return "nvptx64";
    }
    if first.starts_with("amdgcn") {
        return "amdgpu";
    }
    if first.starts_with("xtensa") {
        return "xtensa";
    }
    if first.starts_with("spirv") {
        return "spirv";
    }
    match triple.architecture {
        Architecture::X86_64 => "x86_64",
        Architecture::X86_32(_) => "x86",
        Architecture::Aarch64(_) => "aarch64",
        Architecture::Arm(_) => "arm",
        _ => "unknown",
    }
}

fn resolve_rust_os(os: TargetOs, tokens: &[&str]) -> &'static str {
    match os {
        TargetOs::Linux | TargetOs::Ohos => "linux",
        TargetOs::Android => "android",
        TargetOs::MacOs => "macos",
        TargetOs::Ios => "ios",
        TargetOs::TvOs => "tvos",
        TargetOs::WatchOs => "watchos",
        TargetOs::VisionOs => "visionos",
        TargetOs::Windows => "windows",
        TargetOs::Cygwin => "cygwin",
        TargetOs::FreeBsd => "freebsd",
        TargetOs::NetBsd => "netbsd",
        TargetOs::OpenBsd => "openbsd",
        TargetOs::DragonFly => "dragonfly",
        TargetOs::Illumos => "illumos",
        TargetOs::Solaris => "solaris",
        TargetOs::Aix => "aix",
        TargetOs::Fuchsia => "fuchsia",
        TargetOs::Redox => "redox",
        TargetOs::Haiku => "haiku",
        TargetOs::Hurd => "hurd",
        TargetOs::Qnx => {
            if has_token(tokens, "nto") {
                "nto"
            } else {
                "qnx"
            }
        }
        TargetOs::HelenOs => "helenos",
        TargetOs::Managarm => "managarm",
        TargetOs::L4Re => "l4re",
        TargetOs::VxWorks => "vxworks",
        TargetOs::EspIdf => "espidf",
        TargetOs::NuttX => "nuttx",
        TargetOs::Hermit => "hermit",
        TargetOs::Trusty => "trusty",
        TargetOs::Rtems => "rtems",
        TargetOs::TeeOs => "teeos",
        TargetOs::SolidAsp3 => "solid_asp3",
        TargetOs::LynxOs => "lynxos178",
        TargetOs::Wasi => "wasi",
        TargetOs::Emscripten => "emscripten",
        TargetOs::WasmFreestanding => {
            if has_token(tokens, "linux") {
                "linux"
            } else if has_token(tokens, "none") {
                "none"
            } else {
                "unknown"
            }
        }
        TargetOs::Uefi => "uefi",
        TargetOs::BareMetal => {
            if has_token(tokens, "zkvm") {
                "zkvm"
            } else if has_token(tokens, "xous") {
                "xous"
            } else {
                "none"
            }
        }
        TargetOs::Gpu => {
            if has_token(tokens, "cuda") {
                "cuda"
            } else if has_token(tokens, "amdhsa") {
                "amdhsa"
            } else {
                "unknown"
            }
        }
        TargetOs::Console => {
            if has_token(tokens, "3ds")
                || has_token(tokens, "horizon")
                || has_token(tokens, "switch")
            {
                "horizon"
            } else if has_token(tokens, "vita") {
                "vita"
            } else if has_token(tokens, "psp") {
                "psp"
            } else if has_token(tokens, "psx") {
                "psx"
            } else if has_token(tokens, "ps3") {
                "ps3"
            } else if has_token(tokens, "ps4") {
                "ps4"
            } else if has_token(tokens, "ps5") {
                "ps5"
            } else if has_token(tokens, "vex") {
                "vexos"
            } else {
                "none"
            }
        }
        TargetOs::Other => {
            if has_token(tokens, "qurt") {
                "qurt"
            } else if has_token(tokens, "motor") {
                "motor"
            } else {
                "unknown"
            }
        }
    }
}

fn is_apple_simulator(os: TargetOs, triple: &Triple, tokens: &[&str]) -> bool {
    if has_token(tokens, "sim") || triple.environment == Environment::Sim {
        return true;
    }
    if has_token(tokens, "macabi") || triple.environment == Environment::Macabi {
        return false;
    }
    // Historical x86/x86_64 iOS & tvOS targets in rustc are implicitly simulators.
    matches!(os, TargetOs::Ios | TargetOs::TvOs)
        && matches!(tokens.first().copied(), Some("i386" | "x86_64"))
}

fn resolve_rust_env(os: TargetOs, triple: &Triple, tokens: &[&str]) -> &'static str {
    if has_token(tokens, "ohos") {
        return "ohos";
    }
    if has_token(tokens, "macabi") || triple.environment == Environment::Macabi {
        return "macabi";
    }
    if is_apple_simulator(os, triple, tokens) {
        return "sim";
    }
    if has_token(tokens, "sgx") {
        return "sgx";
    }
    if has_token(tokens, "pauthtest") {
        return "musl";
    }
    if has_token(tokens, "vex") && has_token(tokens, "v5") {
        return "v5";
    }
    if has_token(tokens, "wasip1") {
        return "p1";
    }
    if has_token(tokens, "wasip2") {
        return "p2";
    }
    if has_token(tokens, "wasip3") {
        return "p3";
    }
    if has_token(tokens, "relibc") {
        return "relibc";
    }
    if has_token(tokens, "mlibc") {
        return "mlibc";
    }
    if has_token(tokens, "qnx700") {
        return "nto70";
    }
    if has_token(tokens, "qnx710_iosock") {
        return "nto71_iosock";
    }
    if has_token(tokens, "qnx710") {
        return "nto71";
    }
    if has_token(tokens, "qnx800") {
        return "nto80";
    }
    if has_token(tokens, "newlib")
        || tokens.iter().any(|t| t.starts_with("newlib"))
        || has_token(tokens, "3ds")
        || os == TargetOs::EspIdf
        || os == TargetOs::Rtems
    {
        return "newlib";
    }
    if os == TargetOs::Redox {
        return "relibc";
    }
    if os == TargetOs::VxWorks {
        return "gnu";
    }
    if os == TargetOs::Windows {
        return match triple.environment {
            Environment::Msvc => "msvc",
            Environment::Gnu | Environment::GnuLlvm => "gnu",
            _ if has_token(tokens, "msvc") => "msvc",
            _ if has_token(tokens, "gnu") || has_token(tokens, "gnullvm") => "gnu",
            _ => "",
        };
    }
    if matches!(
        os,
        TargetOs::Linux | TargetOs::Hurd | TargetOs::L4Re | TargetOs::WasmFreestanding
    ) {
        let last = tokens.last().copied().unwrap_or("");
        if last.starts_with("musl") {
            return "musl";
        }
        if last.starts_with("uclibc") {
            return "uclibc";
        }
        if last.starts_with("gnu") {
            return "gnu";
        }
    }
    ""
}

fn resolve_rust_abi(os: TargetOs, triple: &Triple, tokens: &[&str]) -> &'static str {
    let first = tokens.first().copied().unwrap_or("");
    let last = tokens.last().copied().unwrap_or("");
    if os == TargetOs::Windows && has_token(tokens, "gnullvm") {
        return "llvm";
    }
    if has_token(tokens, "macabi") || triple.environment == Environment::Macabi {
        return "macabi";
    }
    if is_apple_simulator(os, triple, tokens) {
        return "sim";
    }
    if has_token(tokens, "pauthtest") {
        return "pauthtest";
    }
    if has_token(tokens, "vex") && has_token(tokens, "v5") {
        return "eabihf";
    }
    if has_token(tokens, "3ds") {
        return "eabihf";
    }
    if os == TargetOs::FreeBsd && matches!(first, "armv6" | "armv7") {
        return "eabihf";
    }
    if matches!(os, TargetOs::Ohos | TargetOs::Trusty) && first.starts_with("armv7") {
        return "eabi";
    }
    if has_token(tokens, "softfloat") {
        return "softfloat";
    }
    if last.ends_with("spe") {
        return "spe";
    }
    if has_token(tokens, "uwp") {
        return "uwp";
    }
    if has_token(tokens, "fortanix") {
        return "fortanix";
    }
    if last.ends_with("abiv2hf") {
        return "abiv2hf";
    }
    if last.ends_with("abiv2") {
        return "abiv2";
    }
    if last.ends_with("eabihf") {
        return "eabihf";
    }
    if last.ends_with("eabi") {
        return "eabi";
    }
    if last.ends_with("x32") {
        return "x32";
    }
    if last.ends_with("abi64") || (first == "mips64" && has_token(tokens, "openwrt")) {
        return "abi64";
    }
    if first.starts_with("riscv32e") {
        return "ilp32e";
    }
    if last.ends_with("ilp32") {
        return "ilp32";
    }
    if first == "sparc" && os == TargetOs::Linux {
        return "v8plus";
    }
    if first.starts_with("powerpc64") {
        if os == TargetOs::Aix {
            return "vec-default";
        }
        if first == "powerpc64le"
            || last.ends_with("elfv2")
            || matches!(os, TargetOs::FreeBsd | TargetOs::OpenBsd)
            || last.starts_with("musl")
        {
            return "elfv2";
        }
        if matches!(os, TargetOs::Linux | TargetOs::VxWorks) || has_token(tokens, "ps3") {
            return "elfv1";
        }
    }
    if has_token(tokens, "elfv2") {
        return "elfv2";
    }
    if has_token(tokens, "elfv1") {
        return "elfv1";
    }
    if has_token(tokens, "vec") {
        return "vec";
    }
    ""
}

fn resolve_rust_vendor(triple: &Triple, tokens: &[&str]) -> &'static str {
    let first = tokens.first().copied().unwrap_or("");
    if has_token(tokens, "apple") || triple.vendor == Vendor::Apple {
        return "apple";
    }
    if has_token(tokens, "pc") || triple.vendor == Vendor::Pc {
        return "pc";
    }
    if has_token(tokens, "uwp") || triple.vendor == Vendor::Uwp {
        return "uwp";
    }
    if has_token(tokens, "win7") {
        return "win7";
    }
    if has_token(tokens, "sun") {
        return "sun";
    }
    if has_token(tokens, "ibm") {
        return "ibm";
    }
    if has_token(tokens, "nvidia") {
        return "nvidia";
    }
    if has_token(tokens, "amd") {
        return "amd";
    }
    if has_token(tokens, "wrs") {
        return "wrs";
    }
    if has_token(tokens, "esp")
        || (first.starts_with("xtensa") && tokens.iter().any(|t| t.starts_with("esp32")))
    {
        return "espressif";
    }
    if has_token(tokens, "sony") {
        return "sony";
    }
    if has_token(tokens, "nintendo") {
        return "nintendo";
    }
    if has_token(tokens, "kmc") {
        return "kmc";
    }
    if has_token(tokens, "fortanix") {
        return "fortanix";
    }
    if has_token(tokens, "mti") {
        return "mti";
    }
    if has_token(tokens, "vex") {
        return "vex";
    }
    if has_token(tokens, "openwrt") {
        return "openwrt";
    }
    if has_token(tokens, "risc0") {
        return "risc0";
    }
    if has_token(tokens, "unikraft") {
        return "unikraft";
    }
    "unknown"
}
