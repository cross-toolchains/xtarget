//! Multi-language and container ecosystem mappings
//! (Node.js, Python, Go, JVM, .NET, Kotlin/Native, Dart, Ruby, LuaJIT, OCI/Docker).

use target_lexicon::{Architecture, Mips32Architecture, Mips64Architecture};

use crate::{Libc, Target, TargetOs, WasmAbi};

/// Multi-language and container ecosystem target identifiers.
impl Target {
    /// Node.js `process.platform` value (used by `napi-rs` / `node-gyp` / `prebuild`).
    pub const fn node_platform(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => Some("linux"),
            TargetOs::MacOs => Some("darwin"),
            TargetOs::Windows => Some("win32"),
            TargetOs::Android => Some("android"),
            TargetOs::Ohos => Some("ohos"),
            TargetOs::FreeBsd => Some("freebsd"),
            TargetOs::OpenBsd => Some("openbsd"),
            TargetOs::Solaris | TargetOs::Illumos => Some("sunos"),
            TargetOs::Aix => Some("aix"),
            _ => None,
        }
    }

    /// Node.js `process.arch` value (used by `napi-rs` / `node-gyp` / `prebuild`).
    pub const fn node_arch(&self) -> Option<&'static str> {
        match self.triple.architecture {
            Architecture::X86_64 => Some("x64"),
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::X86_32(_) => Some("ia32"),
            Architecture::Arm(_) => Some("arm"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::LoongArch64 => Some("loong64"),
            Architecture::Powerpc64le | Architecture::Powerpc64 => Some("ppc64"),
            Architecture::S390x => Some("s390x"),
            _ => None,
        }
    }

    /// OCI / Docker container platform string (`<os>/<arch>[/<variant>]`, e.g. `linux/amd64`).
    pub const fn oci_platform(&self) -> Option<&'static str> {
        match (self.os, self.triple.architecture) {
            (TargetOs::Linux, Architecture::X86_64) => Some("linux/amd64"),
            (TargetOs::Linux, Architecture::Aarch64(_)) => Some("linux/arm64"),
            (TargetOs::Linux, Architecture::Arm(_)) => Some("linux/arm/v7"),
            (TargetOs::Linux, Architecture::X86_32(_)) => Some("linux/386"),
            (TargetOs::Linux, Architecture::Riscv64(_)) => Some("linux/riscv64"),
            (TargetOs::Linux, Architecture::LoongArch64) => Some("linux/loong64"),
            (TargetOs::Linux, Architecture::Powerpc64le) => Some("linux/ppc64le"),
            (TargetOs::Linux, Architecture::S390x) => Some("linux/s390x"),
            (TargetOs::Windows, Architecture::X86_64) => Some("windows/amd64"),
            (TargetOs::Windows, Architecture::Aarch64(_)) => Some("windows/arm64"),
            (TargetOs::MacOs, Architecture::X86_64) => Some("darwin/amd64"),
            (TargetOs::MacOs, Architecture::Aarch64(_)) => Some("darwin/arm64"),
            (TargetOs::Wasi, Architecture::Wasm32) => Some("wasi/wasm"),
            _ => None,
        }
    }

    /// JVM `System.getProperty("os.name")` canonical name (`Linux`, `Mac OS X`, `Windows`,
    /// `FreeBSD`, `SunOS`, `AIX`, etc.).
    pub const fn jvm_os(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux | TargetOs::Android => Some("Linux"),
            TargetOs::MacOs => Some("Mac OS X"),
            TargetOs::Windows => Some("Windows"),
            TargetOs::FreeBsd => Some("FreeBSD"),
            TargetOs::NetBsd => Some("NetBSD"),
            TargetOs::OpenBsd => Some("OpenBSD"),
            TargetOs::Solaris | TargetOs::Illumos => Some("SunOS"),
            TargetOs::Aix => Some("AIX"),
            _ => None,
        }
    }

    /// JVM `System.getProperty("os.arch")` canonical name (`amd64`, `aarch64`, `x86`, `arm`,
    /// `riscv64`, `loongarch64`, `ppc64le`, `s390x`).
    pub const fn jvm_arch(&self) -> Option<&'static str> {
        match self.triple.architecture {
            Architecture::X86_64 => Some("amd64"),
            Architecture::Aarch64(_) => Some("aarch64"),
            Architecture::X86_32(_) => Some("x86"),
            Architecture::Arm(_) => Some("arm"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::LoongArch64 => Some("loongarch64"),
            Architecture::Powerpc64le => Some("ppc64le"),
            Architecture::S390x => Some("s390x"),
            _ => None,
        }
    }

    /// Maven `os-maven-plugin` / JNI native JAR classifier (e.g. `linux-x86_64`,
    /// `linux-aarch_64`, `osx-aarch_64`, `windows-x86_64`).
    pub const fn jvm_classifier(&self) -> Option<&'static str> {
        match (self.os, self.triple.architecture) {
            (TargetOs::Linux, Architecture::X86_64) => Some("linux-x86_64"),
            (TargetOs::Linux, Architecture::Aarch64(_)) => Some("linux-aarch_64"),
            (TargetOs::Linux, Architecture::Arm(_)) => Some("linux-arm_32"),
            (TargetOs::Linux, Architecture::X86_32(_)) => Some("linux-x86_32"),
            (TargetOs::Linux, Architecture::Riscv64(_)) => Some("linux-riscv64"),
            (TargetOs::Linux, Architecture::LoongArch64) => Some("linux-loongarch_64"),
            (TargetOs::Linux, Architecture::Powerpc64le) => Some("linux-ppcle_64"),
            (TargetOs::Linux, Architecture::S390x) => Some("linux-s390_64"),
            (TargetOs::MacOs, Architecture::Aarch64(_)) => Some("osx-aarch_64"),
            (TargetOs::MacOs, Architecture::X86_64) => Some("osx-x86_64"),
            (TargetOs::Windows, Architecture::X86_64) => Some("windows-x86_64"),
            (TargetOs::Windows, Architecture::Aarch64(_)) => Some("windows-aarch_64"),
            (TargetOs::Windows, Architecture::X86_32(_)) => Some("windows-x86_32"),
            (TargetOs::FreeBsd, Architecture::X86_64) => Some("freebsd-x86_64"),
            (TargetOs::FreeBsd, Architecture::Aarch64(_)) => Some("freebsd-aarch_64"),
            _ => None,
        }
    }

    /// LuaJIT `jit.os` runtime constant (`Windows`, `Linux`, `OSX`, `BSD`, `POSIX`, `Other`).
    pub const fn luajit_os(&self) -> &'static str {
        match self.os {
            TargetOs::Windows | TargetOs::Cygwin => "Windows",
            TargetOs::Linux | TargetOs::Android | TargetOs::Ohos => "Linux",
            TargetOs::MacOs
            | TargetOs::Ios
            | TargetOs::TvOs
            | TargetOs::WatchOs
            | TargetOs::VisionOs => "OSX",
            TargetOs::FreeBsd | TargetOs::NetBsd | TargetOs::OpenBsd | TargetOs::DragonFly => "BSD",
            _ if self.is_unix() => "POSIX",
            _ => "Other",
        }
    }

    /// LuaJIT `jit.arch` runtime constant (`x64`, `x86`, `arm64`, `arm`, `ppc`, `mips*`).
    pub const fn luajit_arch(&self) -> Option<&'static str> {
        match self.triple.architecture {
            Architecture::X86_64 => Some("x64"),
            Architecture::X86_32(_) => Some("x86"),
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::Arm(_) => Some("arm"),
            Architecture::Powerpc | Architecture::Powerpc64 | Architecture::Powerpc64le => {
                Some("ppc")
            }
            Architecture::Mips32(target_lexicon::Mips32Architecture::Mipsel) => Some("mipsel"),
            Architecture::Mips32(_) => Some("mips"),
            Architecture::Mips64(target_lexicon::Mips64Architecture::Mips64el) => Some("mips64el"),
            Architecture::Mips64(_) => Some("mips64"),
            _ => None,
        }
    }

    /// RubyGems `Gem::Platform` tag for precompiled native gems (e.g. `x86_64-linux`,
    /// `aarch64-linux-musl`, `arm64-darwin`, `x64-mingw-ucrt`).
    pub const fn ruby_platform(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => match (self.libc, self.triple.architecture) {
                (Libc::Musl, Architecture::X86_64) => Some("x86_64-linux-musl"),
                (Libc::Musl, Architecture::Aarch64(_)) => Some("aarch64-linux-musl"),
                (Libc::Musl, Architecture::Arm(_)) => Some("arm-linux-musl"),
                (_, Architecture::X86_64) => Some("x86_64-linux"),
                (_, Architecture::Aarch64(_)) => Some("aarch64-linux"),
                (_, Architecture::Arm(_)) => Some("arm-linux"),
                (_, Architecture::X86_32(_)) => Some("x86-linux"),
                _ => None,
            },
            TargetOs::MacOs => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("arm64-darwin"),
                Architecture::X86_64 => Some("x86_64-darwin"),
                _ => None,
            },
            TargetOs::Windows => match (self.libc, self.triple.architecture) {
                (Libc::Ucrt, Architecture::X86_64) => Some("x64-mingw-ucrt"),
                (Libc::Ucrt, Architecture::Aarch64(_)) => Some("arm64-mingw-ucrt"),
                (Libc::Msvcrt, Architecture::X86_64) => Some("x64-mingw32"),
                (Libc::Msvcrt, Architecture::X86_32(_)) => Some("x86-mingw32"),
                (Libc::Msvc, Architecture::X86_64) => Some("x64-mswin64"),
                (Libc::Msvc, Architecture::X86_32(_)) => Some("x86-mswin32"),
                _ => None,
            },
            _ => None,
        }
    }

    /// Dart `--target-os` / `code_assets` OS name (`linux`, `macos`, `windows`, `ios`,
    /// `android`, `ohos`, `fuchsia`).
    pub const fn dart_os(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => Some("linux"),
            TargetOs::MacOs => Some("macos"),
            TargetOs::Windows => Some("windows"),
            TargetOs::Ios => Some("ios"),
            TargetOs::Android => Some("android"),
            TargetOs::Ohos => Some("ohos"),
            TargetOs::Fuchsia => Some("fuchsia"),
            _ => None,
        }
    }

    /// Dart `--target-arch` / `code_assets` architecture name (`x64`, `arm64`, `arm`,
    /// `ia32`, `riscv64`, `riscv32`).
    pub const fn dart_arch(&self) -> Option<&'static str> {
        match self.triple.architecture {
            Architecture::X86_64 => Some("x64"),
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::Arm(_) => Some("arm"),
            Architecture::X86_32(_) => Some("ia32"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::Riscv32(_) => Some("riscv32"),
            _ => None,
        }
    }

    /// Kotlin/Native (KMP Gradle DSL) target name (e.g. `macosArm64`, `iosSimulatorArm64`,
    /// `linuxX64`, `mingwX64`, `androidNativeArm64`).
    pub const fn kotlin_native_target(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::MacOs => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("macosArm64"),
                Architecture::X86_64 => Some("macosX64"),
                _ => None,
            },
            TargetOs::Ios => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("iosArm64"),
                (Architecture::Aarch64(_), true) => Some("iosSimulatorArm64"),
                (Architecture::X86_64, true) => Some("iosX64"),
                _ => None,
            },
            TargetOs::TvOs => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("tvosArm64"),
                (Architecture::Aarch64(_), true) => Some("tvosSimulatorArm64"),
                (Architecture::X86_64, true) => Some("tvosX64"),
                _ => None,
            },
            TargetOs::WatchOs => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("watchosDeviceArm64"),
                (Architecture::Aarch64(_), true) => Some("watchosSimulatorArm64"),
                (Architecture::X86_64, true) => Some("watchosX64"),
                (Architecture::Arm(_), false) => Some("watchosArm32"),
                _ => None,
            },
            TargetOs::Linux if matches!(self.libc, Libc::Glibc) => match self.triple.architecture {
                Architecture::X86_64 => Some("linuxX64"),
                Architecture::Aarch64(_) => Some("linuxArm64"),
                _ => None,
            },
            TargetOs::Windows if self.is_windows_gnu() => match self.triple.architecture {
                Architecture::X86_64 => Some("mingwX64"),
                _ => None,
            },
            TargetOs::Android => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("androidNativeArm64"),
                Architecture::Arm(_) => Some("androidNativeArm32"),
                Architecture::X86_64 => Some("androidNativeX64"),
                Architecture::X86_32(_) => Some("androidNativeX86"),
                _ => None,
            },
            _ => None,
        }
    }

    /// .NET Runtime Identifier (RID), e.g. `linux-musl-arm64`, `osx-arm64`, `win-x64`.
    pub const fn dotnet_rid(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => match (self.libc, self.triple.architecture) {
                (Libc::Musl, Architecture::X86_64) => Some("linux-musl-x64"),
                (Libc::Musl, Architecture::Aarch64(_)) => Some("linux-musl-arm64"),
                (Libc::Musl, Architecture::Arm(_)) => Some("linux-musl-arm"),
                (Libc::Musl, Architecture::Riscv64(_)) => Some("linux-musl-riscv64"),
                (Libc::Musl, Architecture::LoongArch64) => Some("linux-musl-loongarch64"),
                (_, Architecture::X86_64) => Some("linux-x64"),
                (_, Architecture::Aarch64(_)) => Some("linux-arm64"),
                (_, Architecture::Arm(_)) => Some("linux-arm"),
                (_, Architecture::Riscv64(_)) => Some("linux-riscv64"),
                (_, Architecture::LoongArch64) => Some("linux-loongarch64"),
                (_, Architecture::Powerpc64le) => Some("linux-ppc64le"),
                (_, Architecture::S390x) => Some("linux-s390x"),
                _ => None,
            },
            TargetOs::MacOs => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("osx-arm64"),
                Architecture::X86_64 => Some("osx-x64"),
                _ => None,
            },
            TargetOs::Ios => match (self.triple.architecture, self.is_apple_simulator()) {
                (Architecture::Aarch64(_), false) => Some("ios-arm64"),
                (Architecture::Aarch64(_), true) => Some("iossimulator-arm64"),
                (Architecture::X86_64, true) => Some("iossimulator-x64"),
                _ => None,
            },
            TargetOs::Windows => match self.triple.architecture {
                Architecture::X86_64 => Some("win-x64"),
                Architecture::Aarch64(_) => Some("win-arm64"),
                Architecture::X86_32(_) => Some("win-x86"),
                Architecture::Arm(_) => Some("win-arm"),
                _ => None,
            },
            TargetOs::Android => match self.triple.architecture {
                Architecture::Aarch64(_) => Some("android-arm64"),
                Architecture::X86_64 => Some("android-x64"),
                Architecture::Arm(_) => Some("android-arm"),
                Architecture::X86_32(_) => Some("android-x86"),
                _ => None,
            },
            TargetOs::FreeBsd => match self.triple.architecture {
                Architecture::X86_64 => Some("freebsd-x64"),
                Architecture::Aarch64(_) => Some("freebsd-arm64"),
                _ => None,
            },
            TargetOs::Wasi => Some("wasi-wasm"),
            _ => None,
        }
    }

    /// Python PEP 425 / `maturin` wheel platform tag (e.g. `manylinux_2_31_x86_64`,
    /// `musllinux_1_2_aarch64`, `macosx_11_0_arm64`, `win_amd64`).
    pub fn python_platform_tag(&self) -> Option<String> {
        match self.os {
            TargetOs::Linux => {
                let arch = match self.triple.architecture {
                    Architecture::X86_64 => "x86_64",
                    Architecture::Aarch64(_) => "aarch64",
                    Architecture::X86_32(_) => "i686",
                    Architecture::Arm(_) => "armv7l",
                    Architecture::Riscv64(_) => "riscv64",
                    Architecture::LoongArch64 => "loongarch64",
                    Architecture::Powerpc64le => "ppc64le",
                    Architecture::S390x => "s390x",
                    _ => return None,
                };
                match self.libc {
                    Libc::Glibc => {
                        let ver = self
                            .qualifier()
                            .and_then(|q| q.glibc.as_deref())
                            .unwrap_or("2.17")
                            .replace('.', "_");
                        Some(format!("manylinux_{ver}_{arch}"))
                    }
                    Libc::Musl => Some(format!("musllinux_1_2_{arch}")),
                    _ => Some(format!("linux_{arch}")),
                }
            }
            TargetOs::MacOs => {
                let (default_ver, arch) = match self.triple.architecture {
                    Architecture::Aarch64(_) => ("11.0", "arm64"),
                    Architecture::X86_64 => ("10.15", "x86_64"),
                    _ => return None,
                };
                let ver = self
                    .qualifier()
                    .and_then(|q| q.min_os_version.as_deref())
                    .unwrap_or(default_ver)
                    .replace('.', "_");
                Some(format!("macosx_{ver}_{arch}"))
            }
            TargetOs::Windows => match self.triple.architecture {
                Architecture::X86_64 => Some("win_amd64".to_string()),
                Architecture::Aarch64(_) => Some("win_arm64".to_string()),
                Architecture::X86_32(_) => Some("win32".to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Official Go `GOOS` value per `https://go.dev/doc/install/source#environment`.
    ///
    /// Returns `None` for OSes without an official `GOOS` (including `ohos`,
    /// `wasip2`/`wasip3`, bare-metal, RTOS, etc.).
    pub const fn golang_os(&self) -> Option<&'static str> {
        match self.os {
            TargetOs::Linux => Some("linux"),
            TargetOs::MacOs => Some("darwin"),
            TargetOs::Ios => Some("ios"),
            TargetOs::Windows => Some("windows"),
            TargetOs::Android => Some("android"),
            TargetOs::FreeBsd => Some("freebsd"),
            TargetOs::NetBsd => Some("netbsd"),
            TargetOs::OpenBsd => Some("openbsd"),
            TargetOs::DragonFly => Some("dragonfly"),
            TargetOs::Illumos => Some("illumos"),
            TargetOs::Solaris => Some("solaris"),
            TargetOs::Aix => Some("aix"),
            TargetOs::Wasi => match self.wasm_abi() {
                Some(WasmAbi::WasiP1 | WasmAbi::WasiP1Threads) => Some("wasip1"),
                _ => None,
            },
            _ => None,
        }
    }

    /// Official Go `GOARCH` value per `https://go.dev/doc/install/source#environment`.
    pub const fn golang_arch(&self) -> Option<&'static str> {
        match self.triple.architecture {
            Architecture::X86_64 => Some("amd64"),
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::X86_32(_) => Some("386"),
            Architecture::Arm(_) => Some("arm"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::LoongArch64 => Some("loong64"),
            Architecture::Powerpc64 => Some("ppc64"),
            Architecture::Powerpc64le => Some("ppc64le"),
            Architecture::Mips32(
                Mips32Architecture::Mipsel | Mips32Architecture::Mipsisa32r6el,
            ) => Some("mipsle"),
            Architecture::Mips32(_) => Some("mips"),
            Architecture::Mips64(
                Mips64Architecture::Mips64el | Mips64Architecture::Mipsisa64r6el,
            ) => Some("mips64le"),
            Architecture::Mips64(_) => Some("mips64"),
            Architecture::S390x => Some("s390x"),
            Architecture::Wasm32 => Some("wasm"),
            _ => None,
        }
    }
}
