//! The `commands` argument of `chemifree_document_transaction`, as the tool list sends it, checked without a
//! running server. Its items must be the generated command schema: the checked-in golden copy, which the
//! application's golden test keeps equal to the generator's output, without its `$schema`, `title` and `$defs`.
//! Those definitions must sit at the root of the tool's input schema, so that every `$ref` in that schema resolves
//! inside it. The input schema must be a 2020-12 object that requires the three arguments, and `commands` must stay
//! an array with no size bounds, whose description keeps the 1–500 range and the sentence that says the server
//! validates each command.
//!
//! The whole `tools/list` result also has a size budget (P82 S4 D4), since the embedded schema more than doubles
//! it. Before the schema the list was 26,196 bytes for 18 tools; with it, about 57,600. The budget of 131,072 bytes
//! (128 KiB) is the planner's choice, a tripwire for growth rather than a client limit: it leaves about 73,500 bytes,
//! roughly 145 more commands of average size. A list over the budget means that the D4 fallback (an open
//! `commands` schema plus a schema tool) has to be decided; the budget is not raised silently. The list is measured
//! as the compact JSON of `{"tools": [...]}`, the shape of a `tools/list` result.

use std::collections::BTreeSet;
use std::error::Error;

use chemifree_mcp::client::ApiClient;
use chemifree_mcp::discovery::{Discovery, ServerUrl};
use chemifree_mcp::tools::ChemifreeServer;
use serde_json::{Value, json};

/// The result of a check. A step that cannot be read returns its error, which names what is missing.
type TestResult = Result<(), Box<dyn Error>>;

/// The tool whose `commands` argument this file checks.
const TRANSACTION_TOOL: &str = "chemifree_document_transaction";

/// The budget of the `tools/list` result in bytes: 128 KiB, a temporary tripwire. The 64 KiB
/// alarm tripped at 66,736 bytes in P36 S4a; the user chose (2026-12-09) to build the D4 fallback
/// (an open commands schema plus a schema tool) after every remaining track, and to raise the
/// tripwire until then.
const TOOLS_LIST_BUDGET_BYTES: usize = 131_072;

/// The server whose tool list the tests read. Listing reads only the router, so the address is never contacted.
fn server() -> Result<ChemifreeServer, Box<dyn Error>> {
    let url: ServerUrl = "http://127.0.0.1:9".parse()?;
    Ok(ChemifreeServer::new(ApiClient::new(Discovery::new(
        Some(url),
        None,
    ))))
}

/// The golden command schema, read from the application's test data when the test runs. It is read here rather
/// than through the adapter's embedded copy, so this check does not depend on that copy.
fn golden_command_schema() -> Result<Value, Box<dyn Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/application/tests/data/command-schema/commands.schema.json"
    );
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// The `inputSchema` of the transaction tool, as `tools/list` sends it. The tool list is built without a running
/// server, and the address is only stored.
fn transaction_input_schema() -> Result<Value, Box<dyn Error>> {
    for tool in server()?.listed_tools() {
        let listed = serde_json::to_value(tool)?;
        if listed["name"] == TRANSACTION_TOOL {
            return Ok(listed["inputSchema"].clone());
        }
    }
    Err(format!("the server lists no {TRANSACTION_TOOL} tool").into())
}

/// Every value under a `$ref` key in `value`, at any depth.
fn references_in(value: &Value) -> Vec<&Value> {
    let mut found = Vec::new();
    collect_references(value, &mut found);
    found
}

fn collect_references<'a>(value: &'a Value, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key == "$ref" {
                    found.push(child);
                }
                collect_references(child, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_references(item, found);
            }
        }
        _ => {}
    }
}

#[test]
fn the_commands_items_are_the_generated_command_schema_with_its_definitions_at_the_root()
-> TestResult {
    let input = transaction_input_schema()?;
    let golden = golden_command_schema()?;
    let Value::Object(golden_definitions) = golden["$defs"].clone() else {
        return Err("the golden command schema has no $defs object".into());
    };
    let mut expected_items = golden;
    let Some(object) = expected_items.as_object_mut() else {
        return Err("the golden command schema is not an object".into());
    };
    for key in ["$schema", "title", "$defs"] {
        object.remove(key);
    }
    assert_eq!(
        input["properties"]["commands"]["items"], expected_items,
        "commands.items must be the golden command schema without $schema, title and $defs"
    );
    assert_eq!(
        input["$defs"],
        Value::Object(golden_definitions),
        "the input schema's $defs must be the golden command schema's $defs"
    );
    let variants = input["properties"]["commands"]["items"]["oneOf"].as_array();
    assert!(
        variants.is_some_and(|variants| !variants.is_empty()),
        "commands.items must list the command variants in a non-empty oneOf"
    );
    Ok(())
}

#[test]
fn every_reference_in_the_transaction_input_schema_resolves_inside_it() -> TestResult {
    let input = transaction_input_schema()?;
    let references = references_in(&input);
    assert!(
        !references.is_empty(),
        "the transaction input schema has no $ref, so no reference was checked"
    );
    for reference in references {
        let text = reference
            .as_str()
            .ok_or_else(|| format!("a $ref is not a string: {reference}"))?;
        assert!(
            text.starts_with("#/"),
            "the reference {text} is not a JSON pointer fragment such as #/$defs/Name"
        );
        let resolved = text
            .strip_prefix('#')
            .and_then(|pointer| input.pointer(pointer));
        assert!(
            resolved.is_some(),
            "the reference {text} does not resolve inside the transaction input schema"
        );
    }
    Ok(())
}

#[test]
fn the_transaction_input_schema_is_a_2020_12_object_schema_whose_commands_keep_the_server_sentence()
-> TestResult {
    let input = transaction_input_schema()?;
    assert_eq!(
        input["type"], "object",
        "the transaction input schema must be an object"
    );
    assert_eq!(
        input["$schema"], "https://json-schema.org/draft/2020-12/schema",
        "the transaction input schema must declare draft 2020-12"
    );
    let required: BTreeSet<&str> = input["required"]
        .as_array()
        .ok_or("the transaction input schema has no required array")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for name in ["document_id", "expected_revision", "commands"] {
        assert!(
            required.contains(name),
            "the transaction input schema must require {name}, got {required:?}"
        );
    }
    let commands = &input["properties"]["commands"];
    let keys: BTreeSet<&str> = commands
        .as_object()
        .ok_or("the commands property is not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        BTreeSet::from(["description", "items", "type"]),
        "commands must have exactly these keys, with no minItems or maxItems (D2)"
    );
    assert_eq!(commands["type"], "array", "commands must be an array");
    let description = commands["description"]
        .as_str()
        .ok_or("the commands description is not a string")?;
    for fragment in [
        "1–500",
        "The server validates them: a malformed command is outcome error with diagnostic invalid_request, and a refused one is invalid_command",
    ] {
        assert!(
            description.contains(fragment),
            "the commands description must contain {fragment:?}, got {description:?}"
        );
    }
    Ok(())
}

#[test]
fn the_tool_list_fits_its_byte_budget() -> TestResult {
    let size = serde_json::to_vec(&json!({ "tools": server()?.listed_tools() }))?.len();
    assert!(
        size <= TOOLS_LIST_BUDGET_BYTES,
        "the tools/list result is {size} bytes, over the {TOOLS_LIST_BUDGET_BYTES}-byte budget (P82 S4 D4, temporary): build the D4 fallback, the open commands schema plus a schema tool"
    );
    Ok(())
}
