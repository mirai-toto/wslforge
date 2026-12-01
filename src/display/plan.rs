use crate::config::Config;

#[must_use]
pub fn provisioning_plan(config: &Config, order: &[&str]) -> String {
    let mut lines: Vec<String> = vec!["Dry run provisioning order:".to_string()];
    for (position, &name) in order.iter().enumerate() {
        let dependencies = &config.instances[name].depends_on;
        let prerequisites = if dependencies.is_empty() {
            "none".to_string()
        } else {
            dependencies.join(", ")
        };
        lines.push(format!("  {}. {name} (depends on: {prerequisites})", position + 1));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::provisioning_plan;
    use crate::config::Config;

    #[test]
    fn shows_resolved_order_and_dependencies() {
        let config: Config =
            serde_yaml::from_str("instances:\n  app:\n    depends_on: [network]\n  network: {}\n  tools: {}\n")
                .expect("deserialize config");
        let order = config.provisioning_order().expect("resolve order");
        assert_eq!(
            provisioning_plan(&config, &order),
            "Dry run provisioning order:\n  1. network (depends on: none)\n  2. app (depends on: network)\n  3. tools (depends on: none)"
        );
    }
}
