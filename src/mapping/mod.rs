//! Cross-toolchain metadata mappings for [`Target`], organized into focused
//! `impl Target` blocks by domain:
//! - Core identity, hardware properties, predicates, and artifact suffixes (this module)
//! - C/C++/Rust/Zig build toolchains ([`toolchain`])
//! - OS distributions and platform SDKs ([`sdk`])
//! - Multi-language and container ecosystems ([`ecosystem`])

mod ecosystem;
mod sdk;
mod toolchain;

use target_lexicon::{Endianness, Environment, Vendor};

use crate::rust_cfg::{has_token_str, resolve_endian, resolve_families_str, resolve_pointer_width};
use crate::{AppleSdk, Libc, Target, TargetFamily, TargetOs, WasmAbi, WindowsAbi};

/// Core target hardware properties and runtime/ABI classification (language-agnostic).
impl Target {
    /// Target byte order (`Endianness::Little` or `Endianness::Big`).
    ///
    /// Language-agnostic hardware/ABI property reusable across all ecosystems.
    pub fn endian(&self) -> Endianness {
        resolve_endian(&self.triple, &self.canonical)
    }

    /// Target pointer width in bits (`16`, `32`, or `64`).
    ///
    /// Language-agnostic hardware/ABI property reusable across all ecosystems.
    pub fn pointer_width(&self) -> u8 {
        resolve_pointer_width(&self.triple, &self.canonical)
    }

    /// Precise target operating system classification (computed once at parse time).
    pub const fn os(&self) -> TargetOs {
        self.os
    }

    /// C standard library / runtime family (computed once at parse time).
    pub const fn libc(&self) -> Libc {
        self.libc
    }

    /// Windows ABI / environment variant (derived on demand if this is a Windows or Cygwin target).
    pub const fn windows_abi(&self) -> Option<WindowsAbi> {
        match self.os {
            TargetOs::Cygwin => Some(WindowsAbi::Cygwin),
            TargetOs::Windows => {
                let s = self.canonical.as_str();
                let is_uwp = matches!(self.triple.vendor, Vendor::Uwp) || has_token_str(s, "uwp");
                let is_win7 = has_token_str(s, "win7");
                let is_msvc = matches!(self.libc, Libc::Msvc);
                let is_gnullvm = matches!(self.libc, Libc::Ucrt);

                if is_uwp {
                    Some(if is_msvc {
                        WindowsAbi::UwpMsvc
                    } else {
                        WindowsAbi::UwpGnu
                    })
                } else if is_win7 {
                    Some(if is_msvc {
                        WindowsAbi::Win7Msvc
                    } else {
                        WindowsAbi::Win7Gnu
                    })
                } else if is_gnullvm {
                    Some(WindowsAbi::GnuLlvm)
                } else if is_msvc {
                    Some(WindowsAbi::Msvc)
                } else {
                    Some(WindowsAbi::Gnu)
                }
            }
            _ => None,
        }
    }

    /// WebAssembly runtime / ABI variant (derived on demand if this is a WASM target).
    pub const fn wasm_abi(&self) -> Option<WasmAbi> {
        match self.os {
            TargetOs::Emscripten => Some(WasmAbi::Emscripten),
            TargetOs::WasmFreestanding => Some(WasmAbi::Freestanding),
            TargetOs::Wasi => {
                let s = self.canonical.as_str();
                if has_token_str(s, "wasip3") {
                    Some(WasmAbi::WasiP3)
                } else if has_token_str(s, "wasip2") {
                    Some(WasmAbi::WasiP2)
                } else if has_token_str(s, "threads") {
                    Some(WasmAbi::WasiP1Threads)
                } else {
                    Some(WasmAbi::WasiP1)
                }
            }
            _ => None,
        }
    }

    /// Apple Xcode SDK family (if this is an Apple OS target).
    pub const fn apple_sdk(&self) -> Option<AppleSdk> {
        let sim = self.is_apple_simulator();
        match self.os {
            TargetOs::MacOs => Some(AppleSdk::MacOsX),
            TargetOs::Ios => {
                if self.is_mac_catalyst() {
                    Some(AppleSdk::MacOsX)
                } else if sim {
                    Some(AppleSdk::IPhoneSimulator)
                } else {
                    Some(AppleSdk::IPhoneOs)
                }
            }
            TargetOs::TvOs => Some(if sim {
                AppleSdk::AppleTvSimulator
            } else {
                AppleSdk::AppleTvOs
            }),
            TargetOs::WatchOs => Some(if sim {
                AppleSdk::WatchSimulator
            } else {
                AppleSdk::WatchOs
            }),
            TargetOs::VisionOs => Some(if sim {
                AppleSdk::XrSimulator
            } else {
                AppleSdk::XrOs
            }),
            _ => None,
        }
    }
}

