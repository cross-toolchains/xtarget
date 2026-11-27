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
}
