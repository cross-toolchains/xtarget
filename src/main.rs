//! CLI for `xtarget` (gated behind the default `cli` feature).

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;
use xtarget::{Endianness, Libc, RustCfg, Target, WasmAbi, WindowsAbi};

#[derive(Parser)]
#[command(
    name = "xtarget",
    version,
    about = "Cross-toolchain target triple normalization and metadata mapping."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print the normalized host target triple.
    Host,

    /// Show target metadata (defaults to host).
    Info {
        /// Target triple (omit or pass `host` for the current build host).
        target: Option<String>,
        /// Format output as pretty JSON.
        #[arg(long)]
        json: bool,
        /// Accept CLI shorthands (linux, musl, msvc, macos, ios-sim, ohos, wasi, ...).
        #[arg(short, long)]
        loose: bool,
    },

    /// Print a single field value (for scripts, Makefiles, and CI).
    Get {
        /// Field name (e.g. `llvm-triple`, `debian-arch`, `rust-cfg.env`, `ohos-abi`).
        field: String,
        /// Target triple (omit or pass `host` for the current build host).
        target: Option<String>,
        /// Accept CLI shorthands (linux, musl, msvc, macos, ios-sim, ohos, wasi, ...).
        #[arg(short, long)]
        loose: bool,
        /// Exit 0 with an empty line when a field is unset for the target.
        #[arg(long)]
        allow_empty: bool,
    },

    /// Emit environment variables for shells or CI runners.
    Env {
        /// Target triple (omit or pass `host` for the current build host).
        target: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = EnvFormat::Sh)]
        format: EnvFormat,
        /// Accept CLI shorthands (linux, musl, msvc, macos, ios-sim, ohos, wasi, ...).
        #[arg(short, long)]
        loose: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum EnvFormat {
    Sh,
    #[value(alias = "pwsh")]
    Powershell,
    GithubEnv,
    GithubOutput,
    Json,
}

#[derive(Serialize)]
struct InfoOutput<'a> {
    triple: &'a str,
    os: &'static str,
    libc: &'static str,
    endian: &'static str,
    pointer_width: u8,
    rust_triple: Option<&'a str>,
    llvm_triple: String,
    clang_extra_args: &'static [&'static str],
    gnu_triple: Option<&'static str>,
    ziglang_triple: Option<&'static str>,
    lld_flavor: &'static str,
    cargo_env_suffix: String,
    cc_rs_env_suffix: String,
    rust_cfg: RustCfg,
    cmake_system_name: Option<&'static str>,
    cmake_system_processor: Option<&'static str>,
    debian_arch: Option<&'static str>,
    alpine_arch: Option<&'static str>,
    rpm_arch: Option<&'static str>,
    appimage_arch: Option<&'static str>,
    msvc_arch: Option<&'static str>,
    apple_sdk: Option<&'static str>,
    apple_arch: Option<&'static str>,
    android_abi: Option<&'static str>,
    ohos_abi: Option<&'static str>,
    node_platform: Option<&'static str>,
    node_arch: Option<&'static str>,
    python_platform_tag: Option<String>,
    golang_os: Option<&'static str>,
    golang_arch: Option<&'static str>,
    dotnet_rid: Option<&'static str>,
    oci_platform: Option<&'static str>,
    exe_suffix: &'static str,
    dylib_suffix: &'static str,
    staticlib_suffix: &'static str,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Commands::Host => {
            println!("{}", Target::host());
            Ok(())
        }
        Commands::Info {
            target,
            json,
            loose,
        } => {
            let t = parse_target_arg(target.as_deref(), loose)?;
            if json {
                let info = build_info(&t);
                let text = serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?;
                println!("{text}");
            } else {
                print_info_table(&t);
            }
            Ok(())
        }
        Commands::Get {
            field,
            target,
            loose,
            allow_empty,
        } => {
            let t = parse_target_arg(target.as_deref(), loose)?;
            match lookup_field(&t, &field)? {
                Some(v) => {
                    println!("{v}");
                    Ok(())
                }
                None if allow_empty => {
                    println!();
                    Ok(())
                }
                None => Err(format!(
                    "field `{field}` is not defined for target `{}`",
                    t.as_str()
                )),
            }
        }
        Commands::Env {
            target,
            format,
            loose,
        } => {
            let t = parse_target_arg(target.as_deref(), loose)?;
            let pairs = collect_env_pairs(&t);
            match format {
                EnvFormat::Sh => {
                    for (k, v) in &pairs {
                        println!("export {k}='{}'", v.replace('\'', "'\\''"));
                    }
                }
                EnvFormat::Powershell => {
                    for (k, v) in &pairs {
                        println!("$env:{k} = '{}'", v.replace('\'', "''"));
                    }
                }
                EnvFormat::GithubEnv => {
                    for (k, v) in &pairs {
                        println!("{k}={v}");
                    }
                }
                EnvFormat::GithubOutput => {
                    for (k, v) in &pairs {
                        let lower = k.strip_prefix("XTARGET_").unwrap_or(k).to_ascii_lowercase();
                        println!("{lower}={v}");
                    }
                }
                EnvFormat::Json => {
                    let map: std::collections::BTreeMap<&str, &str> =
                        pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
                    let text = serde_json::to_string_pretty(&map).map_err(|e| e.to_string())?;
                    println!("{text}");
                }
            }
            Ok(())
        }
    }
}

