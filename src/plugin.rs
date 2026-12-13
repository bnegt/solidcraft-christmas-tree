//! The SolidCraft side: run the generator's commands on the open design.

use crate::tree::{extrude, generate, sketch_feature, Params};

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::commands;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use serde_json::{json, Value};

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        if entry != "tree" {
            return Err(invalid("entry", format!("no entry `{entry}`")));
        }
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        let p = Params::from_json(&params).map_err(|(field, reason)| invalid(&field, reason))?;
        let tree = generate(&p).map_err(|e| invalid("branches", e))?;
        let run = |command: &str, args: Value| commands::run(command, &args.to_string());
        let added = run("timeline.add", json!({"feature": sketch_feature(&tree)}))?;
        let added: Value = serde_json::from_str(&added).map_err(|e| invalid("timeline.add", e))?;
        run("solid.extrude", extrude(&p, added["feature"].clone()))?;
        commands::run("view.fit", "{}")?;
        Ok(json!({"segments": tree.outline.len(), "stars": tree.stars.len()}).to_string())
    }
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
}

export!(Plugin);
