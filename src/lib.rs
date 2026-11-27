//! `xtarget` — Cross-toolchain target triple normalization and metadata mapping.
//!
//! Built on top of [`target_lexicon`], `xtarget` accepts Rust, LLVM/Clang, and
//! GNU/GCC target triples (plus optional version suffixes such as `.2.31` for
//! glibc, `android24` for Android API levels, and `ios16.0` for Apple
//! deployment targets), normalizes them into a single [`Target`], and exposes
//! orthogonal OS / libc / SDK / toolchain metadata for Cargo, Clang/LLD, GCC,
//! CMake, Go, Debian, Alpine, MSVC, Apple, Android, and OpenHarmony.

pub mod mapping;
pub mod parse;
pub mod rust_cfg;

use std::fmt;
use std::str::FromStr;

pub use target_lexicon::{
    Architecture, BinaryFormat, Endianness, Environment, OperatingSystem, PointerWidth, Triple,
    Vendor,
};

/// Precise target operating system classification (lossless across Rust targets).
///
/// Grouped by OS family rather than compiler/sysroot routing so no target
/// distinction is lost (for example, `iOS` / `tvOS` / `watchOS` / `visionOS`
/// remain distinct even though all are Apple Darwin-based systems).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TargetOs {
    // --- Linux & Linux-ABI mobile/IoT platforms ---
    /// Standard desktop/server/embedded Linux (`*-linux-gnu`, `*-linux-musl`, `*-linux-uclibc`).
    Linux,
    /// Google Android (`*-linux-android`, `*-linux-androideabi`).
    Android,
    /// OpenHarmony standard system / HarmonyOS NEXT (`*-linux-ohos`).
    Ohos,

    // --- Apple Darwin platforms ---
    /// Apple macOS (`*-apple-darwin`).
    MacOs,
    /// Apple iOS, iOS Simulator, and Mac Catalyst (`*-apple-ios*`).
    Ios,
    /// Apple tvOS and tvOS Simulator (`*-apple-tvos*`).
    TvOs,
    /// Apple watchOS and watchOS Simulator (`*-apple-watchos*`).
    WatchOs,
    /// Apple visionOS and visionOS Simulator (`*-apple-visionos*`).
    VisionOs,

    // --- Windows & POSIX-on-Windows ---
    /// Microsoft Windows (`*-windows-msvc`, `*-windows-gnullvm`, `*-windows-gnu`, UWP, Win7).
    Windows,
    /// Cygwin POSIX compatibility layer on Windows (`*-pc-cygwin`).
    Cygwin,

    // --- BSD family ---
    /// FreeBSD (`*-unknown-freebsd`).
    FreeBsd,
    /// NetBSD (`*-unknown-netbsd*`).
    NetBsd,
    /// OpenBSD (`*-unknown-openbsd`).
    OpenBsd,
    /// DragonFly BSD (`*-unknown-dragonfly`).
    DragonFly,

    // --- Other Unix / POSIX / microkernel OSes ---
    /// illumos (`*-unknown-illumos`).
    Illumos,
    /// Oracle Solaris (`*-pc-solaris`, `*-sun-solaris`).
    Solaris,
    /// IBM AIX (`*-ibm-aix`).
    Aix,
    /// Google Fuchsia (`*-unknown-fuchsia`).
    Fuchsia,
    /// Redox OS (`*-unknown-redox`).
    Redox,
    /// Haiku OS (`*-unknown-haiku`).
    Haiku,
    /// GNU Hurd (`*-unknown-hurd-gnu`).
    Hurd,
    /// BlackBerry QNX Neutrino (`*-nto-qnx*`).
    Qnx,
    /// HelenOS microkernel (`*-unknown-helenos`).
    HelenOs,
    /// Managarm microkernel (`*-unknown-managarm-mlibc`).
    Managarm,
    /// L4Re microkernel (`*-unknown-l4re-uclibc`).
    L4Re,

    // --- RTOS & embedded OSes ---
    /// Wind River VxWorks (`*-wrs-vxworks*`).
    VxWorks,
    /// Espressif ESP-IDF (`*-esp-espidf`).
    EspIdf,
    /// Apache NuttX RTOS (`*-nuttx-*`).
    NuttX,
    /// Hermit unikernel (`*-unknown-hermit`).
    Hermit,
    /// Android Trusty TEE (`*-unknown-trusty`).
    Trusty,
    /// RTEMS real-time OS (`*-unknown-rtems*`).
    Rtems,
    /// OpenHarmony TEEOS (`*-unknown-teeos`).
    TeeOs,
    /// KMC SOLID / TOPPERS ASP3 (`*-kmc-solid_asp3*`).
    SolidAsp3,
    /// LynxOS real-time OS (`*-lynx-lynxos*`).
    LynxOs,

    // --- WebAssembly runtimes ---
    /// WebAssembly System Interface (`wasm32-wasip1`, `wasm32-wasip2`, `wasm32-wasip3`).
    Wasi,
    /// Emscripten WebAssembly runtime (`wasm32-unknown-emscripten`).
    Emscripten,
    /// Freestanding WebAssembly with no host OS (`wasm32-unknown-unknown`, `wasm64-unknown-unknown`).
    WasmFreestanding,

    // --- Firmware, bare-metal, GPU, and consoles ---
    /// Unified Extensible Firmware Interface (`*-unknown-uefi`).
    Uefi,
    /// Bare-metal `no_std` targets (`*-none-eabi*`, `*-unknown-none*`, `avr-none`).
    BareMetal,
    /// GPU compute shaders/kernels (`nvptx64-nvidia-cuda`, `amdgcn-amd-amdhsa`).
    Gpu,
    /// Game consoles and handheld SDKs (Nintendo Switch/3DS, PlayStation, VEX V5).
    Console,

    // --- Fallback ---
    /// Niche or custom target OS not covered by the variants above.
    Other,
}

