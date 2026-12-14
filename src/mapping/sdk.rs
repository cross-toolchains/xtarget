//! OS distribution and platform SDK architecture/ABI names
//! (Debian, Alpine, RPM, AppImage, MSVC/Windows SDK, Android NDK, OpenHarmony NDK, Apple SDK).

use target_lexicon::{Architecture, ArmArchitecture, Environment};

use crate::Target;

/// OS distribution and platform SDK architecture/ABI identifiers.
impl Target {
    /// Debian package architecture name (`amd64`, `arm64`, `armhf`, `riscv64`, ...).
    pub const fn debian_arch(&self) -> Option<&'static str> {
        if !self.is_linux() {
            return None;
        }
        match self.triple.architecture {
            Architecture::X86_64 => Some("amd64"),
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::X86_32(_) => Some("i386"),
            Architecture::Arm(ArmArchitecture::Armv7 | ArmArchitecture::Arm)
                if matches!(
                    self.triple.environment,
                    Environment::Gnueabihf | Environment::Musleabihf
                ) =>
            {
                Some("armhf")
            }
            Architecture::Arm(_) => Some("armel"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::Powerpc64le => Some("ppc64el"),
            Architecture::S390x => Some("s390x"),
            Architecture::LoongArch64 => Some("loong64"),
            _ => None,
        }
    }

    /// Alpine Linux package architecture name (`x86_64`, `aarch64`, `armv7`, `riscv64`, ...).
    pub const fn alpine_arch(&self) -> Option<&'static str> {
        if !self.is_linux() {
            return None;
        }
        match self.triple.architecture {
            Architecture::X86_64 => Some("x86_64"),
            Architecture::Aarch64(_) => Some("aarch64"),
            Architecture::X86_32(_) => Some("x86"),
            Architecture::Arm(_) => Some("armv7"),
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::Powerpc64le => Some("ppc64le"),
            Architecture::S390x => Some("s390x"),
            Architecture::LoongArch64 => Some("loongarch64"),
            _ => None,
        }
    }

    /// RPM `%_target_cpu` architecture name (`x86_64`, `aarch64`, `i686`, `armv7hl`, ...).
    pub const fn rpm_arch(&self) -> Option<&'static str> {
        if !self.is_linux() {
            return None;
        }
        match self.triple.architecture {
            Architecture::X86_64 => Some("x86_64"),
            Architecture::Aarch64(_) => Some("aarch64"),
            Architecture::X86_32(_) => Some("i686"),
            Architecture::Arm(ArmArchitecture::Armv7 | ArmArchitecture::Arm)
                if matches!(
                    self.triple.environment,
                    Environment::Gnueabihf | Environment::Musleabihf
                ) =>
            {
                Some("armv7hl")
            }
            Architecture::Riscv64(_) => Some("riscv64"),
            Architecture::Powerpc64le => Some("ppc64le"),
            Architecture::S390x => Some("s390x"),
            Architecture::LoongArch64 => Some("loongarch64"),
            _ => None,
        }
    }

    /// Official AppImage `ARCH` architecture name (`x86_64`, `aarch64`, `i686`, `armhf`).
    pub const fn appimage_arch(&self) -> Option<&'static str> {
        if !self.is_linux() {
            return None;
        }
        match self.triple.architecture {
            Architecture::X86_64 => Some("x86_64"),
            Architecture::Aarch64(_) => Some("aarch64"),
            Architecture::X86_32(_) => Some("i686"),
            Architecture::Arm(ArmArchitecture::Armv7 | ArmArchitecture::Arm)
                if matches!(
                    self.triple.environment,
                    Environment::Gnueabihf | Environment::Musleabihf
                ) =>
            {
                Some("armhf")
            }
            _ => None,
        }
    }

    /// MSVC / Windows SDK architecture directory name (`x64`, `arm64`, `x86`, `arm`).
    pub const fn msvc_arch(&self) -> Option<&'static str> {
        if !self.is_windows() {
            return None;
        }
        match self.triple.architecture {
            Architecture::X86_64 => Some("x64"),
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::X86_32(_) => Some("x86"),
            Architecture::Arm(_) => Some("arm"),
            _ => None,
        }
    }

    /// Android NDK ABI directory name (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`).
    pub const fn android_abi(&self) -> Option<&'static str> {
        if !self.is_android() {
            return None;
        }
        match self.triple.architecture {
            Architecture::Aarch64(_) => Some("arm64-v8a"),
            Architecture::Arm(_) => Some("armeabi-v7a"),
            Architecture::X86_64 => Some("x86_64"),
            Architecture::X86_32(_) => Some("x86"),
            _ => None,
        }
    }

    /// OpenHarmony NDK ABI name (`arm64-v8a`, `armeabi-v7a`, `x86_64`).
    ///
    /// Used for `build-profile.json5` (`abiFilters`), HAP/HAR `libs/<abi>/`
    /// directories, and CMake's `-DOHOS_ARCH=<abi>` parameter.
    pub const fn ohos_abi(&self) -> Option<&'static str> {
        if !self.is_ohos() {
            return None;
        }
        match self.triple.architecture {
            Architecture::Aarch64(_) => Some("arm64-v8a"),
            Architecture::Arm(_) => Some("armeabi-v7a"),
            Architecture::X86_64 => Some("x86_64"),
            _ => None,
        }
    }

    /// Apple SDK architecture name (`arm64`, `x86_64`).
    pub const fn apple_arch(&self) -> Option<&'static str> {
        if !self.is_apple() {
            return None;
        }
        match self.triple.architecture {
            Architecture::Aarch64(_) => Some("arm64"),
            Architecture::X86_64 => Some("x86_64"),
            _ => None,
        }
    }
}
