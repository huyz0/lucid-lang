use std::{fs, process::Command};
#[test]
fn checking_does_not_load_implementation_sources() {
    let path = std::env::temp_dir().join(format!("qedo-native-{}.qed", std::process::id()));
    let bank = include_str!("../../../examples/bank.qed");
    fs::write(&path, format!("@location(\"absent-src\")\n{bank}")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
        .arg("check")
        .arg(&path)
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(out.status.success(), "{out:?}");
}