impl TargetOs {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Android => "android",
            Self::Ohos => "ohos",
            Self::MacOs => "macos",
            Self::Ios => "ios",
            Self::TvOs => "tvos",
            Self::WatchOs => "watchos",
            Self::VisionOs => "visionos",
            Self::Windows => "windows",
            Self::Cygwin => "cygwin",
            Self::FreeBsd => "freebsd",
            Self::NetBsd => "netbsd",
            Self::OpenBsd => "openbsd",
            Self::DragonFly => "dragonfly",
            Self::Illumos => "illumos",
            Self::Solaris => "solaris",
            Self::Aix => "aix",
            Self::Fuchsia => "fuchsia",
            Self::Redox => "redox",
            Self::Haiku => "haiku",
            Self::Hurd => "hurd",
            Self::Qnx => "qnx",
            Self::HelenOs => "helenos",
            Self::Managarm => "managarm",
            Self::L4Re => "l4re",
            Self::VxWorks => "vxworks",
            Self::EspIdf => "espidf",
            Self::NuttX => "nuttx",
            Self::Hermit => "hermit",
            Self::Trusty => "trusty",
            Self::Rtems => "rtems",
            Self::TeeOs => "teeos",
            Self::SolidAsp3 => "solid_asp3",
            Self::LynxOs => "lynxos",
            Self::Wasi => "wasi",
            Self::Emscripten => "emscripten",
            Self::WasmFreestanding => "wasm",
            Self::Uefi => "uefi",
            Self::BareMetal => "bare-metal",
            Self::Gpu => "gpu",
            Self::Console => "console",
            Self::Other => "other",
        }
    }
}

