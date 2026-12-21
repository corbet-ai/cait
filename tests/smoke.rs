// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Smoke tests: the built binary answers `--version` and `--help`.

use std::process::Command;

#[test]
fn version_starts_with_cait() {
    let output = Command::new(env!("CARGO_BIN_EXE_cait"))
        .arg("--version")
        .output()
        .expect("run cait --version");
    assert!(output.status.success(), "--version did not succeed");
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    assert!(
        stdout.starts_with("cait "),
        "unexpected --version: {stdout:?}"
    );
}

#[test]
fn help_mentions_tools() {
    let output = Command::new(env!("CARGO_BIN_EXE_cait"))
        .arg("--help")
        .output()
        .expect("run cait --help");
    assert!(output.status.success(), "--help did not succeed");
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    assert!(stdout.contains("Tools"), "unexpected --help: {stdout:?}");
}
