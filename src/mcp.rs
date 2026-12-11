//! Minimal MCP server (JSON-RPC 2.0): used over HTTP (`POST /mcp`) and stdio.

use crate::{checklist, store::{self, Doc, Kind, Store}};
use base64::Engine as _;
use serde_json::{json, Value};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

pub fn handle(store: &Store, req: Value) -> Option<Value> {
    if let Value::Array(items) = req {
        let out: Vec<Value> = items.into_iter().filter_map(|r| handle(store, r)).collect();
        return if out.is_empty() { None } else { Some(Value::Array(out)) };
    }
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = match id {
        Some(i) if !i.is_null() => i,
        _ => return None, // notification (or malformed): no response
    };
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": req.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18"),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "simple-note", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Notes and checklists stored as Markdown. Notes support GFM, [[wikilinks]], images and Mermaid diagrams. \
DIAGRAMS: when the user asks for a chart, graph, diagram, flow, timeline, schedule, org chart, mind map, ER diagram or similar, write it as a Mermaid diagram in a fenced code block (```mermaid ... ```), which the app renders visually. Do not use ASCII art or images for diagrams. \
IMAGES: pass base64 bytes in `images` and reference them in the content as ![alt](image:0), or call upload_image and use the returned URL."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => Ok(call(store, req.get("params").unwrap_or(&Value::Null))),
        _ => Err(json!({ "code": -32601, "message": format!("method not found: {method}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

fn s(desc: &str) -> Value { json!({ "type": "string", "description": desc }) }
fn images_schema() -> Value {
    json!({ "type": "array", "description": "Images as base64 (png/jpeg/gif/webp). Reference image N in `content` as ![alt](image:N). Inline data:image/...;base64 URIs in content also work.",
        "items": { "type": "object", "properties": { "data_base64": { "type": "string" } }, "required": ["data_base64"] } })
}
fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({ "name": name, "description": desc, "inputSchema": { "type": "object", "properties": props, "required": required } })
}

fn tools() -> Vec<Value> {
    let id = s("Document id, e.g. 'meeting-notes' or 'work/meeting-notes' (from list_*)");
    vec![
        tool("list_notes", "List notes (id, title, category, tags, updated).", json!({ "category": s("Only this category") }), &[]),
        tool("read_note", "Read a note's Markdown. With include_images the referenced images are returned too.",
            json!({ "id": id, "include_images": { "type": "boolean" } }), &["id"]),
        tool("create_note", "Create a note. Content is Markdown; supports [[wikilinks]] to other notes, images and Mermaid diagrams. MERMAID DIAGRAMS: for any chart/graph/diagram/flowchart/sequence/gantt/pie/mindmap/ER/timeline request, put a Mermaid diagram in the content as a fenced block (```mermaid\nflowchart TD\n  A[Start] --> B[End]\n```); the app renders it as a real diagram. Do not draw ASCII art. Quote labels with special characters: A[\"Label (x)\"]. Bar/line charts: use xychart-beta; shares: pie.",
            json!({ "title": s("Note title"), "content": s("Markdown body (may contain ```mermaid blocks for diagrams)"), "category": s("Optional category (folder)"),
                    "tags": { "type": "array", "items": { "type": "string" } }, "images": images_schema() }), &["title", "content"]),
        tool("update_note", "Replace (content) or extend (append) a note, and/or change title and tags. Markdown supports Mermaid diagrams: for charts/graphs/diagrams append a fenced ```mermaid block (rendered visually; no ASCII art).",
            json!({ "id": id, "title": s("New title"), "content": s("Replace the whole body"), "append": s("Text appended to the body"),
                    "tags": { "type": "array", "items": { "type": "string" } }, "images": images_schema() }), &["id"]),
        tool("delete_note", "Delete a note permanently.", json!({ "id": id }), &["id"]),
        tool("backlinks", "List notes/checklists that link to this one with [[wikilinks]].",
            json!({ "id": id, "kind": s("note (default) or checklist") }), &["id"]),
        tool("search", "Full-text search over titles, tags and bodies of notes and checklists.",
            json!({ "query": s("Space separated terms (all must match)"), "kind": s("note, checklist or omit for both") }), &["query"]),
        tool("list_categories", "List categories with document counts.", json!({}), &[]),
        tool("list_checklists", "List checklists with progress.", json!({ "category": s("Only this category") }), &[]),
        tool("read_checklist", "Read a checklist; items have an index used by other checklist tools.", json!({ "id": id }), &["id"]),
        tool("create_checklist", "Create a checklist.", json!({ "title": s("Title"), "items": { "type": "array", "items": { "type": "string" } }, "category": s("Optional category") }), &["title"]),
        tool("add_item", "Add an item (optionally as a sub-task of item index `parent`).",
            json!({ "id": id, "text": s("Item text"), "parent": { "type": "integer" } }), &["id", "text"]),
        tool("toggle_item", "Toggle or set the done state of an item.",
            json!({ "id": id, "index": { "type": "integer" }, "done": { "type": "boolean", "description": "Omit to toggle" } }), &["id", "index"]),
        tool("edit_item", "Change an item's text.", json!({ "id": id, "index": { "type": "integer" }, "text": s("New text") }), &["id", "index", "text"]),
        tool("remove_item", "Remove an item and its sub-tasks.", json!({ "id": id, "index": { "type": "integer" } }), &["id", "index"]),
        tool("delete_checklist", "Delete a checklist permanently.", json!({ "id": id }), &["id"]),
        tool("upload_image", "Store an image and get back a URL + Markdown snippet to put in a note.",
            json!({ "data_base64": s("Base64 image bytes (png/jpeg/gif/webp, max 20 MB)"), "alt": s("Alt text") }), &["data_base64"]),
        tool("get_image", "Fetch a stored image by name (the part after /images/).", json!({ "name": s("e.g. 0123abcd.png") }), &["name"]),
    ]
}

type R = Result<Vec<Value>, String>;

fn text(v: impl serde::Serialize) -> Value {
    json!({ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() })
}
fn err(e: store::Error) -> String { e.to_string() }

fn call(store: &Store, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    match run(store, name, &args) {
        Ok(content) => json!({ "content": content, "isError": false }),
        Err(m) => json!({ "content": [{ "type": "text", "text": m }], "isError": true }),
    }
}

fn arg_s<'a>(a: &'a Value, k: &str) -> Option<&'a str> { a.get(k).and_then(Value::as_str) }
fn req_s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    arg_s(a, k).ok_or_else(|| format!("missing string argument '{k}'"))
}
fn req_i(a: &Value, k: &str) -> Result<usize, String> {
    a.get(k).and_then(Value::as_u64).map(|n| n as usize).ok_or_else(|| format!("missing integer argument '{k}'"))
}
fn tags_arg(a: &Value) -> Option<Vec<String>> {
    a.get("tags").and_then(Value::as_array).map(|v| v.iter().filter_map(|t| t.as_str().map(str::to_string)).collect())
}
fn images_arg(a: &Value) -> Result<Vec<Vec<u8>>, String> {
    let mut out = Vec::new();
    for (i, im) in a.get("images").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let d = im.get("data_base64").and_then(Value::as_str).ok_or(format!("images[{i}].data_base64 missing"))?;
        out.push(decode_b64(d).map_err(|e| format!("images[{i}]: {e}"))?);
    }
    Ok(out)
}
fn decode_b64(d: &str) -> Result<Vec<u8>, String> {
    let d = d.split_once(";base64,").map(|x| x.1).unwrap_or(d);
    let d: String = d.chars().filter(|c| !c.is_whitespace()).collect();
    B64.decode(d).map_err(|e| format!("bad base64: {e}"))
}

