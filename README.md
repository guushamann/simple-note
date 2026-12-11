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
- Mermaid diagrams: write a ```mermaid block (flowchart, sequence, gantt, pie, ...); rendered on the note page, live preview in the editor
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

## Home Assistant add-ons (`ha-addon/`)

Two *local* add-ons for Home Assistant OS on a Raspberry Pi (aarch64), kept separate from Home Assistant itself:

- `ha-addon/simple_note`: runs this app (web UI on port 3010, MCP at `/mcp`). Notes live in the add-on's config folder.
- `ha-addon/nanobot`: [nanobot](https://github.com/HKUDS/nanobot) (pinned to 0.5.x) with Gemini + Telegram, wired to the notes MCP server over Home Assistant's internal network, plus a `notes-image` skill so the bot can put images in notes.

Deploy (secrets are placeholders in the repo, fill them in only on the device):

    cargo zigbuild --release --target aarch64-unknown-linux-musl    # needs zig + cargo-zigbuild
    cp target/aarch64-unknown-linux-musl/release/simple-note ha-addon/simple_note/
    # replace __PASSWORD__ / __API_TOKEN__ / __GEMINI_KEY__ / __NOTES_TOKEN__ in the copies of config.yaml
    # copy each add-on folder to /addons/<name> on the Pi, then Add-on store -> reload -> Install
