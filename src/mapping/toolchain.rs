//! C/C++/Rust/Zig compiler, linker, and build-system mappings
//! (LLVM/Clang, GNU/GCC, Zig, LLD, Cargo, `cc-rs`, CMake).

use std::borrow::Cow;

use target_lexicon::{Architecture, ArmArchitecture, Environment, Riscv64Architecture};

use crate::rust_cfg::resolve_rust_cfg;
use crate::{LldFlavor, RustCfg, Target, TargetOs};

/// Compiler, linker, and build-system projections
/// (Rust/Cargo, LLVM/Clang, GNU/GCC, Zig, LLD, `cc-rs`, CMake).
impl Target {
    /// Target triple string for `rustc --target` / `cargo --target`
    /// (e.g. `Some("riscv64gc-unknown-linux-gnu")`).
    ///
    /// Returns `None` for generic/multilib non-Rust triples that do not map to a
    /// concrete `rustc` target (such as `arm-none-eabi` or `riscv-none-elf`).
    pub fn rust_triple(&self) -> Option<&str> {
        let s = self.as_str();
        // Generic GCC multilib bare-metal triples have no single 1:1 `rustc` target.
        if matches!(
            s,
            "arm-none-eabi"
                | "arm-none-eabihf"
                | "riscv-none-elf"
                | "riscv32-none-elf"
                | "riscv64-none-elf"
        ) {
            return None;
        }
        let cfg = self.rust_cfg();
        if cfg.arch == "unknown" {
            return None;
        }
        if cfg.os == "unknown" && !matches!(self.os, TargetOs::WasmFreestanding) && cfg.env != "sgx"
        {
            return None;
        }
        Some(s)
    }

    /// Derives the complete Rust `#[cfg(target_* = "...")]` projection on demand.
    ///
    /// Verified 100% against `rustc --print cfg --target <triple>` across all
    /// built-in `rustc` targets.
    pub fn rust_cfg(&self) -> RustCfg {
        resolve_rust_cfg(self.os, &self.triple, &self.canonical)
    }

    /// LLVM / Clang `--target=` triple string (zero-allocation borrow for ~95% of targets).
    pub fn llvm_triple(&self) -> Cow<'_, str> {
        // 1. Windows MinGW / LLVM-MinGW: Clang's MinGW driver expects `<arch>-w64-windows-gnu`.
        if self.is_windows_gnu() {
            let mapped = match self.triple.architecture {
                Architecture::X86_64 => Some("x86_64-w64-windows-gnu"),
                Architecture::Aarch64(_) => Some("aarch64-w64-windows-gnu"),
                Architecture::X86_32(_) => Some("i686-w64-windows-gnu"),
                Architecture::Arm(_) => Some("armv7-w64-windows-gnu"),
                _ => None,
            };
            if let Some(s) = mapped {
                return Cow::Borrowed(s);
            }
        }

        // 2. RISC-V 64 GC: Clang expects `riscv64-*` plus `-march=rv64gc -mabi=lp64d`.
        if matches!(
            self.triple.architecture,
            Architecture::Riscv64(Riscv64Architecture::Riscv64gc)
        ) {
            let mut t = self.triple.clone();
            t.architecture = Architecture::Riscv64(Riscv64Architecture::Riscv64);
            return Cow::Owned(t.to_string());
        }

        // 3. Android with explicit API level: Clang appends the API level and uses `armv7a`.
        if self.os == TargetOs::Android
            && let Some(api) = self.qualifier().and_then(|q| q.android_api)
        {
            let mut t = self.triple.clone();
            if matches!(t.architecture, Architecture::Arm(ArmArchitecture::Armv7))
                && t.environment == Environment::Androideabi
            {
                t.architecture = Architecture::Arm(ArmArchitecture::Armv7a);
            }
            return Cow::Owned(format!("{t}{api}"));
        }

        // 4. Apple Simulator: Clang requires `-simulator` instead of Rust's `-sim`.
        if self.is_apple() && self.triple.environment == Environment::Sim {
            return Cow::Owned(format!(
                "{}-{}-{}-simulator",
                self.triple.architecture, self.triple.vendor, self.triple.operating_system
            ));
        }

