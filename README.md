<div align="center">

# xtarget

**One target triple, every toolchain's conventions.**

Normalize Rust, LLVM/Clang, GNU/GCC, and Zig target triples (plus version qualifiers) into a single `Target` —
and map them cleanly to compiler flags, Rust `cfg` values, OS/SDK identifiers, and multi-language platform tags.

[![crates.io](https://img.shields.io/crates/v/xtarget.svg)](https://crates.io/crates/xtarget)
[![docs.rs](https://docs.rs/xtarget/badge.svg)](https://docs.rs/xtarget)
[![license: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#-license)

</div>

---

`xtarget` parses Rust, LLVM/Clang, GNU/GCC, and Zig target triples (plus version qualifiers like `.2.31`, `android24`, and `ios16.0`) into a single `Target` value and derives downstream projections on demand — verified against `rustc --print cfg` across all 331 built-in Rust targets.

## 📦 Install

### From binary

```sh
cargo binstall xtarget
```

### From tarball

Download a prebuilt archive from [Releases](https://github.com/cross-toolchains/xtarget/releases), or extract directly:

```sh
curl -fsSL https://github.com/cross-toolchains/xtarget/releases/latest/download/xtarget-x86_64-unknown-linux-musl.tar.gz | tar -xz
```

### From source

```sh
cargo install xtarget --locked
# or without --locked
cargo install xtarget
```

## 🚀 Usage

```console
# Print the normalized host triple
$ xtarget host
aarch64-apple-darwin

# Query a single field (exits non-zero if unset; pass --allow-empty to override)
$ xtarget get llvm-triple riscv64-linux-gnu
riscv64-unknown-linux-gnu

$ xtarget get clang-args riscv64-linux-gnu
-march=rv64gc -mabi=lp64d

$ xtarget get debian-arch armv7-unknown-linux-gnueabihf
armhf

$ xtarget get rpm-arch armv7-unknown-linux-gnueabihf
armv7hl

$ xtarget get appimage-arch armv7-unknown-linux-gnueabihf
armhf

$ xtarget get ohos-abi ohos --loose
arm64-v8a

$ xtarget get rust-cfg.env aarch64-unknown-linux-ohos
ohos

# Inspect all metadata (human-readable table or --json; defaults to host)
$ xtarget info x86_64-linux-gnu.2.31 --json
{
  "triple": "x86_64-unknown-linux-gnu",
  "os": "linux",
  "libc": "glibc",
  "debian_arch": "amd64",
  "alpine_arch": "x86_64",
  "rpm_arch": "x86_64",
  "appimage_arch": "x86_64",
  "python_platform_tag": "manylinux_2_31_x86_64",
  ...
}

# Export variables for shell or CI (sh, powershell, github-env, github-output, json)
$ xtarget env --format github-output aarch64-apple-darwin
triple=aarch64-apple-darwin
os=macos
apple_sdk=MacOSX
apple_arch=arm64
oci_platform=darwin/arm64
...
```

## 🦀 Library

```sh
cargo add xtarget --no-default-features
# with optional `serde` support
cargo add xtarget --no-default-features --features serde
```

```toml
[dependencies]
xtarget = { version = "0.1", default-features = false }
# Optional `serde` support:
# xtarget = { version = "0.1", default-features = false, features = ["serde"] }
```

```rust
use std::process::Command;
use xtarget::{Libc, Target, TargetOs};

let target = Target::parse("riscv64-linux-gnu")?;

// Route sysroots by orthogonal (os, libc) instead of string matching
match (target.os(), target.libc()) {
    (TargetOs::Linux, Libc::Glibc) => println!("Debian arch: {:?}", target.debian_arch()),
    (TargetOs::Linux, Libc::Musl) => println!("Alpine arch: {:?}", target.alpine_arch()),
    (TargetOs::Windows, Libc::Msvc) => println!("MSVC arch: {:?}", target.msvc_arch()),
    _ => {}
}

// Drive Clang / LLD directly
Command::new("clang")
    .arg("--target").arg(target.llvm_triple().as_ref())
    .args(target.clang_extra_args());

// Inspect Rust #[cfg(target_* = "...")] on demand
let cfg = target.rust_cfg();
println!("arch={} os={} env={} endian={:?}", cfg.arch, cfg.os, cfg.env, cfg.endian);
```

- Use `Target::parse()` for strict, predictable triple parsing (preserves generic GCC multilib triples such as `arm-none-eabi` and `riscv-none-elf` verbatim without guessing an MCU).
- Use `Target::parse_loose()` when accepting human CLI shorthands (`linux`, `musl`, `msvc`, `mingw`, `macos`, `ios-sim`, `android`, `ohos`, `wasi`).

### API

| group | methods on `Target` |
| :--- | :--- |
| **Core** | `parse`, `parse_loose`, `from_triple`, `host`, `as_str`, `lexicon`, `qualifier` |
| **Platform & ABI** | `os`, `libc`, `endian`, `pointer_width`, `windows_abi`, `wasm_abi`, `apple_sdk`, `is_*`, `exe_suffix`, `dylib_suffix`, `staticlib_suffix` |
| **Toolchains** | `rust_triple`, `rust_cfg`, `llvm_triple`, `clang_extra_args`, `gnu_triple`, `ziglang_triple`, `lld_flavor`, `cargo_env_suffix`, `cc_rs_env_suffix`, `cmake_system_name`, `cmake_system_processor` |
| **Distros & SDKs** | `debian_arch`, `alpine_arch`, `rpm_arch`, `appimage_arch`, `msvc_arch`, `apple_arch`, `android_abi`, `ohos_abi` |
| **Ecosystems** | `node_platform`/`arch`, `python_platform_tag`, `golang_os`/`arch`, `jvm_os`/`arch`/`classifier`, `dotnet_rid`, `kotlin_native_target`, `dart_os`/`arch`, `ruby_platform`, `luajit_os`/`arch`, `oci_platform` |

## ⚖️ License

Dual-licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT) at your option.
