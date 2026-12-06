//! The size budget of the MCP `tools/list` result. P82 S4 D4 embeds the generated command schema in the
//! `chemifree_document_transaction` tool, which grows the list. Before the generated schema the list was 26,196 bytes
//! for 18 tools. Embedding the schema with its descriptions adds about 31,400 bytes, about 57,600 bytes in all. The
//! budget of 65,536 bytes (64 KiB) leaves about 7,900 bytes of headroom. A list over the budget means that the D4
//! fallback (an open `commands` schema plus a schema tool) has to be decided; the budget is not raised silently.
//!
//! The list is measured as the compact JSON of `{"tools": [...]}`, the shape of a `tools/list` result. Listing reads
//! only the router, so no server runs: the client gets an address that is never contacted.

use std::error::Error;

use chemifree_mcp::client::ApiClient;
use chemifree_mcp::discovery::{Discovery, ServerUrl};
use chemifree_mcp::tools::ChemifreeServer;
use serde_json::json;

/// The budget of the `tools/list` result in bytes: 64 KiB.
const TOOLS_LIST_BUDGET_BYTES: usize = 65_536;

#[test]
fn the_tool_list_fits_its_byte_budget() -> Result<(), Box<dyn Error>> {
    let url: ServerUrl = "http://127.0.0.1:9".parse()?;
    let server = ChemifreeServer::new(ApiClient::new(Discovery::new(Some(url), None)));
    let size = serde_json::to_vec(&json!({ "tools": server.listed_tools() }))?.len();
    assert!(
        size <= TOOLS_LIST_BUDGET_BYTES,
        "the tools/list result is {size} bytes, over the {TOOLS_LIST_BUDGET_BYTES}-byte budget (P82 S4 D4): decide the fallback, the open commands schema plus a schema tool"
    );
    Ok(())
}