fn parse_target_arg(raw: Option<&str>, loose: bool) -> Result<Target, String> {
    match raw {
        None | Some("host") => Ok(Target::host()),
        Some(s) => {
            let res = if loose {
                Target::parse_loose(s)
            } else {
                Target::parse(s)
            };
            res.map_err(|e| e.to_string())
        }
    }
}

fn build_info(t: &Target) -> InfoOutput<'_> {
    InfoOutput {
        triple: t.as_str(),
        os: t.os().as_str(),
        libc: libc_str(t.libc()),
        endian: endian_str(t.endian()),
        pointer_width: t.pointer_width(),
        rust_triple: t.rust_triple(),
        llvm_triple: t.llvm_triple().into_owned(),
        clang_extra_args: t.clang_extra_args(),
        gnu_triple: t.gnu_triple(),
        ziglang_triple: t.ziglang_triple(),
        lld_flavor: t.lld_flavor().binary_name(),
        cargo_env_suffix: t.cargo_env_suffix(),
        cc_rs_env_suffix: t.cc_rs_env_suffix(),
        rust_cfg: t.rust_cfg(),
        cmake_system_name: t.cmake_system_name(),
        cmake_system_processor: t.cmake_system_processor(),
        debian_arch: t.debian_arch(),
        alpine_arch: t.alpine_arch(),
        rpm_arch: t.rpm_arch(),
        appimage_arch: t.appimage_arch(),
        msvc_arch: t.msvc_arch(),
        apple_sdk: t.apple_sdk().map(|s| s.sdk_name()),
        apple_arch: t.apple_arch(),
        android_abi: t.android_abi(),
        ohos_abi: t.ohos_abi(),
        node_platform: t.node_platform(),
        node_arch: t.node_arch(),
        python_platform_tag: t.python_platform_tag(),
        golang_os: t.golang_os(),
        golang_arch: t.golang_arch(),
        dotnet_rid: t.dotnet_rid(),
        oci_platform: t.oci_platform(),
        exe_suffix: t.exe_suffix(),
        dylib_suffix: t.dylib_suffix(),
        staticlib_suffix: t.staticlib_suffix(),
    }
}