        Cow::Borrowed(self.canonical.as_str())
    }

    /// Extra Clang flags required when compiling for this target (e.g. RISC-V ISA/ABI).
    pub const fn clang_extra_args(&self) -> &'static [&'static str] {
        if matches!(
            self.triple.architecture,
            Architecture::Riscv64(Riscv64Architecture::Riscv64gc)
        ) {
            &["-march=rv64gc", "-mabi=lp64d"]
        } else {
            &[]
        }
    }

    /// GNU / GCC tool prefix or multiarch tuple (e.g. `x86_64-linux-gnu`, `aarch64-w64-mingw32`).
    pub const fn gnu_triple(&self) -> Option<&'static str> {
        if self.is_windows_gnu() {
            return match self.triple.architecture {
                Architecture::X86_64 => Some("x86_64-w64-mingw32"),
                Architecture::Aarch64(_) => Some("aarch64-w64-mingw32"),
                Architecture::X86_32(_) => Some("i686-w64-mingw32"),
                Architecture::Arm(_) => Some("armv7-w64-mingw32"),
                _ => None,
            };
        }

        if self.is_linux() {
            return match (self.triple.architecture, self.triple.environment) {
                (Architecture::X86_64, Environment::Gnu) => Some("x86_64-linux-gnu"),
                (Architecture::X86_64, Environment::Gnux32) => Some("x86_64-linux-gnux32"),
                (Architecture::X86_64, Environment::Musl) => Some("x86_64-linux-musl"),
                (Architecture::Aarch64(_), Environment::Gnu) => Some("aarch64-linux-gnu"),
                (Architecture::Aarch64(_), Environment::GnuIlp32) => {
                    Some("aarch64-linux-gnu_ilp32")
                }
                (Architecture::Aarch64(_), Environment::Musl) => Some("aarch64-linux-musl"),
                (Architecture::X86_32(_), Environment::Gnu) => Some("i686-linux-gnu"),
                (Architecture::X86_32(_), Environment::Musl) => Some("i686-linux-musl"),
                (Architecture::Arm(_), Environment::Gnueabihf) => Some("arm-linux-gnueabihf"),
                (Architecture::Arm(_), Environment::Gnueabi) => Some("arm-linux-gnueabi"),
                (Architecture::Arm(_), Environment::Musleabihf) => Some("arm-linux-musleabihf"),
                (Architecture::Arm(_), Environment::Musleabi) => Some("arm-linux-musleabi"),
                (Architecture::Riscv64(_), Environment::Gnu) => Some("riscv64-linux-gnu"),
                (Architecture::Riscv64(_), Environment::Musl) => Some("riscv64-linux-musl"),
                (Architecture::LoongArch64, Environment::Gnu) => Some("loongarch64-linux-gnu"),
                (Architecture::LoongArch64, Environment::Musl) => Some("loongarch64-linux-musl"),
                (Architecture::Powerpc64le, Environment::Gnu) => Some("powerpc64le-linux-gnu"),
                (Architecture::Powerpc64le, Environment::Musl) => Some("powerpc64le-linux-musl"),
                (Architecture::Powerpc64, Environment::Gnu) => Some("powerpc64-linux-gnu"),
                (Architecture::Powerpc64, Environment::Musl) => Some("powerpc64-linux-musl"),
                (Architecture::Powerpc, Environment::Gnu) => Some("powerpc-linux-gnu"),
                (Architecture::Powerpc, Environment::Musl) => Some("powerpc-linux-musl"),
                (Architecture::S390x, Environment::Gnu) => Some("s390x-linux-gnu"),
                (Architecture::S390x, Environment::Musl) => Some("s390x-linux-musl"),
                _ => None,
            };
        }

        if self.is_bare_metal() {
            return match self.triple.architecture {
                Architecture::Arm(_) => Some("arm-none-eabi"),
                Architecture::Aarch64(_) => Some("aarch64-none-elf"),
                Architecture::Riscv32(_) | Architecture::Riscv64(_) => Some("riscv-none-elf"),
                _ => None,
            };
        }

        None
    }

    /// Zig (`zig cc` / `zig build -Dtarget=...`) target triple (e.g. `aarch64-macos`,
    /// `x86_64-linux-gnu`, `x86-windows-msvc`, `wasm32-wasi`).
    pub const fn ziglang_triple(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => match (self.triple.architecture, self.triple.environment) {
                (Architecture::X86_64, Environment::Gnu) => Some("x86_64-linux-gnu"),
                (Architecture::X86_64, Environment::Gnux32) => Some("x86_64-linux-gnux32"),
                (Architecture::X86_64, Environment::Musl) => Some("x86_64-linux-musl"),
                (Architecture::Aarch64(_), Environment::Gnu) => Some("aarch64-linux-gnu"),
                (Architecture::Aarch64(_), Environment::Musl) => Some("aarch64-linux-musl"),
                (Architecture::X86_32(_), Environment::Gnu) => Some("x86-linux-gnu"),
                (Architecture::X86_32(_), Environment::Musl) => Some("x86-linux-musl"),
                (Architecture::Arm(_), Environment::Gnueabihf) => Some("arm-linux-gnueabihf"),
                (Architecture::Arm(_), Environment::Gnueabi) => Some("arm-linux-gnueabi"),
                (Architecture::Arm(_), Environment::Musleabihf) => Some("arm-linux-musleabihf"),
                (Architecture::Arm(_), Environment::Musleabi) => Some("arm-linux-musleabi"),
                (Architecture::Riscv64(_), Environment::Gnu) => Some("riscv64-linux-gnu"),
                (Architecture::Riscv64(_), Environment::Musl) => Some("riscv64-linux-musl"),
                (Architecture::LoongArch64, Environment::Gnu) => Some("loongarch64-linux-gnu"),
                (Architecture::LoongArch64, Environment::Musl) => Some("loongarch64-linux-musl"),
                (Architecture::Powerpc64le, Environment::Gnu) => Some("powerpc64le-linux-gnu"),
                (Architecture::Powerpc64le, Environment::Musl) => Some("powerpc64le-linux-musl"),
                (Architecture::S390x, Environment::Gnu) => Some("s390x-linux-gnu"),
                (Architecture::S390x, Environment::Musl) => Some("s390x-linux-musl"),
                _ => None,
            },
            TargetOs::Windows => {
                if self.is_windows_msvc() {
                    match self.triple.architecture {
                        Architecture::X86_64 => Some("x86_64-windows-msvc"),
                        Architecture::Aarch64(_) => Some("aarch64-windows-msvc"),
                        Architecture::X86_32(_) => Some("x86-windows-msvc"),
                        _ => None,
                    }
                } else {
                    match self.triple.architecture {
                        Architecture::X86_64 => Some("x86_64-windows-gnu"),
                        Architecture::Aarch64(_) => Some("aarch64-windows-gnu"),
                        Architecture::X86_32(_) => Some("x86-windows-gnu"),
                        _ => None,
                    }
                }
            }
            TargetOs::MacOs => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("aarch64-macos"),
                Architecture::X86_64 => Some("x86_64-macos"),
                _ => None,
            },
            TargetOs::Ios => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("aarch64-ios"),
                (Architecture::Aarch64(_), true) => Some("aarch64-ios-simulator"),
                (Architecture::X86_64, true) => Some("x86_64-ios-simulator"),
                _ => None,
            },
            TargetOs::TvOs => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("aarch64-tvos"),
                (Architecture::Aarch64(_), true) => Some("aarch64-tvos-simulator"),
                (Architecture::X86_64, true) => Some("x86_64-tvos-simulator"),
                _ => None,
            },
            TargetOs::WatchOs => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("aarch64-watchos"),
                (Architecture::Aarch64(_), true) => Some("aarch64-watchos-simulator"),
                (Architecture::X86_64, true) => Some("x86_64-watchos-simulator"),
                _ => None,
            },
            TargetOs::Android => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("aarch64-linux-android"),
                Architecture::X86_64 => Some("x86_64-linux-android"),
                Architecture::Arm(_) => Some("arm-linux-androideabi"),
                Architecture::X86_32(_) => Some("x86-linux-android"),
                _ => None,
            },
            TargetOs::FreeBsd => match self.triple.architecture {
                Architecture::X86_64 => Some("x86_64-freebsd"),
                Architecture::Aarch64(_) => Some("aarch64-freebsd"),
                _ => None,
            },
            TargetOs::NetBsd => match self.triple.architecture {
                Architecture::X86_64 => Some("x86_64-netbsd"),
                Architecture::Aarch64(_) => Some("aarch64-netbsd"),
                _ => None,
            },
            TargetOs::OpenBsd => match self.triple.architecture {
                Architecture::X86_64 => Some("x86_64-openbsd"),
                Architecture::Aarch64(_) => Some("aarch64-openbsd"),
                _ => None,
            },
            TargetOs::Wasi => Some("wasm32-wasi"),
            TargetOs::Emscripten => Some("wasm32-emscripten"),
            TargetOs::WasmFreestanding => match self.triple.architecture {
                Architecture::Wasm32 => Some("wasm32-freestanding"),
                Architecture::Wasm64 => Some("wasm64-freestanding"),
                _ => None,
            },
            TargetOs::Uefi => match self.triple.architecture {
                Architecture::X86_64 => Some("x86_64-uefi-msvc"),
                Architecture::Aarch64(_) => Some("aarch64-uefi-msvc"),
                Architecture::X86_32(_) => Some("x86-uefi-msvc"),
                _ => None,
            },
            TargetOs::BareMetal => match (self.triple.architecture, self.triple.environment) {
                (Architecture::Arm(_), Environment::Eabihf) => Some("thumb-freestanding-eabihf"),
                (Architecture::Arm(_), _) => Some("thumb-freestanding-eabi"),
                (Architecture::Aarch64(_), _) => Some("aarch64-freestanding-none"),
                (Architecture::Riscv64(_), _) => Some("riscv64-freestanding-none"),
                (Architecture::Riscv32(_), _) => Some("riscv32-freestanding-none"),
                _ => None,
            },
            _ => None,
        }
    }

    /// LLD linker flavor used for this target.
    pub const fn lld_flavor(&self) -> LldFlavor {
        if self.is_apple() {
            LldFlavor::Ld64Lld
        } else if self.is_windows_msvc() || self.is_uefi() {
            LldFlavor::LldLink
        } else if self.is_wasm() {
            LldFlavor::WasmLd
        } else {
            LldFlavor::LdLld
        }
    }

    /// Uppercase Cargo environment variable suffix (e.g. `X86_64_PC_WINDOWS_MSVC`).
    pub fn cargo_env_suffix(&self) -> String {
        self.canonical
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect()
    }

    /// Lowercase `cc-rs` (`cc` crate) environment variable suffix (e.g. `x86_64_pc_windows_msvc`).
    ///
    /// Used with `CC_<suffix>`, `CXX_<suffix>`, `AR_<suffix>`, `CFLAGS_<suffix>`, etc.
    pub fn cc_rs_env_suffix(&self) -> String {
        self.canonical
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect()
    }

    /// `CMAKE_SYSTEM_NAME` value for CMake cross-compilation toolchains.
    pub const fn cmake_system_name(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => Some("Linux"),
            TargetOs::Ohos => Some("OHOS"),
            TargetOs::MacOs => Some("Darwin"),
            TargetOs::Ios => Some("iOS"),
            TargetOs::TvOs => Some("tvOS"),
            TargetOs::WatchOs => Some("watchOS"),
            TargetOs::VisionOs => Some("visionOS"),
            TargetOs::Windows => Some("Windows"),
            TargetOs::Cygwin => Some("CYGWIN"),
            TargetOs::Android => Some("Android"),
            TargetOs::FreeBsd => Some("FreeBSD"),
            TargetOs::NetBsd => Some("NetBSD"),
            TargetOs::OpenBsd => Some("OpenBSD"),
            TargetOs::DragonFly => Some("DragonFly"),
            TargetOs::Solaris | TargetOs::Illumos => Some("SunOS"),
            TargetOs::Aix => Some("AIX"),
            TargetOs::Haiku => Some("Haiku"),
            TargetOs::Qnx => Some("QNX"),
            TargetOs::VxWorks => Some("VxWorks"),
            TargetOs::BareMetal | TargetOs::Uefi | TargetOs::Wasi | TargetOs::WasmFreestanding => {
                Some("Generic")
            }
            _ => None,
        }
    }

    /// `CMAKE_SYSTEM_PROCESSOR` value paired with [`Self::cmake_system_name`].
    pub const fn cmake_system_processor(&self) -> Option<&'static str> {
        if self.is_windows() {
            return match self.triple.architecture {
                Architecture::X86_64 => Some("AMD64"),
                Architecture::Aarch64(_) => Some("ARM64"),
                Architecture::X86_32(_) => Some("x86"),
                Architecture::Arm(_) => Some("ARM"),
                _ => None,
            };
        }
        if self.is_apple() {
            return match self.triple.architecture {
                Architecture::Aarch64(_) => Some("arm64"),
                Architecture::X86_64 => Some("x86_64"),
                _ => None,
            };
        }
        match self.triple.architecture {
            Architecture::X86_64 => Some("x86_64"),
            Architecture::Aarch64(_) => Some("aarch64"),
            Architecture::X86_32(_) => Some("i686"),
            Architecture::Arm(ArmArchitecture::Armv7 | ArmArchitecture::Armv7a) => Some("armv7l"),
            Architecture::Arm(_) => Some("arm"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::Riscv32(_) => Some("riscv32"),
            Architecture::LoongArch64 => Some("loongarch64"),
            Architecture::Powerpc64le => Some("ppc64le"),
            Architecture::S390x => Some("s390x"),
            Architecture::Wasm32 => Some("wasm32"),
            Architecture::Wasm64 => Some("wasm64"),
            _ => None,
        }
    }
}
