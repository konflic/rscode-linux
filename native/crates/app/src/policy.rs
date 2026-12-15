//! Read Linux system policies from the file watched by the workbench.

use config::policy::{PolicyValues, policy_configurations};
use config::registry::Registry;
use serde_json::Value;

mod linux;
pub use linux::{WATCHED_PATH, watch_policy_changes};

/// `createWatcher(productName, policyDefinitions)`'s first update: the value of every policy the registry
/// defines, read as the type `PolicyConfiguration.toPolicyDefinitionType` gives its setting.
/// filePolicyService.ts on Linux reads any JSON value under a defined policy name: no bundle id, no type check.
pub fn read_native_policies(registry: &Registry) -> PolicyValues {
    let file = linux::read_policy_file(std::path::Path::new(WATCHED_PATH));
    let mut values = PolicyValues::new();
    for (name, settings) in policy_configurations(registry) {
        // The owner's schema decides the type; a reference only stands in when no owner is registered.
        let schema = settings.iter().find(|(_, schema)| schema.get("policy").is_some()).unwrap_or(&settings[0]).1;
        let Some(_) = definition_type(&schema["type"]) else { continue };
        let value = file.get(&name).cloned();
        if let Some(value) = value {
            values.insert(name, value);
        }
    }
    values
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    String,
    Number,
    Boolean,
}

/// `toPolicyDefinitionType`: number over boolean over string; arrays and objects travel as JSON strings.
fn definition_type(schema_type: &Value) -> Option<Kind> {
    let types: Vec<&Value> = match schema_type {
        Value::Array(types) => types.iter().collect(),
        kind => vec![kind],
    };
    let supported: Vec<&str> = types.iter().filter_map(|kind| kind.as_str()).filter(|kind| ["string", "number", "array", "object", "boolean"].contains(kind)).collect();
    if supported.is_empty() {
        return None;
    }
    Some(if supported.contains(&"number") {
        Kind::Number
    } else if supported.contains(&"boolean") {
        Kind::Boolean
    } else {
        Kind::String
    })
}
