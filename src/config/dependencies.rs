use std::collections::HashSet;

use super::Config;

impl Config {
    /// Resolves dependencies, using declaration order to break ties.
    ///
    /// # Errors
    ///
    /// Returns an error for unknown dependencies, self-dependencies, or cycles.
    pub fn provisioning_order(&self) -> anyhow::Result<Vec<&str>> {
        for (name, instance) in &self.instances {
            for dependency in &instance.depends_on {
                if dependency == name {
                    anyhow::bail!("instance '{name}' cannot depend on itself");
                }
                if !self.instances.contains_key(dependency) {
                    anyhow::bail!("instance '{name}' depends on unknown instance '{dependency}'");
                }
            }
        }

        let mut completed: HashSet<&str> = HashSet::new();
        let mut order: Vec<&str> = Vec::with_capacity(self.instances.len());
        while order.len() < self.instances.len() {
            let next = self.instances.iter().find(|(name, instance)| {
                !completed.contains(name.as_str())
                    && instance
                        .depends_on
                        .iter()
                        .all(|dependency| completed.contains(dependency.as_str()))
            });
            let Some((name, _)) = next else {
                let unresolved: Vec<&str> = self
                    .instances
                    .keys()
                    .map(String::as_str)
                    .filter(|name| !completed.contains(name))
                    .collect();
                anyhow::bail!(
                    "dependency cycle detected; unresolved instances: {}",
                    unresolved.join(", ")
                );
            };
            completed.insert(name.as_str());
            order.push(name.as_str());
        }
        Ok(order)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/config/dependencies_tests.rs"]
mod tests;
