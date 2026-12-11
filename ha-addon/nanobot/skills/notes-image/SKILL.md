---
name: notes-image
description: Put images (generated or downloaded) into the user's notes. Use when the user wants a picture, photo or generated image inside a note or checklist.
metadata: {"nanobot":{"always":true}}
---

# Images in notes

The notes are managed by the `notes` MCP tools (`create_note`, `update_note`, ...). Image bytes can NOT
be passed through tool arguments, so use the upload script, which stores the file and prints a Markdown line.

## Generated image
1. Call `generate_image` (see the image-generation skill). The result contains an artifact `path`.
2. Upload it:
   ```bash
   sh ~/.nanobot/workspace/skills/notes-image/upload.sh "<artifact path>" "short alt text"
   ```
   It prints one line such as `![alt](/images/0123abcd.png)`.
3. Put exactly that line in the note content: `create_note` (new note) or `update_note` with `append`.
4. Optionally also send the image to the user with the `message` tool (`media` = the artifact path).

## Image from the web
Do NOT open image URLs with `web_fetch` (the model cannot take image results from it). Download it instead:
```bash
curl -sSL -o /tmp/pic.jpg "https://example.com/pic.jpg"
sh ~/.nanobot/workspace/skills/notes-image/upload.sh /tmp/pic.jpg "alt text"
```
Then use the printed Markdown line in the note, the same way.

## Rules
- NEVER call `web_fetch`/`fetch` on a URL that is (or may be) an image or photo: it breaks the model request. Use `curl` via `exec` as shown above.
- Only use the Markdown line the script prints; never invent `/images/...` names and never paste base64.
- Supported formats: png, jpeg, gif, webp, max 20 MB. If the script prints an error, tell the user.
- To check what a note contains, use `read_note` (add `include_images: true` to see the pictures).
