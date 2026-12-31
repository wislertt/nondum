use std::process::Command;

#[test]
fn version_flag_prints_name_and_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_nondum"))
        .arg("--version")
        .output()
        .expect("run nondum");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!("nondum ", env!("CARGO_PKG_VERSION"), "\n")
    );
}
