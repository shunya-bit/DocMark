//! Integration tests exercising `docmark_lsp::Server` over framed JSON-RPC.

use docmark_lsp::protocol::{write_message, MAX_MESSAGE_BYTES};
use docmark_lsp::Server;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read};

fn run_session(messages: &[Value]) -> (Vec<Value>, bool) {
    let mut input = Vec::new();
    for msg in messages {
        write_message(&mut input, msg).expect("failed to encode request");
    }

    let mut reader = io::Cursor::new(input);
    let mut output = Vec::new();
    let mut server = Server::new();
    server
        .run(&mut reader, &mut output)
        .expect("server returned an error");

    let responses = parse_all_messages(&output);
    (responses, server.shutdown_requested())
}

fn parse_all_messages(bytes: &[u8]) -> Vec<Value> {
    let mut cursor = io::Cursor::new(bytes);
    let mut out = Vec::new();

    loop {
        let mut content_length: Option<usize> = None;
        let mut header = String::new();
        loop {
            header.clear();
            let n = cursor.read_line(&mut header).expect("read header");
            if n == 0 {
                return out;
            }
            let trimmed = header.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some((name, val)) = trimmed.split_once(':') {
                if name.trim().eq_ignore_ascii_case("content-length") {
                    content_length = Some(val.trim().parse().expect("valid length"));
                }
            }
        }
        let len = content_length.expect("Content-Length present");
        let mut body = vec![0u8; len];
        cursor.read_exact(&mut body).expect("read body");
        out.push(serde_json::from_slice(&body).expect("valid JSON"));
    }
}

#[test]
fn full_lifecycle_and_diagnostics() {
    let uri = "file:///doc.dmk";
    let (msgs, shutdown) = run_session(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": "docmark",
                    "version": 1,
                    "text": ":::unknown\nhi\n:::\n"
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": uri, "version": 2 },
                "contentChanges": [{ "text": "# Clean {#clean}\n\nAll good.\n" }]
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/documentSymbol",
            "params": { "textDocument": { "uri": uri } }
        }),
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": { "textDocument": { "uri": uri } }
        }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }),
        json!({ "jsonrpc": "2.0", "method": "exit" }),
    ]);

    assert!(shutdown);
    // initialize response
    assert_eq!(msgs[0]["id"], 1);
    assert_eq!(msgs[0]["result"]["serverInfo"]["name"], "docmark-lsp");

    // didOpen reports DM002
    assert_eq!(msgs[1]["method"], "textDocument/publishDiagnostics");
    let first_diags = msgs[1]["params"]["diagnostics"].as_array().unwrap();
    assert!(!first_diags.is_empty());
    assert_eq!(first_diags[0]["code"], "DM002");

    // didChange clears diagnostics
    assert_eq!(msgs[2]["method"], "textDocument/publishDiagnostics");
    assert_eq!(
        msgs[2]["params"]["diagnostics"].as_array().unwrap().len(),
        0
    );

    // documentSymbol returns the heading
    assert_eq!(msgs[3]["id"], 2);
    assert_eq!(msgs[3]["result"][0]["name"], "Clean");

    // didClose publishes empty diagnostics
    assert_eq!(msgs[4]["method"], "textDocument/publishDiagnostics");
    assert_eq!(
        msgs[4]["params"]["diagnostics"].as_array().unwrap().len(),
        0
    );

    // shutdown returns null
    assert_eq!(msgs[5]["id"], 3);
    assert!(msgs[5]["result"].is_null());
}

#[test]
fn exit_without_shutdown_reports_false() {
    let (_msgs, shutdown) = run_session(&[json!({ "jsonrpc": "2.0", "method": "exit" })]);
    assert!(!shutdown);
}

#[test]
fn unknown_request_returns_method_not_found() {
    let (msgs, _shutdown) = run_session(&[
        json!({ "jsonrpc": "2.0", "id": 99, "method": "docmark/nonexistent" }),
        json!({ "jsonrpc": "2.0", "method": "unknown/notification" }),
    ]);

    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["id"], 99);
    assert_eq!(msgs[0]["error"]["code"], -32601);
}

#[test]
fn definition_references_and_rename_over_protocol() {
    let uri = "file:///links.dmk";
    let text = "# Intro {#intro}\n\nGo to [target](#target).\n\n## Target {#target}\n";
    let (msgs, _) = run_session(&[
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": "docmark",
                    "version": 1,
                    "text": text
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": 2, "character": 8 }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "textDocument/references",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": 2, "character": 8 },
                "context": { "includeDeclaration": true }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "textDocument/rename",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": 2, "character": 8 },
                "newName": "dest"
            }
        }),
    ]);

    // msgs[0] is publishDiagnostics
    assert_eq!(msgs[1]["id"], 10);
    assert_eq!(msgs[1]["result"]["range"]["start"]["line"], 4);

    assert_eq!(msgs[2]["id"], 11);
    assert_eq!(msgs[2]["result"].as_array().unwrap().len(), 2);

    assert_eq!(msgs[3]["id"], 12);
    let edits = msgs[3]["result"]["changes"][uri].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0]["newText"], "dest");
    assert_eq!(edits[1]["newText"], "dest");
}

#[test]
fn malformed_json_body_returns_parse_error_and_continues() {
    let body = b"{oops";
    let mut input = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    input.extend_from_slice(body);
    write_message(
        &mut input,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .expect("encode initialize");

    let mut reader = io::Cursor::new(input);
    let mut output = Vec::new();
    let mut server = Server::new();
    server.run(&mut reader, &mut output).expect("server run");

    let msgs = parse_all_messages(&output);
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0]["error"]["code"], -32700);
    assert_eq!(msgs[1]["id"], 1);
}

#[test]
fn oversized_message_returns_error_and_keeps_open_docs() {
    let uri = "file:///keep.dmk";
    let mut input = Vec::new();
    write_message(
        &mut input,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": "docmark",
                    "version": 1,
                    "text": "# Kept {#kept}\n"
                }
            }
        }),
    )
    .expect("encode didOpen");

    let big_len = MAX_MESSAGE_BYTES + 16;
    input.extend_from_slice(format!("Content-Length: {big_len}\r\n\r\n").as_bytes());
    input.extend(vec![b' '; big_len]);

    write_message(
        &mut input,
        &json!({
            "jsonrpc": "2.0",
            "id": 42,
            "method": "textDocument/documentSymbol",
            "params": { "textDocument": { "uri": uri } }
        }),
    )
    .expect("encode documentSymbol");

    let mut reader = io::Cursor::new(input);
    let mut output = Vec::new();
    let mut server = Server::new();
    server.run(&mut reader, &mut output).expect("server run");

    let msgs = parse_all_messages(&output);
    assert_eq!(msgs.len(), 3);
    assert_eq!(msgs[0]["method"], "textDocument/publishDiagnostics");
    assert_eq!(msgs[1]["error"]["code"], -32600);
    assert_eq!(msgs[2]["id"], 42);
    assert_eq!(msgs[2]["result"][0]["name"], "Kept");
}