fn meta(d: &Doc) -> Value {
    let mut v = json!({ "id": d.id, "title": d.title, "category": d.category(), "tags": d.tags, "updated": d.updated });
    if d.kind == Kind::Checklist {
        let (done, total) = checklist::progress(&checklist::parse(&d.body));
        v["done"] = done.into();
        v["total"] = total.into();
    }
    v
}

fn checklist_json(d: &Doc) -> Value {
    let items = checklist::parse(&d.body);
    let (done, total) = checklist::progress(&items);
    json!({ "id": d.id, "title": d.title, "done": done, "total": total, "items": items })
}

fn image_blocks(store: &Store, body: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for part in body.split("/images/").skip(1) {
        let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
        if seen.contains(&name) || seen.len() >= 8 {
            continue;
        }
        if let Ok((bytes, mime)) = store.read_image(&name) {
            out.push(json!({ "type": "image", "data": B64.encode(bytes), "mimeType": mime }));
        }
        seen.push(name);
    }
    out
}

fn run(store: &Store, name: &str, a: &Value) -> R {
    let cat_filter = |d: &Doc| arg_s(a, "category").is_none_or(|c| d.category() == Some(c));
    match name {
        "list_notes" => Ok(vec![text(store.all(Kind::Note).iter().filter(|d| cat_filter(d)).map(meta).collect::<Vec<_>>())]),
        "list_checklists" => Ok(vec![text(store.all(Kind::Checklist).iter().filter(|d| cat_filter(d)).map(meta).collect::<Vec<_>>())]),
        "list_categories" => Ok(vec![text(store.categories().into_iter().map(|(c, n)| json!({ "category": c, "count": n })).collect::<Vec<_>>())]),
        "read_note" => {
            let d = store.get(Kind::Note, req_s(a, "id")?).map_err(err)?;
            let mut out = vec![text(json!({ "id": d.id, "title": d.title, "category": d.category(), "tags": d.tags,
                                            "created": d.created, "updated": d.updated, "content": d.body }))];
            if a.get("include_images").and_then(Value::as_bool) == Some(true) {
                out.extend(image_blocks(store, &d.body));
            }
            Ok(out)
        }
        "create_note" => {
            let body = store.localize_images(req_s(a, "content")?, &images_arg(a)?).map_err(err)?;
            let d = store.create(Kind::Note, req_s(a, "title")?, arg_s(a, "category"), &body, tags_arg(a).unwrap_or_default()).map_err(err)?;
            Ok(vec![text(meta(&d))])
        }
        "update_note" => {
            let imgs = images_arg(a)?;
            let content = arg_s(a, "content").map(|c| store.localize_images(c, &imgs)).transpose().map_err(err)?;
            let append = arg_s(a, "append").map(|c| store.localize_images(c, &imgs)).transpose().map_err(err)?;
            let d = store
                .modify(Kind::Note, req_s(a, "id")?, |d| {
                    if let Some(t) = arg_s(a, "title") {
                        if t.trim().is_empty() {
                            return Err(store::Error::Invalid("title is empty".into()));
                        }
                        d.title = t.trim().to_string();
                    }
                    if let Some(t) = tags_arg(a) {
                        d.tags = store::clean_tags(t);
                    }
                    if let Some(c) = &content {
                        d.body = c.clone();
                    }
                    if let Some(x) = &append {
                        if !d.body.is_empty() && !d.body.ends_with('\n') {
                            d.body.push('\n');
                        }
                        d.body.push_str(x);
                    }
                    Ok(())
                })
                .map_err(err)?;
            Ok(vec![text(meta(&d))])
        }
        "delete_note" => store.delete(Kind::Note, req_s(a, "id")?).map(|_| vec![text("deleted")]).map_err(err),
        "delete_checklist" => store.delete(Kind::Checklist, req_s(a, "id")?).map(|_| vec![text("deleted")]).map_err(err),
        "backlinks" => {
            let kind = arg_s(a, "kind").and_then(Kind::parse).unwrap_or(Kind::Note);
            let d = store.get(kind, req_s(a, "id")?).map_err(err)?;
            Ok(vec![text(store.backlinks(&d).iter().map(|b| json!({ "kind": b.kind, "id": b.id, "title": b.title })).collect::<Vec<_>>())])
        }
        "search" => {
            let kind = arg_s(a, "kind").and_then(Kind::parse);
            let hits = store.search(req_s(a, "query")?, kind);
            Ok(vec![text(hits.iter().take(50).map(|(d, sn)| json!({ "kind": d.kind, "id": d.id, "title": d.title, "snippet": sn })).collect::<Vec<_>>())])
        }
        "read_checklist" => store.get(Kind::Checklist, req_s(a, "id")?).map(|d| vec![text(checklist_json(&d))]).map_err(err),
        "create_checklist" => {
            let mut body = String::new();
            for it in a.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                body = checklist::add(&body, it, None).map_err(err)?;
            }
            let d = store.create(Kind::Checklist, req_s(a, "title")?, arg_s(a, "category"), &body, vec![]).map_err(err)?;
            Ok(vec![text(checklist_json(&d))])
        }
        "add_item" | "toggle_item" | "edit_item" | "remove_item" => {
            let d = store
                .modify(Kind::Checklist, req_s(a, "id")?, |d| {
                    d.body = match name {
                        "add_item" => checklist::add(&d.body, req_s(a, "text").map_err(store::Error::Invalid)?, a.get("parent").and_then(Value::as_u64).map(|p| p as usize))?,
                        "toggle_item" => checklist::set_done(&d.body, req_i(a, "index").map_err(store::Error::Invalid)?, a.get("done").and_then(Value::as_bool))?,
                        "edit_item" => checklist::edit(&d.body, req_i(a, "index").map_err(store::Error::Invalid)?, req_s(a, "text").map_err(store::Error::Invalid)?)?,
                        _ => checklist::remove(&d.body, req_i(a, "index").map_err(store::Error::Invalid)?)?,
                    };
                    Ok(())
                })
                .map_err(err)?;
            Ok(vec![text(checklist_json(&d))])
        }
        "upload_image" => {
            let n = store.save_image(&decode_b64(req_s(a, "data_base64")?)?).map_err(err)?;
            let alt = arg_s(a, "alt").unwrap_or("image");
            Ok(vec![text(json!({ "url": format!("/images/{n}"), "markdown": format!("![{alt}](/images/{n})") }))])
        }
        "get_image" => {
            let (bytes, mime) = store.read_image(req_s(a, "name")?).map_err(err)?;
            Ok(vec![json!({ "type": "image", "data": B64.encode(bytes), "mimeType": mime })])
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

/// Run the MCP server over stdio (one JSON message per line).
pub fn serve_stdio(store: &Store) -> std::io::Result<()> {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(v) => handle(store, v),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
        };
        if let Some(r) = resp {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}
