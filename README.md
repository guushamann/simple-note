# simple-note

A single-binary, self-hosted notes & checklists app (a Rust take on [Jotty](https://github.com/fccview/jotty)).
Everything is stored as plain Markdown files, no database.

## Run

    cp .env.example .env        # set SN_USER / SN_PASSWORD (and SN_API_TOKEN for MCP)
    cargo build --release
    ./target/release/simple-note

Open http://127.0.0.1:3000. The binary embeds the UI; copy it anywhere.

## Data layout

    data/notes/<category>/<slug>.md
    data/checklists/<category>/<slug>.md      # GFM task lists: "- [ ] item", sub-tasks indented 2 spaces
    data/images/<hash>.png|jpg|gif|webp

Files have a small YAML frontmatter (`title`, `created`, `updated`, `tags`); files without one
(e.g. created in another editor) work too. Edit them outside the app freely, it reads from disk on every request.

## Features

- WYSIWYG note editor (TipTap, same as Jotty) with autosave, tables, task lists, code, images (paste/drop/upload)
- Checklists with progress, sub-tasks, drag & drop reordering
- `[[wikilinks]]` (by title or id, `[[Target|label]]`), unresolved links offer to create the note, backlinks on each note
- Categories, tags, full-text search, themes (auto/light/dark/nord/dracula/solarized), installable PWA
- Single user login from env, signed session cookie, login rate limit

## MCP server (for agents)

- HTTP: `POST /mcp` with `Authorization: Bearer $SN_API_TOKEN` (streamable-HTTP, JSON responses)
- stdio: `simple-note mcp` (uses `SN_DATA_DIR`)

Tools: `list_notes read_note create_note update_note delete_note backlinks search list_categories
list_checklists read_checklist create_checklist add_item toggle_item edit_item remove_item delete_checklist
upload_image get_image`.

Images: pass base64 in `images: [{data_base64}]` and reference them in the content as `![alt](image:0)`,
or embed `![alt](data:image/png;base64,...)` directly, or `upload_image` first and use the returned URL.
`read_note` with `include_images: true` returns the images as MCP image content.

Example (Claude Code): `claude mcp add --transport http notes http://localhost:3000/mcp --header "Authorization: Bearer $SN_API_TOKEN"`

## Development

    cargo test
    ./build-editor.sh     # only when editor/src changes (needs Node)