/// Orthogonal platform grouping predicates (`is_*`).
impl Target {
    pub const fn is_apple(&self) -> bool {
        matches!(
            self.os,
            TargetOs::MacOs
                | TargetOs::Ios
                | TargetOs::TvOs
                | TargetOs::WatchOs
                | TargetOs::VisionOs
        )
    }

    pub const fn is_apple_simulator(&self) -> bool {
        matches!(self.triple.environment, Environment::Sim)
    }

    pub const fn is_mac_catalyst(&self) -> bool {
        matches!(self.triple.environment, Environment::Macabi)
    }

    pub const fn is_bsd(&self) -> bool {
        matches!(
            self.os,
            TargetOs::FreeBsd | TargetOs::NetBsd | TargetOs::OpenBsd | TargetOs::DragonFly
        )
    }

    pub const fn is_unix(&self) -> bool {
        matches!(
            resolve_families_str(self.os, self.canonical.as_str()),
            [TargetFamily::Unix, ..] | [_, TargetFamily::Unix, ..]
        )
    }

    pub const fn is_linux(&self) -> bool {
        matches!(self.os, TargetOs::Linux)
    }

    pub const fn is_linux_glibc(&self) -> bool {
        matches!(self.os, TargetOs::Linux) && matches!(self.libc, Libc::Glibc)
    }

    pub const fn is_linux_musl(&self) -> bool {
        matches!(self.os, TargetOs::Linux) && matches!(self.libc, Libc::Musl)
    }

    pub const fn is_windows(&self) -> bool {
        matches!(self.os, TargetOs::Windows)
    }

    pub const fn is_windows_msvc(&self) -> bool {
        matches!(self.os, TargetOs::Windows) && matches!(self.libc, Libc::Msvc)
    }

    pub const fn is_windows_gnu(&self) -> bool {
        matches!(self.os, TargetOs::Windows) && matches!(self.libc, Libc::Ucrt | Libc::Msvcrt)
    }

    pub const fn is_android(&self) -> bool {
        matches!(self.os, TargetOs::Android)
    }

    pub const fn is_ohos(&self) -> bool {
        matches!(self.os, TargetOs::Ohos)
    }

    pub const fn is_wasm(&self) -> bool {
        matches!(
            self.os,
            TargetOs::Wasi | TargetOs::Emscripten | TargetOs::WasmFreestanding
        )
    }

    pub const fn is_bare_metal(&self) -> bool {
        matches!(self.os, TargetOs::BareMetal)
    }

    pub const fn is_uefi(&self) -> bool {
        matches!(self.os, TargetOs::Uefi)
    }

    pub const fn is_gpu(&self) -> bool {
        matches!(self.os, TargetOs::Gpu)
    }

    pub const fn is_rtos(&self) -> bool {
        matches!(
            self.os,
            TargetOs::VxWorks
                | TargetOs::EspIdf
                | TargetOs::NuttX
                | TargetOs::Hermit
                | TargetOs::Trusty
                | TargetOs::Rtems
                | TargetOs::TeeOs
                | TargetOs::SolidAsp3
                | TargetOs::LynxOs
        )
    }
}

/// Binary and library filename extensions.
impl Target {
    /// Executable file extension for this target (`".exe"`, `".efi"`, `".wasm"`, or `""`).
    pub const fn exe_suffix(&self) -> &'static str {
        match self.os {
            TargetOs::Windows | TargetOs::Cygwin => ".exe",
            TargetOs::Uefi => ".efi",
            TargetOs::Wasi | TargetOs::WasmFreestanding | TargetOs::Emscripten => ".wasm",
            _ => "",
        }
    }

    /// Dynamic/shared library file extension (`".dll"`, `".dylib"`, `".so"`, `".wasm"`).
    pub const fn dylib_suffix(&self) -> &'static str {
        if self.is_windows() || matches!(self.os, TargetOs::Cygwin) {
            ".dll"
        } else if self.is_apple() {
            ".dylib"
        } else if self.is_wasm() {
            ".wasm"
        } else {
            ".so"
        }
    }

    /// Static library file extension (`".lib"` on Windows MSVC, `".a"` elsewhere).
    pub const fn staticlib_suffix(&self) -> &'static str {
        if self.is_windows_msvc() { ".lib" } else { ".a" }
    }
}
