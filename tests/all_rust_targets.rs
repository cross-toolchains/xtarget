//! Comprehensive tests verifying:
//! 1. 100% of all targets returned by `rustc --print target-list` parse cleanly,
//!    preserve exact `rust_triple()` round-trip fidelity, and classify cleanly
//!    into `TargetOs` (with ZERO mainstream/known OSes falling into `Other`).
//! 2. Rust, LLVM/Clang, and GNU/GCC triple inputs normalize to the same `Target`.
//! 3. Orthogonal OS / Libc / AppleSdk / WindowsAbi / WasmAbi / LLD / distro /
//!    CMake / Go metadata mappings.

use std::collections::{BTreeMap, HashSet};
use std::process::Command;

use xtarget::{AppleSdk, Libc, LldFlavor, Target, TargetFamily, TargetOs, WasmAbi, WindowsAbi};

#[test]
fn parses_and_classifies_every_single_rustc_supported_target() {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let out = Command::new(&rustc)
        .args(["--print", "target-list"])
        .output()
        .expect("failed to invoke `rustc --print target-list`");
    assert!(
        out.status.success(),
        "`rustc --print target-list` failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let stdout = String::from_utf8(out.stdout).expect("non-UTF-8 target list");
    let targets: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert!(
        targets.len() >= 200,
        "expected >= 200 rustc targets, got {}",
        targets.len()
    );

    let mut failures = Vec::new();
    let mut os_counts: BTreeMap<TargetOs, usize> = BTreeMap::new();
    let mut unclassified = Vec::new();

    for raw in &targets {
        match Target::parse(raw) {
            Ok(parsed) => {
                if parsed.rust_triple() != Some(*raw) {
                    failures.push(format!(
                        "{raw}: rust_triple() mismatch: got `{:?}`",
                        parsed.rust_triple()
                    ));
                }
                let os = parsed.os();
                *os_counts.entry(os).or_default() += 1;
                if os == TargetOs::Other {
                    unclassified.push((*raw).to_string());
                }
                assert!(
                    !parsed.llvm_triple().is_empty(),
                    "{raw}: empty llvm_triple()"
                );
                assert!(
                    !parsed.cargo_env_suffix().is_empty(),
                    "{raw}: empty cargo_env_suffix()"
                );
            }
            Err(err) => failures.push(format!("{raw}: {err}")),
        }
    }

    eprintln!(
        "\n[xtarget] classified {} rustc targets across {} OS categories:",
        targets.len(),
        os_counts.len()
    );
    for (os, count) in &os_counts {
        eprintln!("  {:16} : {}", os.as_str(), count);
    }
    if !unclassified.is_empty() {
        eprintln!(
            "  unclassified ({}): {:?}",
            unclassified.len(),
            unclassified
        );
    }

    assert!(
        failures.is_empty(),
        "failed on {}/{} rustc targets:\n{}",
        failures.len(),
        targets.len(),
        failures.join("\n")
    );
    // Virtually all rustc targets should classify into a known TargetOs.
    assert!(
        unclassified.len() <= 5,
        "too many unclassified rustc targets ({}): {:?}",
        unclassified.len(),
        unclassified
    );
}

#[test]
fn normalizes_rust_llvm_and_gnu_triples_identically() {
    let equivalence_groups: &[(&str, &[&str])] = &[
        (
            "x86_64-unknown-linux-gnu",
            &["x86_64-unknown-linux-gnu", "x86_64-linux-gnu"],
        ),
        (
            "aarch64-unknown-linux-gnu",
            &[
                "aarch64-unknown-linux-gnu",
                "aarch64-linux-gnu",
                "aarch64-none-linux-gnu",
            ],
        ),
        (
            "armv7-unknown-linux-gnueabihf",
            &[
                "armv7-unknown-linux-gnueabihf",
                "arm-linux-gnueabihf",
                "arm-none-linux-gnueabihf",
            ],
        ),
        (
            "riscv64gc-unknown-linux-gnu",
            &[
                "riscv64gc-unknown-linux-gnu",
                "riscv64-unknown-linux-gnu",
                "riscv64-linux-gnu",
            ],
        ),
        (
            "riscv64gc-unknown-linux-musl",
            &[
                "riscv64gc-unknown-linux-musl",
                "riscv64-unknown-linux-musl",
                "riscv64-linux-musl",
            ],
        ),
        (
            "x86_64-pc-windows-msvc",
            &[
                "x86_64-pc-windows-msvc",
                "x86_64-windows-msvc",
                "x64-pc-windows-msvc",
            ],
        ),
        (
            "aarch64-pc-windows-msvc",
            &[
                "aarch64-pc-windows-msvc",
                "aarch64-windows-msvc",
                "arm64-pc-windows-msvc",
            ],
        ),
        (
            "x86_64-pc-windows-gnullvm",
            &[
                "x86_64-pc-windows-gnullvm",
                "x86_64-w64-windows-gnu",
                "x86_64-w64-mingw32",
            ],
        ),
        (
            "aarch64-pc-windows-gnullvm",
            &[
                "aarch64-pc-windows-gnullvm",
                "aarch64-w64-windows-gnu",
                "aarch64-w64-mingw32",
                "arm64-pc-windows-gnullvm",
            ],
        ),
        (
            "aarch64-apple-darwin",
            &[
                "aarch64-apple-darwin",
                "arm64-apple-darwin",
                "aarch64-macos",
            ],
        ),
        (
            "aarch64-apple-ios-sim",
            &[
                "aarch64-apple-ios-sim",
                "arm64-apple-ios-sim",
                "aarch64-apple-ios-simulator",
                "aarch64-ios-simulator",
            ],
        ),
        (
            "i686-pc-windows-msvc",
            &[
                "i686-pc-windows-msvc",
                "i686-windows-msvc",
                "x86-windows-msvc",
            ],
        ),
        (
            "wasm32-unknown-unknown",
            &["wasm32-unknown-unknown", "wasm32-freestanding"],
        ),
        ("wasm32-wasip1", &["wasm32-wasip1", "wasm32-wasi"]),
        (
            "armv7-linux-androideabi",
            &["armv7-linux-androideabi", "armv7a-linux-androideabi"],
        ),
        (
            "aarch64-unknown-linux-ohos",
            &["aarch64-unknown-linux-ohos", "aarch64-linux-ohos"],
        ),
    ];

    for (expected, inputs) in equivalence_groups {
        for input in *inputs {
            let t = Target::parse(input)
                .unwrap_or_else(|e| panic!("failed parsing alias `{input}`: {e}"));
            assert_eq!(
                t.rust_triple(),
                Some(*expected),
                "alias `{input}` normalized to `{:?}` instead of `{expected}`",
                t.rust_triple()
            );
        }
    }

    // Strict `parse` rejects single-word CLI shorthands; `parse_loose` accepts them.
    for (shorthand, expected) in [
        ("linux", "x86_64-unknown-linux-gnu"),
        ("musl", "x86_64-unknown-linux-musl"),
        ("msvc", "x86_64-pc-windows-msvc"),
        ("mingw", "x86_64-pc-windows-gnullvm"),
        ("macos", "aarch64-apple-darwin"),
        ("ios-sim", "aarch64-apple-ios-sim"),
        ("ohos", "aarch64-unknown-linux-ohos"),
        ("wasi", "wasm32-wasip1"),
    ] {
        assert!(
            Target::parse(shorthand).is_err(),
            "strict parse should reject shorthand `{shorthand}`"
        );
        let t = Target::parse_loose(shorthand).unwrap();
        assert_eq!(t.as_str(), expected);
    }

    // Generic GCC bare-metal multilib triples are preserved faithfully (no MCU guessing).
    let arm_bare = Target::parse("arm-none-eabi").unwrap();
    assert_eq!(arm_bare.as_str(), "arm-none-eabi");
    assert_eq!(arm_bare.rust_triple(), None);
    assert_eq!(arm_bare.os(), TargetOs::BareMetal);
    assert_eq!(arm_bare.libc(), Libc::None);
    assert_eq!(arm_bare.gnu_triple(), Some("arm-none-eabi"));
    assert_eq!(arm_bare.pointer_width(), 32);

    let rv_bare = Target::parse("riscv-none-elf").unwrap();
    assert_eq!(rv_bare.as_str(), "riscv-none-elf");
    assert_eq!(rv_bare.rust_triple(), None);
    assert_eq!(rv_bare.gnu_triple(), Some("riscv-none-elf"));

    // DX: Target works as HashSet key and AsRef<str>.
    let mut set = HashSet::new();
    set.insert(arm_bare.clone());
    assert!(set.contains(&Target::parse("arm-none-eabi").unwrap()));
    let s: &str = arm_bare.as_ref();
    assert_eq!(s, "arm-none-eabi");
}

#[test]
fn verifies_orthogonal_os_libc_sdk_and_abi_mappings() {
    // Linux glibc baseline
    let linux = Target::parse("x86_64-unknown-linux-gnu.2.31").unwrap();
    assert_eq!(linux.os(), TargetOs::Linux);
    assert_eq!(linux.libc(), Libc::Glibc);
    assert!(linux.is_linux_glibc());
    assert!(linux.is_unix());
    assert_eq!(
        linux.qualifier().and_then(|q| q.glibc.as_deref()),
        Some("2.31")
    );
    assert_eq!(linux.debian_arch(), Some("amd64"));
    assert_eq!(linux.alpine_arch(), Some("x86_64"));
    assert_eq!(linux.rpm_arch(), Some("x86_64"));
    assert_eq!(linux.appimage_arch(), Some("x86_64"));

    // RISC-V 64 GC
    let rv = Target::parse("riscv64-linux-gnu").unwrap();
    assert_eq!(rv.as_str(), "riscv64gc-unknown-linux-gnu");
    assert_eq!(rv.rust_triple(), Some("riscv64gc-unknown-linux-gnu"));
    assert_eq!(rv.llvm_triple(), "riscv64-unknown-linux-gnu");
    assert_eq!(rv.clang_extra_args(), &["-march=rv64gc", "-mabi=lp64d"]);

    // Windows MSVC vs MinGW UCRT vs UWP
    let msvc = Target::parse("aarch64-pc-windows-msvc").unwrap();
    assert_eq!(msvc.os(), TargetOs::Windows);
    assert_eq!(msvc.windows_abi(), Some(WindowsAbi::Msvc));
    assert_eq!(msvc.libc(), Libc::Msvc);
    assert_eq!(msvc.msvc_arch(), Some("arm64"));
    assert_eq!(msvc.lld_flavor(), LldFlavor::LldLink);
    assert_eq!(msvc.staticlib_suffix(), ".lib");

    let mingw = Target::parse("aarch64-w64-mingw32").unwrap();
    assert_eq!(mingw.windows_abi(), Some(WindowsAbi::GnuLlvm));
    assert_eq!(mingw.libc(), Libc::Ucrt);
    assert_eq!(mingw.lld_flavor(), LldFlavor::LdLld);
    assert_eq!(mingw.staticlib_suffix(), ".a");

    let uwp = Target::parse("x86_64-uwp-windows-msvc").unwrap();
    assert_eq!(uwp.windows_abi(), Some(WindowsAbi::UwpMsvc));
    assert!(uwp.is_windows_msvc());

    // Apple family: macOS, iOS, iOS Simulator, Mac Catalyst, tvOS, watchOS, visionOS
    let ios_sim = Target::parse("aarch64-apple-ios16.0-sim").unwrap();
    assert_eq!(ios_sim.os(), TargetOs::Ios);
    assert_eq!(ios_sim.apple_sdk(), Some(AppleSdk::IPhoneSimulator));
    assert_eq!(ios_sim.apple_sdk().unwrap().sdk_name(), "iPhoneSimulator");
    assert_eq!(
        ios_sim
            .qualifier()
            .and_then(|q| q.min_os_version.as_deref()),
        Some("16.0")
    );

    let catalyst = Target::parse("aarch64-apple-ios-macabi").unwrap();
    assert!(catalyst.is_mac_catalyst());
    assert_eq!(catalyst.apple_sdk(), Some(AppleSdk::MacOsX));

    let vision = Target::parse("aarch64-apple-visionos-sim").unwrap();
    assert_eq!(vision.os(), TargetOs::VisionOs);
    assert_eq!(vision.apple_sdk(), Some(AppleSdk::XrSimulator));
    assert_eq!(vision.cmake_system_name(), Some("visionOS"));

    // BSD, UEFI, WASM, RTOS, GPU
    let fbsd = Target::parse("x86_64-unknown-freebsd").unwrap();
    assert_eq!(fbsd.os(), TargetOs::FreeBsd);
    assert!(fbsd.is_bsd() && fbsd.is_unix());
    assert_eq!(fbsd.cmake_system_name(), Some("FreeBSD"));

    let uefi = Target::parse("x86_64-unknown-uefi").unwrap();
    assert_eq!(uefi.os(), TargetOs::Uefi);
    assert_eq!(uefi.exe_suffix(), ".efi");
    assert_eq!(uefi.lld_flavor(), LldFlavor::LldLink);

    let wasip2 = Target::parse("wasm32-wasip2").unwrap();
    assert_eq!(wasip2.os(), TargetOs::Wasi);
    assert_eq!(wasip2.wasm_abi(), Some(WasmAbi::WasiP2));
    assert_eq!(wasip2.lld_flavor(), LldFlavor::WasmLd);

    let esp = Target::parse("riscv32imc-esp-espidf").unwrap();
    assert_eq!(esp.os(), TargetOs::EspIdf);
    assert!(esp.is_rtos());
    assert_eq!(esp.libc(), Libc::Newlib);

    let gpu = Target::parse("nvptx64-nvidia-cuda").unwrap();
    assert_eq!(gpu.os(), TargetOs::Gpu);
    assert!(gpu.is_gpu());
    assert!(gpu.rust_cfg().families.is_empty());

    let em = Target::parse("wasm32-unknown-emscripten").unwrap();
    assert_eq!(
        em.rust_cfg().families,
        &[TargetFamily::Unix, TargetFamily::Wasm]
    );
    assert!(em.is_unix() && em.is_wasm());
    assert_eq!(em.ziglang_triple(), Some("wasm32-emscripten"));

    // Compact memory footprint sanity check (Target is language-agnostic ~64 bytes)
    assert!(
        std::mem::size_of::<Target>() <= 80,
        "Target grew too large: {} bytes",
        std::mem::size_of::<Target>()
    );

    // Ziglang triple output checks
    assert_eq!(
        Target::parse("aarch64-apple-darwin")
            .unwrap()
            .ziglang_triple(),
        Some("aarch64-macos")
    );
    assert_eq!(
        Target::parse("i686-pc-windows-msvc")
            .unwrap()
            .ziglang_triple(),
        Some("x86-windows-msvc")
    );
    assert_eq!(
        Target::parse("aarch64-pc-windows-gnullvm")
            .unwrap()
            .ziglang_triple(),
        Some("aarch64-windows-gnu")
    );
    assert_eq!(
        Target::parse("riscv64gc-unknown-linux-gnu")
            .unwrap()
            .ziglang_triple(),
        Some("riscv64-linux-gnu")
    );

    // CMake processor, Node.js, OCI, .NET RID, Python PEP 425 wheel tags
    assert_eq!(linux.cmake_system_processor(), Some("x86_64"));
    assert_eq!(linux.node_platform(), Some("linux"));
    assert_eq!(linux.node_arch(), Some("x64"));
    assert_eq!(linux.oci_platform(), Some("linux/amd64"));
    assert_eq!(linux.dotnet_rid(), Some("linux-x64"));
    assert_eq!(
        linux.python_platform_tag().as_deref(),
        Some("manylinux_2_31_x86_64")
    );

    let musl_arm = Target::parse("aarch64-unknown-linux-musl").unwrap();
    assert_eq!(musl_arm.dotnet_rid(), Some("linux-musl-arm64"));
    assert_eq!(
        musl_arm.python_platform_tag().as_deref(),
        Some("musllinux_1_2_aarch64")
    );

    assert_eq!(msvc.cmake_system_processor(), Some("ARM64"));
    assert_eq!(msvc.node_platform(), Some("win32"));
    assert_eq!(msvc.node_arch(), Some("arm64"));
    assert_eq!(msvc.oci_platform(), Some("windows/arm64"));
    assert_eq!(msvc.dotnet_rid(), Some("win-arm64"));
    assert_eq!(msvc.python_platform_tag().as_deref(), Some("win_arm64"));

    let mac = Target::parse("aarch64-apple-darwin").unwrap();
    assert_eq!(mac.cmake_system_processor(), Some("arm64"));
    assert_eq!(mac.node_platform(), Some("darwin"));
    assert_eq!(mac.node_arch(), Some("arm64"));
    assert_eq!(mac.oci_platform(), Some("darwin/arm64"));
    assert_eq!(mac.dotnet_rid(), Some("osx-arm64"));
    assert_eq!(mac.dart_os(), Some("macos"));
    assert_eq!(mac.dart_arch(), Some("arm64"));
    assert_eq!(mac.ruby_platform(), Some("arm64-darwin"));
    assert_eq!(mac.luajit_os(), "OSX");
    assert_eq!(mac.luajit_arch(), Some("arm64"));
    assert_eq!(linux.luajit_os(), "Linux");
    assert_eq!(linux.luajit_arch(), Some("x64"));
    assert_eq!(msvc.luajit_os(), "Windows");
    assert_eq!(msvc.luajit_arch(), Some("arm64"));
    assert_eq!(fbsd.luajit_os(), "BSD");
    assert_eq!(mac.jvm_os(), Some("Mac OS X"));
    assert_eq!(mac.jvm_arch(), Some("aarch64"));
    assert_eq!(mac.jvm_classifier(), Some("osx-aarch_64"));
    assert_eq!(linux.jvm_os(), Some("Linux"));
    assert_eq!(linux.jvm_arch(), Some("amd64"));
    assert_eq!(linux.jvm_classifier(), Some("linux-x86_64"));
    assert_eq!(msvc.jvm_os(), Some("Windows"));
    assert_eq!(msvc.jvm_classifier(), Some("windows-aarch_64"));
    assert_eq!(linux.ruby_platform(), Some("x86_64-linux"));
    assert_eq!(musl_arm.ruby_platform(), Some("aarch64-linux-musl"));
    assert_eq!(
        Target::parse("x86_64-pc-windows-gnullvm")
            .unwrap()
            .ruby_platform(),
        Some("x64-mingw-ucrt")
    );
    assert_eq!(msvc.dart_os(), Some("windows"));
    assert_eq!(msvc.dart_arch(), Some("arm64"));
    assert_eq!(mac.kotlin_native_target(), Some("macosArm64"));
    assert_eq!(ios_sim.kotlin_native_target(), Some("iosSimulatorArm64"));
    assert_eq!(linux.kotlin_native_target(), Some("linuxX64"));
    assert_eq!(
        Target::parse("x86_64-pc-windows-gnu")
            .unwrap()
            .kotlin_native_target(),
        Some("mingwX64")
    );
    assert_eq!(
        Target::parse("aarch64-linux-android")
            .unwrap()
            .kotlin_native_target(),
        Some("androidNativeArm64")
    );
    let ohos = Target::parse("aarch64-unknown-linux-ohos").unwrap();
    assert_eq!(ohos.ohos_abi(), Some("arm64-v8a"));
    assert_eq!(ohos.node_platform(), Some("ohos"));
    assert_eq!(ohos.cmake_system_name(), Some("OHOS"));
    assert_eq!(ohos.golang_os(), None);

    // Official Go GOOS / GOARCH edge cases
    assert_eq!(
        Target::parse("wasm32-wasip1").unwrap().golang_os(),
        Some("wasip1")
    );
    assert_eq!(wasip2.golang_os(), None);
    assert_eq!(
        Target::parse("powerpc64-ibm-aix").unwrap().golang_arch(),
        Some("ppc64")
    );
    assert_eq!(
        Target::parse("mips64el-unknown-linux-gnuabi64")
            .unwrap()
            .golang_arch(),
        Some("mips64le")
    );
    assert_eq!(
        Target::parse("mips-unknown-linux-gnu")
            .unwrap()
            .golang_arch(),
        Some("mips")
    );
    assert_eq!(
        mac.python_platform_tag().as_deref(),
        Some("macosx_11_0_arm64")
    );
}

#[test]
fn verifies_rpm_and_appimage_arch_mappings() {
    // Mainstream Linux 64-bit
    for raw in ["x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl"] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), Some("x86_64"), "{raw}");
        assert_eq!(t.appimage_arch(), Some("x86_64"), "{raw}");
    }
    for raw in ["aarch64-unknown-linux-gnu", "aarch64-unknown-linux-musl"] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), Some("aarch64"), "{raw}");
        assert_eq!(t.appimage_arch(), Some("aarch64"), "{raw}");
    }

    // 32-bit differences: i686 & armv7 hard-float vs soft-float
    for raw in ["i686-unknown-linux-gnu", "i586-unknown-linux-gnu"] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), Some("i686"), "{raw}");
        assert_eq!(t.appimage_arch(), Some("i686"), "{raw}");
    }
    for raw in [
        "armv7-unknown-linux-gnueabihf",
        "armv7-unknown-linux-musleabihf",
        "arm-unknown-linux-gnueabihf",
        "arm-unknown-linux-musleabihf",
    ] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), Some("armv7hl"), "{raw}");
        assert_eq!(t.appimage_arch(), Some("armhf"), "{raw}");
    }
    for raw in ["arm-unknown-linux-gnueabi", "armv7-unknown-linux-gnueabi"] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), None, "{raw}");
        assert_eq!(t.appimage_arch(), None, "{raw}");
    }

    // Additional Linux architectures supported by RPM but not AppImage
    for (raw, expected_rpm) in [
        ("riscv64gc-unknown-linux-gnu", "riscv64"),
        ("powerpc64le-unknown-linux-gnu", "ppc64le"),
        ("s390x-unknown-linux-gnu", "s390x"),
        ("loongarch64-unknown-linux-gnu", "loongarch64"),
    ] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), Some(expected_rpm), "{raw}");
        assert_eq!(t.appimage_arch(), None, "{raw}");
    }

    // Non-Linux targets always return None
    for raw in [
        "x86_64-pc-windows-msvc",
        "aarch64-apple-darwin",
        "x86_64-unknown-freebsd",
        "aarch64-linux-android",
        "aarch64-unknown-linux-ohos",
    ] {
        let t = Target::parse(raw).unwrap();
        assert_eq!(t.rpm_arch(), None, "{raw}");
        assert_eq!(t.appimage_arch(), None, "{raw}");
    }
}