fn lookup_field(t: &Target, raw_field: &str) -> Result<Option<String>, String> {
    let field = raw_field.replace('_', "-");
    let cfg = t.rust_cfg();
    let val: Option<String> = match field.as_str() {
        "triple" | "canonical" => Some(t.as_str().to_string()),
        "os" => Some(t.os().as_str().to_string()),
        "libc" => Some(libc_str(t.libc()).to_string()),
        "endian" => Some(endian_str(t.endian()).to_string()),
        "pointer-width" => Some(t.pointer_width().to_string()),
        "exe-suffix" => Some(t.exe_suffix().to_string()),
        "dylib-suffix" => Some(t.dylib_suffix().to_string()),
        "staticlib-suffix" => Some(t.staticlib_suffix().to_string()),
        "glibc" => t.qualifier().and_then(|q| q.glibc.clone()),
        "android-api" => t
            .qualifier()
            .and_then(|q| q.android_api)
            .map(|v| v.to_string()),
        "min-os-version" => t.qualifier().and_then(|q| q.min_os_version.clone()),
        "rust-triple" => t.rust_triple().map(ToOwned::to_owned),
        "llvm-triple" => Some(t.llvm_triple().into_owned()),
        "clang-args" => Some(t.clang_extra_args().join(" ")),
        "gnu-triple" => t.gnu_triple().map(ToOwned::to_owned),
        "ziglang-triple" | "zig-triple" => t.ziglang_triple().map(ToOwned::to_owned),
        "lld-flavor" => Some(t.lld_flavor().binary_name().to_string()),
        "cargo-env-suffix" => Some(t.cargo_env_suffix()),
        "cc-rs-env-suffix" => Some(t.cc_rs_env_suffix()),
        "cmake-system-name" => t.cmake_system_name().map(ToOwned::to_owned),
        "cmake-system-processor" => t.cmake_system_processor().map(ToOwned::to_owned),
        "rust-cfg.arch" => Some(cfg.arch.to_string()),
        "rust-cfg.os" => Some(cfg.os.to_string()),
        "rust-cfg.env" => Some(cfg.env.to_string()),
        "rust-cfg.abi" => Some(cfg.abi.to_string()),
        "rust-cfg.vendor" => Some(cfg.vendor.to_string()),
        "rust-cfg.families" => Some(
            cfg.families
                .iter()
                .map(|f| f.as_str())
                .collect::<Vec<_>>()
                .join(","),
        ),
        "rust-cfg.endian" => Some(endian_str(cfg.endian).to_string()),
        "rust-cfg.pointer-width" => Some(cfg.pointer_width.to_string()),
        "debian-arch" => t.debian_arch().map(ToOwned::to_owned),
        "alpine-arch" => t.alpine_arch().map(ToOwned::to_owned),
        "rpm-arch" => t.rpm_arch().map(ToOwned::to_owned),
        "appimage-arch" => t.appimage_arch().map(ToOwned::to_owned),
        "msvc-arch" => t.msvc_arch().map(ToOwned::to_owned),
        "apple-sdk" => t.apple_sdk().map(|s| s.sdk_name().to_string()),
        "apple-arch" => t.apple_arch().map(ToOwned::to_owned),
        "android-abi" => t.android_abi().map(ToOwned::to_owned),
        "ohos-abi" => t.ohos_abi().map(ToOwned::to_owned),
        "windows-abi" => t.windows_abi().map(|a| windows_abi_str(a).to_string()),
        "wasm-abi" => t.wasm_abi().map(|a| wasm_abi_str(a).to_string()),
        "node-platform" => t.node_platform().map(ToOwned::to_owned),
        "node-arch" => t.node_arch().map(ToOwned::to_owned),
        "python-platform-tag" | "python-tag" => t.python_platform_tag(),
        "golang-os" => t.golang_os().map(ToOwned::to_owned),
        "golang-arch" => t.golang_arch().map(ToOwned::to_owned),
        "jvm-os" => t.jvm_os().map(ToOwned::to_owned),
        "jvm-arch" => t.jvm_arch().map(ToOwned::to_owned),
        "jvm-classifier" => t.jvm_classifier().map(ToOwned::to_owned),
        "dotnet-rid" => t.dotnet_rid().map(ToOwned::to_owned),
        "kotlin-native-target" => t.kotlin_native_target().map(ToOwned::to_owned),
        "dart-os" => t.dart_os().map(ToOwned::to_owned),
        "dart-arch" => t.dart_arch().map(ToOwned::to_owned),
        "ruby-platform" => t.ruby_platform().map(ToOwned::to_owned),
        "luajit-os" => Some(t.luajit_os().to_string()),
        "luajit-arch" => t.luajit_arch().map(ToOwned::to_owned),
        "oci-platform" => t.oci_platform().map(ToOwned::to_owned),
        _ => return Err(format!("unknown field `{raw_field}`")),
    };
    Ok(val)
}