/// Rust `#[cfg(target_family = "...")]` family classification.
///
/// Mirrors Rust's multi-valued `target_family` model: a target may belong to
/// zero families (e.g. bare-metal, UEFI), one family (e.g. `Unix`, `Windows`,
/// `Wasm`), or multiple families simultaneously (e.g. `wasm32-unknown-emscripten`
/// belongs to both `Unix` and `Wasm`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TargetFamily {
    /// `target_family = "unix"` (`#[cfg(unix)]`).
    Unix,
    /// `target_family = "windows"` (`#[cfg(windows)]`).
    Windows,
    /// `target_family = "wasm"` (`#[cfg(target_family = "wasm")]`).
    Wasm,
}

impl TargetFamily {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unix => "unix",
            Self::Windows => "windows",
            Self::Wasm => "wasm",
        }
    }
}

/// C standard library / runtime family for a [`Target`].
///
/// Divided by **binary compatibility and sysroot source** rather than kernel:
/// - **Linux / Linux-ABI**: distinct variants (`Glibc`, `Musl`, `Uclibc`, `Bionic`, `Ohos`)
///   because they use incompatible dynamic linkers, headers, and symbol versions.
/// - **Windows**: distinct CRT variants (`Msvc`, `Ucrt`, `Msvcrt`) corresponding to
///   MSVC CRT, LLVM-MinGW UCRT, and legacy MinGW `msvcrt.dll`.
/// - **Embedded / WASI / microkernels**: explicit libc (`Newlib`, `WasiLibc`, `Mlibc`).
/// - **Single-libc OSes**: `System` for OSes that ship one canonical built-in libc
///   (Apple `libSystem`, FreeBSD/NetBSD/OpenBSD libc, Solaris/illumos, AIX, Haiku, etc.).
/// - **No C runtime**: `None` for bare-metal, UEFI, GPU, and freestanding WebAssembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Libc {
    // --- Linux / Linux-ABI ---
    /// GNU C Library (`*-linux-gnu*`, `*-hurd-gnu`), versioned by glibc baseline (e.g. `2.31`).
    Glibc,
    /// Upstream musl libc (`*-linux-musl*`), suitable for static linking (Alpine sysroot).
    Musl,
    /// uClibc-ng (`*-linux-uclibc*`, `*-l4re-uclibc`), lightweight embedded Linux libc.
    Uclibc,
    /// Android Bionic libc (`*-linux-android*`), versioned by NDK API level.
    Bionic,
    /// OpenHarmony musl-derived libc (`*-linux-ohos`), ABI-distinct from Alpine musl.
    Ohos,

    // --- Windows C runtimes ---
    /// Microsoft Visual C++ CRT (`*-windows-msvc`), paired with Windows SDK UCRT `.lib`s.
    Msvc,
    /// Windows Universal CRT (`*-windows-gnullvm`), targeting `ucrtbase.dll` via LLVM-MinGW.
    Ucrt,
    /// Legacy MinGW-w64 runtime (`*-windows-gnu`), targeting `msvcrt.dll`.
    Msvcrt,

    // --- Embedded / WASI / research OSes ---
    /// Newlib C library (`*-esp-espidf` and Newlib-based embedded targets).
    Newlib,
    /// `wasi-libc` (`wasm32-wasip1*`, `wasm32-wasip2`, `wasm32-wasip3`).
    WasiLibc,
    /// Managarm `mlibc` (`*-unknown-managarm-mlibc`).
    Mlibc,

    // --- Catch-all categories ---
    /// OS-bundled canonical libc (Apple `libSystem`, BSDs, Solaris/illumos, AIX, Haiku, etc.).
    System,
    /// No C standard library (`no_std` bare-metal, UEFI, GPU, freestanding WebAssembly).
    None,
}

