//! Local REPL that previews Tabularis JSON-RPC requests without dispatching them.
//!
//! Usage: `just repl` or `cargo run --bin test_plugin`
//!
//! Type a method name (e.g. `get_tables`) to preview a request with stub params.
//! For real dispatch tests, run the plugin via `scripts/rpc-once.py`.
//! Type `exit` or press Ctrl-D to quit.

use std::io::{self, BufRead, Write};

use serde_json::json;

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    println!("test_plugin — type a method name, `help` for commands, `exit` to quit");

    let mut next_id: u64 = 1;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let cmd = line.trim();
        if cmd.is_empty() {
            continue;
        }
        if cmd == "exit" || cmd == "quit" {
            break;
        }
        if cmd == "help" {
            println!("  Type a method name to preview JSON-RPC with stub params (no dispatch).");
            println!("  To exercise real dispatch, use scripts/rpc-once.py with trino-plugin.");
            println!("  Examples: test_connection, get_tables, execute_query");
            println!("  Full method list: https://github.com/TabularisDB/tabularis/blob/main/plugins/PLUGIN_GUIDE.md#5-required-methods");
            continue;
        }

        let request = json!({
            "jsonrpc": "2.0",
            "method": cmd,
            "params": { "params": {}, "schema": null, "query": "" },
            "id": next_id,
        });
        next_id += 1;

        let response = simulate(&request);
        let pretty =
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| response.to_string());
        writeln!(out, "{pretty}").ok();
        out.flush().ok();
    }
}

/// Wrap the request in a preview response without invoking any handler.
fn simulate(request: &serde_json::Value) -> serde_json::Value {
    json!({
        "jsonrpc": "2.0",
        "result": { "echoed": request },
        "id": request.get("id").cloned().unwrap_or(serde_json::Value::Null),
    })
}
