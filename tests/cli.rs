#![cfg(feature = "cli")]

use std::process::Command;

const fn xtarget_bin() -> &'static str {
    env!("CARGO_BIN_EXE_xtarget")
}

#[test]
fn cli_host_and_info_json() {
    let host = Command::new(xtarget_bin()).arg("host").output().unwrap();
    assert!(host.status.success());
    let host_str = String::from_utf8(host.stdout).unwrap();
    assert!(!host_str.trim().is_empty());

    let info = Command::new(xtarget_bin())
        .args(["info", "x86_64-linux-gnu.2.31", "--json"])
        .output()
        .unwrap();
    assert!(info.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&info.stdout).expect("info --json must output valid JSON");
    assert_eq!(parsed["triple"], "x86_64-unknown-linux-gnu");
    assert_eq!(parsed["os"], "linux");
    assert_eq!(parsed["libc"], "glibc");
    assert_eq!(parsed["debian_arch"], "amd64");
    assert_eq!(parsed["rpm_arch"], "x86_64");
    assert_eq!(parsed["appimage_arch"], "x86_64");
    assert_eq!(parsed["python_platform_tag"], "manylinux_2_31_x86_64");
    assert_eq!(parsed["rust_cfg"]["arch"], "x86_64");
}

#[test]
fn cli_get_strict_vs_loose_and_unset_exit_code() {
    let llvm = Command::new(xtarget_bin())
        .args(["get", "llvm-triple", "riscv64-linux-gnu"])
        .output()
        .unwrap();
    assert!(llvm.status.success());
    assert_eq!(
        String::from_utf8(llvm.stdout).unwrap().trim(),
        "riscv64-unknown-linux-gnu"
    );

    // Strict rejects shorthand; --loose accepts it
    let strict_fail = Command::new(xtarget_bin())
        .args(["get", "ohos-abi", "ohos"])
        .output()
        .unwrap();
    assert!(!strict_fail.status.success());

    let loose_ok = Command::new(xtarget_bin())
        .args(["get", "ohos-abi", "ohos", "--loose"])
        .output()
        .unwrap();
    assert!(loose_ok.status.success());
    assert_eq!(
        String::from_utf8(loose_ok.stdout).unwrap().trim(),
        "arm64-v8a"
    );

    // Unset field exits non-zero unless --allow-empty
    let unset = Command::new(xtarget_bin())
        .args(["get", "rust-triple", "arm-none-eabi"])
        .output()
        .unwrap();
    assert!(!unset.status.success());

    let allow_empty = Command::new(xtarget_bin())
        .args(["get", "rust-triple", "arm-none-eabi", "--allow-empty"])
        .output()
        .unwrap();
    assert!(allow_empty.status.success());
    assert_eq!(String::from_utf8(allow_empty.stdout).unwrap().trim(), "");
}

#[test]
fn cli_env_formats() {
    let sh = Command::new(xtarget_bin())
        .args(["env", "aarch64-apple-darwin"])
        .output()
        .unwrap();
    assert!(sh.status.success());
    let sh_out = String::from_utf8(sh.stdout).unwrap();
    assert!(sh_out.contains("export XTARGET_TRIPLE='aarch64-apple-darwin'"));
    assert!(sh_out.contains("export XTARGET_APPLE_SDK='MacOSX'"));

    let gh = Command::new(xtarget_bin())
        .args(["env", "--format", "github-output", "aarch64-apple-darwin"])
        .output()
        .unwrap();
    assert!(gh.status.success());
    let gh_out = String::from_utf8(gh.stdout).unwrap();
    assert!(gh_out.contains("triple=aarch64-apple-darwin"));
    assert!(gh_out.contains("apple_sdk=MacOSX"));

    let json = Command::new(xtarget_bin())
        .args(["env", "--format=json", "aarch64-apple-darwin"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("env --format=json must output valid JSON");
    assert_eq!(parsed["XTARGET_TRIPLE"], "aarch64-apple-darwin");
    assert!(parsed.get("XTARGET_RPM_ARCH").is_none());
    assert!(parsed.get("XTARGET_APPIMAGE_ARCH").is_none());
}

#[test]
fn cli_rpm_and_appimage_arch() {
    for (field, target, expected) in [
        ("rpm-arch", "x86_64-unknown-linux-gnu", "x86_64"),
        ("rpm_arch", "aarch64-unknown-linux-gnu", "aarch64"),
        ("rpm-arch", "i686-unknown-linux-gnu", "i686"),
        ("rpm-arch", "armv7-unknown-linux-gnueabihf", "armv7hl"),
        ("appimage-arch", "x86_64-unknown-linux-gnu", "x86_64"),
        ("appimage_arch", "aarch64-unknown-linux-gnu", "aarch64"),
        ("appimage-arch", "i686-unknown-linux-gnu", "i686"),
        ("appimage-arch", "armv7-unknown-linux-gnueabihf", "armhf"),
    ] {
        let out = Command::new(xtarget_bin())
            .args(["get", field, target])
            .output()
            .unwrap();
        assert!(out.status.success(), "{field} {target} failed");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().trim(),
            expected,
            "{field} {target}"
        );
    }

    // Non-Linux returns None (non-zero without --allow-empty)
    for field in ["rpm-arch", "appimage-arch"] {
        let fail = Command::new(xtarget_bin())
            .args(["get", field, "aarch64-apple-darwin"])
            .output()
            .unwrap();
        assert!(!fail.status.success(), "{field} should fail on macOS");

        let ok = Command::new(xtarget_bin())
            .args(["get", field, "aarch64-apple-darwin", "--allow-empty"])
            .output()
            .unwrap();
        assert!(ok.status.success());
        assert_eq!(String::from_utf8(ok.stdout).unwrap().trim(), "");
    }

    // `env` exposes XTARGET_RPM_ARCH and XTARGET_APPIMAGE_ARCH on Linux
    let env_json = Command::new(xtarget_bin())
        .args(["env", "--format=json", "armv7-unknown-linux-gnueabihf"])
        .output()
        .unwrap();
    assert!(env_json.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&env_json.stdout).unwrap();
    assert_eq!(parsed["XTARGET_RPM_ARCH"], "armv7hl");
    assert_eq!(parsed["XTARGET_APPIMAGE_ARCH"], "armhf");
}