/// Windows ABI and target environment variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WindowsAbi {
    /// Standard desktop MSVC (`*-pc-windows-msvc`).
    Msvc,
    /// LLVM-MinGW UCRT (`*-pc-windows-gnullvm`).
    GnuLlvm,
    /// Classic GNU MinGW-w64 (`*-pc-windows-gnu`).
    Gnu,
    /// Universal Windows Platform with MSVC (`*-uwp-windows-msvc`).
    UwpMsvc,
    /// Universal Windows Platform with MinGW (`*-uwp-windows-gnu`).
    UwpGnu,
    /// Windows 7 compatibility target with MSVC (`*-win7-windows-msvc`).
    Win7Msvc,
    /// Windows 7 compatibility target with MinGW (`*-win7-windows-gnu`).
    Win7Gnu,
    /// Cygwin POSIX layer on Windows (`*-pc-cygwin`).
    Cygwin,
}

/// Apple Xcode SDK family corresponding to an Apple [`Target`].
///
/// Each variant maps 1-to-1 to an official Xcode `.sdk` directory stem
/// (e.g. `MacOSX.sdk`, `iPhoneOS.sdk`, `iPhoneSimulator.sdk`, `XROS.sdk`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AppleSdk {
    /// macOS and Mac Catalyst (`MacOSX.sdk`).
    MacOsX,
    /// iOS physical devices (`iPhoneOS.sdk`).
    IPhoneOs,
    /// iOS Simulator (`iPhoneSimulator.sdk`).
    IPhoneSimulator,
    /// tvOS physical devices (`AppleTVOS.sdk`).
    AppleTvOs,
    /// tvOS Simulator (`AppleTVSimulator.sdk`).
    AppleTvSimulator,
    /// watchOS physical devices (`WatchOS.sdk`).
    WatchOs,
    /// watchOS Simulator (`WatchSimulator.sdk`).
    WatchSimulator,
    /// visionOS physical devices (`XROS.sdk`).
    XrOs,
    /// visionOS Simulator (`XRSimulator.sdk`).
    XrSimulator,
}

impl AppleSdk {
    /// Canonical Xcode `.sdk` directory stem (e.g. `"MacOSX"`, `"iPhoneSimulator"`, `"XROS"`).
    pub const fn sdk_name(self) -> &'static str {
        match self {
            Self::MacOsX => "MacOSX",
            Self::IPhoneOs => "iPhoneOS",
            Self::IPhoneSimulator => "iPhoneSimulator",
            Self::AppleTvOs => "AppleTVOS",
            Self::AppleTvSimulator => "AppleTVSimulator",
            Self::WatchOs => "WatchOS",
            Self::WatchSimulator => "WatchSimulator",
            Self::XrOs => "XROS",
            Self::XrSimulator => "XRSimulator",
        }
    }
}

/// WebAssembly runtime / ABI variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WasmAbi {
    /// Freestanding WebAssembly (`wasm32-unknown-unknown`, `wasm64-unknown-unknown`).
    Freestanding,
    /// WASI Preview 1 (`wasm32-wasip1`).
    WasiP1,
    /// WASI Preview 1 with threads (`wasm32-wasip1-threads`).
    WasiP1Threads,
    /// WASI Preview 2 Component Model (`wasm32-wasip2`).
    WasiP2,
    /// WASI Preview 3 (`wasm32-wasip3`).
    WasiP3,
    /// Emscripten (`wasm32-unknown-emscripten`).
    Emscripten,
}

/// LLD linker flavor required for linking binaries for a [`Target`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LldFlavor {
    /// ELF linker (`ld.lld`) — Linux, Android, OpenHarmony, BSD, bare-metal ELF.
    LdLld,
    /// Mach-O linker (`ld64.lld`) — macOS, iOS, tvOS, watchOS, visionOS.
    Ld64Lld,
    /// PE/COFF linker (`lld-link`) — Windows MSVC, UEFI.
    LldLink,
    /// WebAssembly linker (`wasm-ld`) — `wasm32-*`, `wasm64-*`.
    WasmLd,
}

impl LldFlavor {
    pub const fn binary_name(self) -> &'static str {
        match self {
            Self::LdLld => "ld.lld",
            Self::Ld64Lld => "ld64.lld",
            Self::LldLink => "lld-link",
            Self::WasmLd => "wasm-ld",
        }
    }
}

