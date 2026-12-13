//! Print a tree as a SolidCraft command script, for testing without the plugin:
//!   cargo run --bin tree-script -- '{"height": 600, "seed": 3}' > tree.json
//!   solidcraft-cli run tree.json --save tree.sc

use christmas_tree::tree::{extrude, generate, sketch_feature, Params};
use serde_json::{json, Value};

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_else(|| "{}".into());
    let v: Value = serde_json::from_str(&arg).expect("parameters as JSON");
    let p = Params::from_json(&v).unwrap_or_else(|(f, r)| {
        eprintln!("{f}: {r}");
        std::process::exit(1)
    });
    let tree = generate(&p).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    eprintln!("outline segments {}, stars {}, detail {}", tree.outline.len(), tree.stars.len(), tree.detail);
    let list = [
        json!({"command": "timeline.add", "params": {"feature": sketch_feature(&tree)}}),
        json!({"command": "solid.extrude", "params": extrude(&p, json!("Tree outline"))}),
    ];
    println!("{}", json!({ "commands": list }));
}
