use std::process::Command;

#[test]
fn version_output_names_cain_and_the_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_cain"))
        .arg("--version")
        .output()
        .expect("run the cain binary");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("--version prints UTF-8");
    assert_eq!(stdout.trim(), format!("cain {}", env!("CARGO_PKG_VERSION")));
}