/// Optional version or ABI baseline suffix attached to a target string.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TargetQualifier {
    /// Linux glibc baseline version (e.g. `"2.31"` from `x86_64-unknown-linux-gnu.2.31`).
    pub glibc: Option<String>,
    /// Android NDK API level (e.g. `24` from `aarch64-linux-android24`).
    pub android_api: Option<u32>,
    /// Minimum OS deployment version (e.g. `"16.0"` from `aarch64-apple-ios16.0`).
    pub min_os_version: Option<String>,
}

impl TargetQualifier {
    /// Returns `true` if no version/baseline qualifiers were attached.
    pub const fn is_empty(&self) -> bool {
        self.glibc.is_none() && self.android_api.is_none() && self.min_os_version.is_none()
    }
}

/// Rust `#[cfg(target_* = "...")]` metadata derived on demand from a [`Target`].
///
/// Verified 100% against `rustc --print cfg --target <triple>` across all
/// built-in `rustc` targets. Computed on demand so [`Target`] itself remains
/// language-agnostic and compact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RustCfg {
    /// `#[cfg(target_arch = "...")]` (e.g. `"x86_64"`, `"aarch64"`, `"arm"`, `"x86"`).
    pub arch: &'static str,
    /// `#[cfg(target_os = "...")]` (e.g. `"linux"`, `"macos"`, `"windows"`, `"none"`).
    pub os: &'static str,
    /// `#[cfg(target_env = "...")]` (e.g. `"gnu"`, `"musl"`, `"msvc"`, `"ohos"`, or `""`).
    pub env: &'static str,
    /// `#[cfg(target_abi = "...")]` (e.g. `"eabihf"`, `"llvm"`, `"sim"`, `"macabi"`, or `""`).
    pub abi: &'static str,
    /// `#[cfg(target_vendor = "...")]` (e.g. `"unknown"`, `"apple"`, `"pc"`, `"uwp"`).
    pub vendor: &'static str,
    /// `#[cfg(target_family = "...")]` set (0, 1, or 2 families).
    pub families: &'static [TargetFamily],
    /// `#[cfg(target_endian = "...")]` (reused from [`Target::endian`]).
    #[cfg_attr(feature = "serde", serde(serialize_with = "serialize_endian"))]
    pub endian: Endianness,
    /// `#[cfg(target_pointer_width = "...")]` (`16`, `32`, or `64`; reused from [`Target::pointer_width`]).
    pub pointer_width: u8,
}

impl RustCfg {
    /// Returns `true` if `self.families` contains `family`.
    pub const fn has_family(&self, family: TargetFamily) -> bool {
        const fn contains(slice: &[TargetFamily], target: TargetFamily) -> bool {
            match slice {
                [] => false,
                [head, tail @ ..] => (*head as u8 == target as u8) || contains(tail, target),
            }
        }
        contains(self.families, family)
    }
}

/// Error returned when a target string cannot be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub input: String,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid target `{}`: {}", self.input, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Language-agnostic normalized cross-compilation target backed by [`target_lexicon::Triple`].
///
/// Stores only the 5 canonical core fields (~64 bytes). Toolchain projections
/// ([`Target::rust_cfg`], [`Target::llvm_triple`], [`Target::windows_abi`],
/// [`Target::wasm_abi`], etc.) are derived on demand with zero redundant state.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    /// Canonical normalized target triple string (e.g. `riscv64gc-unknown-linux-gnu`).
    pub(crate) canonical: String,
    /// Underlying `target_lexicon::Triple` (best-effort for exotic/newest targets).
    pub(crate) triple: Triple,
    /// Resolved operating system (platform semantics, computed once during parsing).
    pub(crate) os: TargetOs,
    /// Resolved C standard library / runtime family (computed once during parsing).
    pub(crate) libc: Libc,
    /// Optional version/baseline qualifiers stripped during parsing (`None` = zero heap alloc).
    pub(crate) qualifier: Option<Box<TargetQualifier>>,
}

