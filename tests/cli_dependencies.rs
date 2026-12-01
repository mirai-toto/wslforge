use std::process::{Command, Output};

fn validate(yaml: &str) -> Output {
    let dir = tempfile::tempdir().expect("create temp directory");
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).expect("write config");
    Command::new(env!("CARGO_BIN_EXE_wslforge"))
        .arg("--config")
        .arg(path)
        .arg("--validate")
        .output()
        .expect("run validation")
}

#[test]
fn validates_dependencies_without_provisioning_or_requiring_windows() {
    let output = validate("instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn rejects_invalid_dependency_graphs() {
    for (yaml, expected) in [
        (
            "instances:\n  app:\n    depends_on: [missing]\n",
            "instance 'app' depends on unknown instance 'missing'",
        ),
        (
            "instances:\n  app:\n    depends_on: [app]\n",
            "instance 'app' cannot depend on itself",
        ),
        (
            "instances:\n  app:\n    depends_on: [network]\n  network:\n    depends_on: [app]\n",
            "dependency cycle detected",
        ),
    ] {
        let output = validate(yaml);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
}
