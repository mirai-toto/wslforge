use super::{create_temp_tar_file, FakeEngine, RunOptions, Status, WslManager};
use crate::config::{CloudInitSource, Config, ImageSource, SourcePath};

fn config(dir: &tempfile::TempDir, yaml: &str) -> Config {
    let image_path = create_temp_tar_file(dir);
    let mut config: Config = serde_yaml::from_str(yaml).expect("deserialize config");
    for (name, instance) in &mut config.instances {
        instance.name.clone_from(name);
        instance.install_dir = dir.path().join("instances");
        instance.image = ImageSource::File {
            path: SourcePath::Local(image_path.clone()),
        };
    }
    config
}

#[test]
fn applies_independent_instances_in_declaration_order() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir, "instances:\n  zebra: {}\n  alpha: {}\n");
    let (engine, calls) = FakeEngine::new(false, false);
    let manager = WslManager::new(Box::new(engine));
    let order = config.provisioning_order().unwrap();

    let results = manager.apply_ordered_instances(&config, &order, RunOptions::default());

    assert_eq!(
        results.keys().map(String::as_str).collect::<Vec<_>>(),
        ["zebra", "alpha"]
    );
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        [
            "instance_exists:zebra",
            "create_from_file:zebra",
            "instance_exists:alpha",
            "create_from_file:alpha"
        ]
    );
}

#[test]
fn dependency_finishes_cloud_init_transfers_and_scripts_before_dependent_starts() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = lock_userprofile!(dir.path());
    let mut config = config(&dir, "instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    let network = config.instances.get_mut("network").unwrap();
    network.cloud_init = Some(CloudInitSource::Inline {
        content: "#cloud-config\n".to_string(),
    });
    network.files = serde_yaml::from_str(&format!(
        "- src: '{}'\n  dest: /etc/network-ready\n",
        dir.path().join("rootfs.tar").display()
    ))
    .unwrap();
    network.scripts.run = vec!["ready".to_string()];
    let (engine, calls) = FakeEngine::new(false, false);
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());
    std::env::remove_var("USERPROFILE");

    assert_eq!(results["app"].outcome, Status::Created);
    assert_eq!(
        results.keys().map(String::as_str).collect::<Vec<_>>(),
        ["network", "app"]
    );
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        [
            "instance_exists:network",
            "create_from_file:network",
            "wait_for_provisioning:network:900",
            "write_file:network:/etc/network-ready",
            "run_script:network:ready",
            "instance_exists:app",
            "create_from_file:app"
        ]
    );
}

#[test]
fn existing_dependency_is_satisfied_without_reprovisioning() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir, "instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    let (mut engine, calls) = FakeEngine::new(false, false);
    engine.existing_instances.push("network".to_string());
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());

    assert_eq!(results["network"].outcome, Status::AlreadyExists);
    assert_eq!(results["app"].outcome, Status::Created);
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        ["instance_exists:network", "instance_exists:app", "create_from_file:app"]
    );
}

#[test]
fn creation_failure_blocks_transitive_dependents_but_not_independent_instances() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(
        &dir,
        "instances:\n  app:\n    depends_on: [database]\n  database:\n    depends_on: [network]\n  network: {}\n  tools: {}\n",
    );
    let (mut engine, calls) = FakeEngine::new(false, false);
    engine.fail_create_instance = Some("network".to_string());
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());

    assert_eq!(
        results["database"].outcome,
        Status::Failed("blocked by failed dependencies: network".to_string())
    );
    assert_eq!(
        results["app"].outcome,
        Status::Failed("blocked by failed dependencies: database".to_string())
    );
    assert_eq!(results["tools"].outcome, Status::Created);
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        [
            "instance_exists:network",
            "create_from_file:network",
            "instance_exists:tools",
            "create_from_file:tools"
        ]
    );
}