impl Target {
    /// Parses a standard Rust, LLVM/Clang, GNU/GCC, or Zig target triple
    /// (with optional version suffix such as `.2.31`, `android24`, or `ios16.0`).
    ///
    /// Does not accept single-word CLI shorthands (use [`Target::parse_loose`] for those).
    pub fn parse(raw: &str) -> Result<Self, ParseError> {
        parse::parse_target(raw)
    }

    /// Parses a target triple or convenient CLI shorthand alias
    /// (e.g. `"linux"`, `"musl"`, `"msvc"`, `"mingw"`, `"macos"`, `"ios-sim"`,
    /// `"android"`, `"ohos"`, `"wasi"`).
    pub fn parse_loose(raw: &str) -> Result<Self, ParseError> {
        parse::parse_target_loose(raw)
    }

    /// Wraps an existing [`target_lexicon::Triple`].
    pub fn from_triple(triple: Triple) -> Self {
        let canonical = triple.to_string();
        parse::build_target(canonical, triple, TargetQualifier::default())
    }

    /// Returns the normalized [`Target`] for the current build host.
    pub fn host() -> Self {
        Self::from_triple(Triple::host())
    }

    /// Returns the normalized target triple string (matches [`fmt::Display`]).
    ///
    /// Note that cross-toolchain aliases with ambiguous defaults are normalized
    /// deterministically during [`Target::parse`] (for example,
    /// `x86_64-w64-mingw32` normalizes to `x86_64-pc-windows-gnullvm` [UCRT]
    /// and `arm-linux-gnueabihf` normalizes to `armv7-unknown-linux-gnueabihf`).
    pub const fn as_str(&self) -> &str {
        self.canonical.as_str()
    }

    /// Returns a reference to the underlying [`target_lexicon::Triple`].
    pub const fn lexicon(&self) -> &Triple {
        &self.triple
    }

    /// Returns optional version/baseline qualifiers stripped during parsing
    /// (`glibc` baseline, Android API level, or Apple minimum OS version).
    pub fn qualifier(&self) -> Option<&TargetQualifier> {
        self.qualifier.as_deref()
    }
}

impl From<Triple> for Target {
    fn from(triple: Triple) -> Self {
        Self::from_triple(triple)
    }
}

impl AsRef<Triple> for Target {
    fn as_ref(&self) -> &Triple {
        &self.triple
    }
}

impl AsRef<str> for Target {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl FromStr for Target {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical)
    }
}

#[cfg(feature = "serde")]
fn serialize_endian<S: serde::Serializer>(
    endian: &Endianness,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(match endian {
        Endianness::Little => "little",
        Endianness::Big => "big",
    })
}

#[cfg(feature = "serde")]
impl serde::Serialize for Target {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Some(q) = self.qualifier() else {
            return serializer.serialize_str(self.as_str());
        };
        if let Some(glibc) = &q.glibc {
            return serializer.serialize_str(&format!("{}.{glibc}", self.canonical));
        }
        if let Some(api) = q.android_api {
            return serializer.serialize_str(&format!("{}{api}", self.canonical));
        }
        if let Some(ver) = &q.min_os_version {
            for marker in [
                "-apple-ios",
                "-apple-darwin",
                "-apple-tvos",
                "-apple-watchos",
                "-apple-visionos",
            ] {
                if let Some(pos) = self.canonical.find(marker) {
                    let split = pos + marker.len();
                    let s = format!(
                        "{}{ver}{}",
                        &self.canonical[..split],
                        &self.canonical[split..]
                    );
                    return serializer.serialize_str(&s);
                }
            }
        }
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Target {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TargetVisitor;

        impl serde::de::Visitor<'_> for TargetVisitor {
            type Value = Target;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a target triple string")
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Target::parse(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(TargetVisitor)
    }
}