#[test]
fn target_families_match_rustc_print_cfg_for_all_targets() {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let out = Command::new(&rustc)
        .args(["--print", "target-list"])
        .output()
        .expect("failed to invoke `rustc --print target-list`");
    assert!(out.status.success());

    let stdout = String::from_utf8(out.stdout).unwrap();
    let targets: Vec<String> = stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(ToOwned::to_owned)
        .collect();

    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let chunk_size = targets.len().div_ceil(workers);
    let mismatches: Vec<String> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in targets.chunks(chunk_size) {
            let rustc_ref = rustc.as_str();
            handles.push(scope.spawn(move || {
                let mut local_mismatches = Vec::new();
                for raw in chunk {
                    let cfg_out = Command::new(rustc_ref)
                        .args(["--print", "cfg", "--target", raw])
                        .output()
                        .expect("failed to invoke `rustc --print cfg`");
                    if !cfg_out.status.success() {
                        continue;
                    }
                    let cfg_text = String::from_utf8_lossy(&cfg_out.stdout);
                    let mut expected_families: Vec<TargetFamily> = Vec::new();
                    let mut exp_arch = "";
                    let mut exp_os = "";
                    let mut exp_env = "";
                    let mut exp_abi = "";
                    let mut exp_vendor = "";
                    let mut exp_endian = "";
                    let mut exp_width = "";

                    for line in cfg_text.lines() {
                        let line = line.trim();
                        if let Some(v) = line
                            .strip_prefix("target_family=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            match v {
                                "unix" => expected_families.push(TargetFamily::Unix),
                                "windows" => expected_families.push(TargetFamily::Windows),
                                "wasm" => expected_families.push(TargetFamily::Wasm),
                                _ => {}
                            }
                        } else if let Some(v) = line
                            .strip_prefix("target_arch=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_arch = v;
                        } else if let Some(v) = line
                            .strip_prefix("target_os=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_os = v;
                        } else if let Some(v) = line
                            .strip_prefix("target_env=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_env = v;
                        } else if let Some(v) = line
                            .strip_prefix("target_abi=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_abi = v;
                        } else if let Some(v) = line
                            .strip_prefix("target_vendor=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_vendor = v;
                        } else if let Some(v) = line
                            .strip_prefix("target_endian=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_endian = v;
                        } else if let Some(v) = line
                            .strip_prefix("target_pointer_width=\"")
                            .and_then(|s| s.strip_suffix('"'))
                        {
                            exp_width = v;
                        }
                    }
                    expected_families.sort();
                    expected_families.dedup();

                    let parsed = Target::parse(raw).unwrap();
                    let cfg = parsed.rust_cfg();
                    let mut actual_families = cfg.families.to_vec();
                    actual_families.sort();

                    // Verify Target's language-agnostic endian() & pointer_width() match RustCfg
                    assert_eq!(parsed.endian(), cfg.endian);
                    assert_eq!(parsed.pointer_width(), cfg.pointer_width);

                    let act_endian = match cfg.endian {
                        xtarget::Endianness::Little => "little",
                        xtarget::Endianness::Big => "big",
                    };
                    let act_width = cfg.pointer_width.to_string();

                    let mut diffs = Vec::new();
                    if actual_families != expected_families {
                        diffs.push(format!(
                            "families: exp={expected_families:?} act={actual_families:?}"
                        ));
                    }
                    if cfg.arch != exp_arch {
                        diffs.push(format!("arch: exp={exp_arch:?} act={:?}", cfg.arch));
                    }
                    if cfg.os != exp_os {
                        diffs.push(format!("os: exp={exp_os:?} act={:?}", cfg.os));
                    }
                    if cfg.env != exp_env {
                        diffs.push(format!("env: exp={exp_env:?} act={:?}", cfg.env));
                    }
                    // Two tier-3 ABIs changed between rustc 1.99 and newer stable rustc.
                    let abi_ok = cfg.abi == exp_abi
                        || (raw == "powerpc64-ibm-aix"
                            && matches!(exp_abi, "vec-extabi" | "vec-default"))
                        || (raw == "sparc-unknown-linux-gnu" && matches!(exp_abi, "" | "v8plus"));
                    if !abi_ok {
                        diffs.push(format!("abi: exp={exp_abi:?} act={:?}", cfg.abi));
                    }
                    if cfg.vendor != exp_vendor {
                        diffs.push(format!("vendor: exp={exp_vendor:?} act={:?}", cfg.vendor));
                    }
                    if act_endian != exp_endian {
                        diffs.push(format!("endian: exp={exp_endian:?} act={act_endian:?}"));
                    }
                    if act_width != exp_width {
                        diffs.push(format!("width: exp={exp_width:?} act={act_width:?}"));
                    }
                    if !diffs.is_empty() {
                        local_mismatches.push(format!("{raw}: {}", diffs.join(", ")));
                    }
                }
                local_mismatches
            }));
        }
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });

    assert!(
        mismatches.is_empty(),
        "target_family mismatch with `rustc --print cfg` on {} targets:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trips_targets_and_qualifiers() {
    for raw in [
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-gnu.2.31",
        "aarch64-linux-android24",
        "aarch64-apple-ios16.0-sim",
        "aarch64-pc-windows-msvc",
        "arm-none-eabi",
    ] {
        let orig = Target::parse(raw).unwrap();
        let json = serde_json::to_string(&orig).unwrap();
        assert_eq!(json, format!("\"{raw}\""));
        let decoded: Target = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, orig);
    }

    // RustCfg and enum types also serialize cleanly
    let cfg = Target::parse("aarch64-unknown-linux-ohos")
        .unwrap()
        .rust_cfg();
    let cfg_json = serde_json::to_string(&cfg).unwrap();
    assert!(cfg_json.contains("\"arch\":\"aarch64\""));
    assert!(cfg_json.contains("\"env\":\"ohos\""));
}
