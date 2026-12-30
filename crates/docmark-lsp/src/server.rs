//! Stateful LSP server loop handling document synchronization and requests.

use crate::features;
use crate::position::{Position, Utf16Index};
use crate::protocol::{
    read_message_or_skip, write_message, IncomingMessage, Notification, Request, Response,
};
use docmark_core::check;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

/// Maximum number of simultaneously open documents stored by the server.
pub const MAX_OPEN_DOCUMENTS: usize = 128;
/// Maximum byte length allowed for a single open document (4 MiB).
pub const MAX_DOCUMENT_BYTES: usize = 4 * 1024 * 1024;
/// Maximum aggregate byte length allowed across all open documents (32 MiB).
pub const MAX_TOTAL_DOCUMENT_BYTES: usize = 32 * 1024 * 1024;

/// In-memory document store and JSON-RPC request dispatcher.
#[derive(Default)]
pub struct Server {
    documents: HashMap<String, String>,
    total_bytes: usize,
    shutdown_requested: bool,
}

impl Server {
    /// Create a new language server instance with no open documents.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if the client has sent a `shutdown` request.
    pub fn shutdown_requested(&self) -> bool {
        self.shutdown_requested
    }

    /// Read framed JSON-RPC messages from `reader` and write replies to
    /// `writer` until `exit` or EOF is reached.
    pub fn run<R: BufRead, W: Write>(&mut self, reader: &mut R, writer: &mut W) -> io::Result<()> {
        loop {
            match read_message_or_skip(reader)? {
                IncomingMessage::Eof => break,
                IncomingMessage::Oversized => {
                    write_message(
                        writer,
                        &Response::err(
                            Value::Null,
                            -32600,
                            "message exceeds maximum allowed size (8 MiB)",
                        ),
                    )?;
                }
                IncomingMessage::ParseError(msg) => {
                    write_message(writer, &Response::err(Value::Null, -32700, msg))?;
                }
                IncomingMessage::Request(req) => {
                    let should_exit = self.handle_message(req, writer)?;
                    if should_exit {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn handle_message<W: Write>(&mut self, req: Request, writer: &mut W) -> io::Result<bool> {
        match req.method.as_str() {
            "initialize" => {
                if let Some(id) = req.id {
                    let result = json!({
                        "capabilities": {
                            "textDocumentSync": 1,
                            "documentSymbolProvider": true,
                            "hoverProvider": true,
                            "definitionProvider": true,
                            "referencesProvider": true,
                            "renameProvider": true,
                            "completionProvider": {
                                "triggerCharacters": [":", "#", "@"]
                            }
                        },
                        "serverInfo": {
                            "name": "docmark-lsp",
                            "version": env!("CARGO_PKG_VERSION"),
                        }
                    });
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            "initialized" | "" => {}
            "shutdown" => {
                self.shutdown_requested = true;
                if let Some(id) = req.id {
                    write_message(writer, &Response::ok(id, Value::Null))?;
                }
            }
            "exit" => {
                return Ok(true);
            }
            "textDocument/didOpen" => {
                if let (Some(uri), Some(text)) = (
                    req.params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str),
                    req.params
                        .pointer("/textDocument/text")
                        .and_then(Value::as_str),
                ) {
                    match self.store_document(uri, text) {
                        Ok(()) => self.publish_diagnostics(uri, writer)?,
                        Err(msg) => {
                            if let Some(old) = self.documents.remove(uri) {
                                self.total_bytes = self.total_bytes.saturating_sub(old.len());
                            }
                            self.publish_limit_error(uri, msg, writer)?;
                        }
                    }
                }
            }
            "textDocument/didChange" => {
                if let (Some(uri), Some(text)) = (
                    req.params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str),
                    req.params
                        .pointer("/contentChanges/0/text")
                        .and_then(Value::as_str),
                ) {
                    match self.store_document(uri, text) {
                        Ok(()) => self.publish_diagnostics(uri, writer)?,
                        Err(msg) => {
                            if let Some(old) = self.documents.remove(uri) {
                                self.total_bytes = self.total_bytes.saturating_sub(old.len());
                            }
                            self.publish_limit_error(uri, msg, writer)?;
                        }
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = req
                    .params
                    .pointer("/textDocument/uri")
                    .and_then(Value::as_str)
                {
                    if let Some(removed) = self.documents.remove(uri) {
                        self.total_bytes = self.total_bytes.saturating_sub(removed.len());
                    }
                    let notice = Notification {
                        jsonrpc: "2.0",
                        method: "textDocument/publishDiagnostics",
                        params: json!({ "uri": uri, "diagnostics": [] }),
                    };
                    write_message(writer, &notice)?;
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = req.id {
                    let result = req
                        .params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .and_then(|uri| self.documents.get(uri))
                        .map(|src| {
                            let (doc, _) = check(src);
                            let idx = Utf16Index::new(src);
                            Value::Array(features::document_symbols(&doc, &idx))
                        })
                        .unwrap_or(Value::Null);
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            "textDocument/hover" => {
                if let Some(id) = req.id {
                    let result = extract_uri_pos(&req.params)
                        .and_then(|(uri, pos)| {
                            let src = self.documents.get(uri)?;
                            let (doc, diags) = check(src);
                            let idx = Utf16Index::new(src);
                            features::hover(src, &doc, &diags, &idx, pos)
                        })
                        .unwrap_or(Value::Null);
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            "textDocument/definition" => {
                if let Some(id) = req.id {
                    let result = extract_uri_pos(&req.params)
                        .and_then(|(uri, pos)| {
                            let src = self.documents.get(uri)?;
                            let (doc, _) = check(src);
                            let idx = Utf16Index::new(src);
                            features::definition(uri, &doc, &idx, pos)
                        })
                        .unwrap_or(Value::Null);
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            "textDocument/references" => {
                if let Some(id) = req.id {
                    let include_decl = req
                        .params
                        .pointer("/context/includeDeclaration")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    let result = extract_uri_pos(&req.params)
                        .and_then(|(uri, pos)| {
                            let src = self.documents.get(uri)?;
                            let (doc, _) = check(src);
                            let idx = Utf16Index::new(src);
                            Some(Value::Array(features::references(
                                uri,
                                src,
                                &doc,
                                &idx,
                                pos,
                                include_decl,
                            )))
                        })
                        .unwrap_or_else(|| Value::Array(Vec::new()));
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            "textDocument/rename" => {
                if let Some(id) = req.id {
                    let new_name = req
                        .params
                        .get("newName")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let result = extract_uri_pos(&req.params)
                        .and_then(|(uri, pos)| {
                            let src = self.documents.get(uri)?;
                            let (doc, _) = check(src);
                            let idx = Utf16Index::new(src);
                            features::rename(uri, src, &doc, &idx, pos, new_name)
                        })
                        .unwrap_or(Value::Null);
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            "textDocument/completion" => {
                if let Some(id) = req.id {
                    let result = extract_uri_pos(&req.params)
                        .and_then(|(uri, pos)| {
                            let src = self.documents.get(uri)?;
                            let (doc, _) = check(src);
                            let idx = Utf16Index::new(src);
                            Some(Value::Array(features::completion(src, &doc, &idx, pos)))
                        })
                        .unwrap_or_else(|| Value::Array(Vec::new()));
                    write_message(writer, &Response::ok(id, result))?;
                }
            }
            _ => {
                // Reply MethodNotFound for unknown requests; ignore unknown notifications.
                if let Some(id) = req.id {
                    write_message(
                        writer,
                        &Response::err(id, -32601, format!("method not found: {}", req.method)),
                    )?;
                }
            }
        }
        Ok(false)
    }

    fn publish_diagnostics<W: Write>(&self, uri: &str, writer: &mut W) -> io::Result<()> {
        let Some(src) = self.documents.get(uri) else {
            return Ok(());
        };
        let (_, diags) = check(src);
        let idx = Utf16Index::new(src);
        let notice = Notification {
            jsonrpc: "2.0",
            method: "textDocument/publishDiagnostics",
            params: json!({
                "uri": uri,
                "diagnostics": features::lsp_diagnostics(&diags, &idx),
            }),
        };
        write_message(writer, &notice)
    }

    fn store_document(&mut self, uri: &str, text: &str) -> Result<(), &'static str> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err("document exceeds maximum allowed size (4 MiB)");
        }
        let old_len = self.documents.get(uri).map_or(0, String::len);
        if old_len == 0
            && !self.documents.contains_key(uri)
            && self.documents.len() >= MAX_OPEN_DOCUMENTS
        {
            return Err("maximum number of open documents reached");
        }
        let new_total = self
            .total_bytes
            .saturating_sub(old_len)
            .saturating_add(text.len());
        if new_total > MAX_TOTAL_DOCUMENT_BYTES {
            return Err("total open document memory limit exceeded (32 MiB)");
        }
        self.documents.insert(uri.to_string(), text.to_string());
        self.total_bytes = new_total;
        Ok(())
    }

    fn publish_limit_error<W: Write>(
        &self,
        uri: &str,
        message: &str,
        writer: &mut W,
    ) -> io::Result<()> {
        let notice = Notification {
            jsonrpc: "2.0",
            method: "textDocument/publishDiagnostics",
            params: json!({
                "uri": uri,
                "diagnostics": [{
                    "range": {
                        "start": { "line": 0, "character": 0 },
                        "end": { "line": 0, "character": 0 },
                    },
                    "severity": 1,
                    "source": "docmark",
                    "message": message,
                }],
            }),
        };
        write_message(writer, &notice)
    }
}

fn extract_uri_pos(params: &Value) -> Option<(&str, Position)> {
    let uri = params.pointer("/textDocument/uri")?.as_str()?;
    let line = params.pointer("/position/line")?.as_u64()? as u32;
    let character = params.pointer("/position/character")?.as_u64()? as u32;
    Some((uri, Position { line, character }))
}
