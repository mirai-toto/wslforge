use crate::config::Config;

fn config(yaml: &str) -> Config {
    serde_yaml::from_str(yaml).expect("deserialize config")
}

#[test]
fn preserves_declaration_order_without_dependencies() {
    let config = config("instances:\n  zebra: {}\n  alpha: {}\n  middle: {}\n");
    assert_eq!(config.provisioning_order().unwrap(), ["zebra", "alpha", "middle"]);
}

#[test]
fn resolves_dependencies_declared_later() {
    let config = config("instances:\n  app:\n    depends_on: [network]\n  network: {}\n");
    assert_eq!(config.provisioning_order().unwrap(), ["network", "app"]);
}

#[test]
fn chooses_earliest_declared_eligible_instance_at_each_step() {
    let config = config("instances:\n  app:\n    depends_on: [network]\n  tools: {}\n  network: {}\n  extra: {}\n");
    assert_eq!(
        config.provisioning_order().unwrap(),
        ["tools", "network", "app", "extra"]
    );
}

#[test]
fn resolves_transitive_and_multiple_dependencies() {
    let config = config(
        "instances:\n  app:\n    depends_on: [database, network]\n  database:\n    depends_on: [network]\n  network: {}\n",
    );
    assert_eq!(config.provisioning_order().unwrap(), ["network", "database", "app"]);
}

#[test]
fn shared_dependencies_run_once() {
    let config = config(
        "instances:\n  app:\n    depends_on: [network, network]\n  tools:\n    depends_on: [network]\n  network: {}\n",
    );
    assert_eq!(config.provisioning_order().unwrap(), ["network", "app", "tools"]);
}

#[test]
fn empty_config_has_no_steps() {
    assert!(config("instances: {}").provisioning_order().unwrap().is_empty());
}

#[test]
fn rejects_unknown_dependencies() {
    let error = config("instances:\n  app:\n    depends_on: [missing]\n")
        .provisioning_order()
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "instance 'app' depends on unknown instance 'missing'"
    );
}

#[test]
fn rejects_self_dependencies() {
    let error = config("instances:\n  app:\n    depends_on: [app]\n")
        .provisioning_order()
        .unwrap_err();
    assert_eq!(error.to_string(), "instance 'app' cannot depend on itself");
}

#[test]
fn rejects_cycles_even_when_other_instances_are_independent() {
    let error = config(
        "instances:\n  tools: {}\n  app:\n    depends_on: [database]\n  database:\n    depends_on: [network]\n  network:\n    depends_on: [app]\n",
    )
    .provisioning_order()
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "dependency cycle detected; unresolved instances: app, database, network"
    );
}

#[test]
fn dependencies_must_be_a_list_of_names() {
    assert!(serde_yaml::from_str::<Config>("instances:\n  app:\n    depends_on: network\n").is_err());
}