#[test]
fn script_failure_blocks_dependents() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(&dir, "instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    config.instances["network"].scripts.run = vec!["ready".to_string()];
    let (mut engine, calls) = FakeEngine::new(false, false);
    engine.fail_script_instance = Some("network".to_string());
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());

    assert_eq!(results["network"].outcome, Status::Failed("script failed".to_string()));
    assert_eq!(
        results["app"].outcome,
        Status::Failed("blocked by failed dependencies: network".to_string())
    );
    assert_eq!(calls.lock().unwrap().last().unwrap(), "run_script:network:ready");
}

#[test]
fn cloud_init_failure_blocks_dependents() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = lock_userprofile!(dir.path());
    let mut config = config(&dir, "instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    config.instances["network"].cloud_init = Some(CloudInitSource::Inline {
        content: "#cloud-config\n".to_string(),
    });
    let (mut engine, calls) = FakeEngine::new(false, false);
    engine.fail_provisioning_instance = Some("network".to_string());
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());
    std::env::remove_var("USERPROFILE");

    assert_eq!(
        results["network"].outcome,
        Status::Failed("cloud-init failed".to_string())
    );
    assert_eq!(
        results["app"].outcome,
        Status::Failed("blocked by failed dependencies: network".to_string())
    );
    assert_eq!(
        calls.lock().unwrap().last().unwrap(),
        "wait_for_provisioning:network:900"
    );
}

#[test]
fn transfer_failure_blocks_dependents_and_skips_remaining_scripts() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(&dir, "instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    let network = config.instances.get_mut("network").unwrap();
    network.files = serde_yaml::from_str(&format!(
        "- src: '{}'\n  dest: /etc/network-ready\n",
        dir.path().join("missing-file").display()
    ))
    .unwrap();
    network.scripts.run = vec!["ready".to_string()];
    let (engine, calls) = FakeEngine::new(false, false);
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());

    assert!(matches!(results["network"].outcome, Status::Failed(_)));
    assert_eq!(
        results["app"].outcome,
        Status::Failed("blocked by failed dependencies: network".to_string())
    );
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        ["instance_exists:network", "create_from_file:network"]
    );
}

#[test]
fn reports_all_failed_prerequisites() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(
        &dir,
        "instances:\n  app:\n    depends_on: [network, storage]\n  network: {}\n  storage: {}\n",
    );
    let (engine, calls) = FakeEngine::new(false, true);
    let manager = WslManager::new(Box::new(engine));

    let results =
        manager.apply_ordered_instances(&config, &config.provisioning_order().unwrap(), RunOptions::default());

    assert_eq!(
        results["app"].outcome,
        Status::Failed("blocked by failed dependencies: network, storage".to_string())
    );
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        [
            "instance_exists:network",
            "create_from_file:network",
            "instance_exists:storage",
            "create_from_file:storage"
        ]
    );
}

#[test]
fn dry_run_keeps_dependents_in_plan_without_creating_instances() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir, "instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    let (engine, calls) = FakeEngine::new(false, false);
    let manager = WslManager::new(Box::new(engine));

    let results = manager.apply_ordered_instances(
        &config,
        &config.provisioning_order().unwrap(),
        RunOptions {
            dry_run: true,
            ..RunOptions::default()
        },
    );

    assert_eq!(results["network"].outcome, Status::Skipped);
    assert_eq!(results["app"].outcome, Status::Skipped);
    assert_eq!(
        calls.lock().unwrap().as_slice(),
        ["instance_exists:network", "instance_exists:app"]
    );
}

#[test]
fn invalid_dependencies_are_rejected_before_environment_preparation() {
    for yaml in [
        "instances:\n  app:\n    depends_on: [missing]\n",
        "instances:\n  app:\n    depends_on: [app]\n",
        "instances:\n  app:\n    depends_on: [network]\n  network:\n    depends_on: [app]\n",
    ] {
        let config: Config = serde_yaml::from_str(yaml).unwrap();
        let expected_error = config.provisioning_order().unwrap_err().to_string();
        let (engine, calls) = FakeEngine::new(false, false);
        let manager = WslManager::new(Box::new(engine));

        let error = manager.apply_all(&config, RunOptions::default()).unwrap_err();

        assert_eq!(error.to_string(), expected_error);
        assert!(calls.lock().unwrap().is_empty());
    }
}