fn collect_env_pairs(t: &Target) -> Vec<(&'static str, String)> {
    let mut out = vec![
        ("XTARGET_TRIPLE", t.as_str().to_string()),
        ("XTARGET_OS", t.os().as_str().to_string()),
        ("XTARGET_LIBC", libc_str(t.libc()).to_string()),
        ("XTARGET_ENDIAN", endian_str(t.endian()).to_string()),
        ("XTARGET_POINTER_WIDTH", t.pointer_width().to_string()),
        ("XTARGET_LLVM_TRIPLE", t.llvm_triple().into_owned()),
        (
            "XTARGET_LLD_FLAVOR",
            t.lld_flavor().binary_name().to_string(),
        ),
        ("XTARGET_CARGO_ENV_SUFFIX", t.cargo_env_suffix()),
        ("XTARGET_CC_RS_ENV_SUFFIX", t.cc_rs_env_suffix()),
        ("XTARGET_EXE_SUFFIX", t.exe_suffix().to_string()),
        ("XTARGET_DYLIB_SUFFIX", t.dylib_suffix().to_string()),
        ("XTARGET_STATICLIB_SUFFIX", t.staticlib_suffix().to_string()),
    ];

    let args = t.clang_extra_args();
    if !args.is_empty() {
        out.push(("XTARGET_CLANG_ARGS", args.join(" ")));
    }
    if let Some(v) = t.rust_triple() {
        out.push(("XTARGET_RUST_TRIPLE", v.to_string()));
    }
    if let Some(v) = t.gnu_triple() {
        out.push(("XTARGET_GNU_TRIPLE", v.to_string()));
    }
    if let Some(v) = t.ziglang_triple() {
        out.push(("XTARGET_ZIGLANG_TRIPLE", v.to_string()));
    }
    if let Some(v) = t.cmake_system_name() {
        out.push(("XTARGET_CMAKE_SYSTEM_NAME", v.to_string()));
    }
    if let Some(v) = t.cmake_system_processor() {
        out.push(("XTARGET_CMAKE_SYSTEM_PROCESSOR", v.to_string()));
    }
    if let Some(v) = t.debian_arch() {
        out.push(("XTARGET_DEBIAN_ARCH", v.to_string()));
    }
    if let Some(v) = t.alpine_arch() {
        out.push(("XTARGET_ALPINE_ARCH", v.to_string()));
    }
    if let Some(v) = t.rpm_arch() {
        out.push(("XTARGET_RPM_ARCH", v.to_string()));
    }
    if let Some(v) = t.appimage_arch() {
        out.push(("XTARGET_APPIMAGE_ARCH", v.to_string()));
    }
    if let Some(v) = t.msvc_arch() {
        out.push(("XTARGET_MSVC_ARCH", v.to_string()));
    }
    if let Some(v) = t.apple_sdk() {
        out.push(("XTARGET_APPLE_SDK", v.sdk_name().to_string()));
    }
    if let Some(v) = t.apple_arch() {
        out.push(("XTARGET_APPLE_ARCH", v.to_string()));
    }
    if let Some(v) = t.android_abi() {
        out.push(("XTARGET_ANDROID_ABI", v.to_string()));
    }
    if let Some(v) = t.ohos_abi() {
        out.push(("XTARGET_OHOS_ABI", v.to_string()));
    }
    if let Some(v) = t.node_platform() {
        out.push(("XTARGET_NODE_PLATFORM", v.to_string()));
    }
    if let Some(v) = t.node_arch() {
        out.push(("XTARGET_NODE_ARCH", v.to_string()));
    }
    if let Some(v) = t.python_platform_tag() {
        out.push(("XTARGET_PYTHON_PLATFORM_TAG", v));
    }
    if let Some(v) = t.golang_os() {
        out.push(("XTARGET_GOLANG_OS", v.to_string()));
    }
    if let Some(v) = t.golang_arch() {
        out.push(("XTARGET_GOLANG_ARCH", v.to_string()));
    }
    if let Some(v) = t.dotnet_rid() {
        out.push(("XTARGET_DOTNET_RID", v.to_string()));
    }
    if let Some(v) = t.oci_platform() {
        out.push(("XTARGET_OCI_PLATFORM", v.to_string()));
    }

    out
}

fn print_info_table(t: &Target) {
    let cfg = t.rust_cfg();
    let families = cfg
        .families
        .iter()
        .map(|f| f.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    println!("triple                 : {}", t.as_str());
    println!("os                     : {}", t.os().as_str());
    println!("libc                   : {}", libc_str(t.libc()));
    println!("endian                 : {}", endian_str(t.endian()));
    println!("pointer_width          : {}", t.pointer_width());
    if let Some(q) = t.qualifier() {
        if let Some(g) = &q.glibc {
            println!("qualifier.glibc        : {g}");
        }
        if let Some(api) = q.android_api {
            println!("qualifier.android_api  : {api}");
        }
        if let Some(ver) = &q.min_os_version {
            println!("qualifier.min_os       : {ver}");
        }
    }
    if let Some(v) = t.rust_triple() {
        println!("rust_triple            : {v}");
    }
    println!(
        "rust_cfg               : arch={} os={} env={} abi={} vendor={} families=[{}]",
        cfg.arch, cfg.os, cfg.env, cfg.abi, cfg.vendor, families
    );
    println!("llvm_triple            : {}", t.llvm_triple());
    if !t.clang_extra_args().is_empty() {
        println!(
            "clang_extra_args       : {}",
            t.clang_extra_args().join(" ")
        );
    }
    if let Some(v) = t.gnu_triple() {
        println!("gnu_triple             : {v}");
    }
    if let Some(v) = t.ziglang_triple() {
        println!("ziglang_triple         : {v}");
    }
    println!("lld_flavor             : {}", t.lld_flavor().binary_name());
    println!("cargo_env_suffix       : {}", t.cargo_env_suffix());
    println!("cc_rs_env_suffix       : {}", t.cc_rs_env_suffix());
    if let Some(v) = t.cmake_system_name() {
        println!("cmake_system_name      : {v}");
    }
    if let Some(v) = t.cmake_system_processor() {
        println!("cmake_system_processor : {v}");
    }
    if let Some(v) = t.debian_arch() {
        println!("debian_arch            : {v}");
    }
    if let Some(v) = t.alpine_arch() {
        println!("alpine_arch            : {v}");
    }
    if let Some(v) = t.rpm_arch() {
        println!("rpm_arch               : {v}");
    }
    if let Some(v) = t.appimage_arch() {
        println!("appimage_arch          : {v}");
    }
    if let Some(v) = t.msvc_arch() {
        println!("msvc_arch              : {v}");
    }
    if let Some(v) = t.apple_sdk() {
        println!("apple_sdk              : {}", v.sdk_name());
    }
    if let Some(v) = t.apple_arch() {
        println!("apple_arch             : {v}");
    }
    if let Some(v) = t.android_abi() {
        println!("android_abi            : {v}");
    }
    if let Some(v) = t.ohos_abi() {
        println!("ohos_abi               : {v}");
    }
    if let Some(v) = t.windows_abi() {
        println!("windows_abi            : {}", windows_abi_str(v));
    }
    if let Some(v) = t.wasm_abi() {
        println!("wasm_abi               : {}", wasm_abi_str(v));
    }
    if let Some(v) = t.node_platform() {
        println!("node_platform          : {v}");
    }
    if let Some(v) = t.node_arch() {
        println!("node_arch              : {v}");
    }
    if let Some(v) = t.python_platform_tag() {
        println!("python_platform_tag    : {v}");
    }
    if let Some(v) = t.golang_os() {
        println!("golang_os              : {v}");
    }
    if let Some(v) = t.golang_arch() {
        println!("golang_arch            : {v}");
    }
    if let Some(v) = t.dotnet_rid() {
        println!("dotnet_rid             : {v}");
    }
    if let Some(v) = t.oci_platform() {
        println!("oci_platform           : {v}");
    }
}

const fn endian_str(e: Endianness) -> &'static str {
    match e {
        Endianness::Little => "little",
        Endianness::Big => "big",
    }
}

const fn libc_str(l: Libc) -> &'static str {
    match l {
        Libc::Glibc => "glibc",
        Libc::Musl => "musl",
        Libc::Uclibc => "uclibc",
        Libc::Bionic => "bionic",
        Libc::Ohos => "ohos",
        Libc::Msvc => "msvc",
        Libc::Ucrt => "ucrt",
        Libc::Msvcrt => "msvcrt",
        Libc::Newlib => "newlib",
        Libc::WasiLibc => "wasi-libc",
        Libc::Mlibc => "mlibc",
        Libc::System => "system",
        Libc::None => "none",
    }
}

const fn windows_abi_str(a: WindowsAbi) -> &'static str {
    match a {
        WindowsAbi::Msvc => "msvc",
        WindowsAbi::GnuLlvm => "gnullvm",
        WindowsAbi::Gnu => "gnu",
        WindowsAbi::UwpMsvc => "uwp-msvc",
        WindowsAbi::UwpGnu => "uwp-gnu",
        WindowsAbi::Win7Msvc => "win7-msvc",
        WindowsAbi::Win7Gnu => "win7-gnu",
        WindowsAbi::Cygwin => "cygwin",
    }
}

const fn wasm_abi_str(a: WasmAbi) -> &'static str {
    match a {
        WasmAbi::Freestanding => "freestanding",
        WasmAbi::WasiP1 => "wasip1",
        WasmAbi::WasiP1Threads => "wasip1-threads",
        WasmAbi::WasiP2 => "wasip2",
        WasmAbi::WasiP3 => "wasip3",
        WasmAbi::Emscripten => "emscripten",
    }
}
