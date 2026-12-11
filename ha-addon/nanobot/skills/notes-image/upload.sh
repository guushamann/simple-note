#!/bin/sh
# Upload an image file to the Simple Note server and print its Markdown.
# Usage: upload.sh /path/to/image.png [alt text]
# Credentials come from a private file written by the add-on (never from the prompt).
CONF="${NOTES_UPLOAD_CONF:-$HOME/.nanobot/notes-upload.conf}"
[ -r "$CONF" ] || { echo "error: notes upload is not configured ($CONF missing)" >&2; exit 2; }
. "$CONF"   # sets NOTES_BASE_URL and NOTES_TOKEN
FILE="$1"; ALT="${2:-image}"
[ -f "$FILE" ] || { echo "error: file not found: $FILE" >&2; exit 2; }
RESP=$(curl -sS -f -m 60 -H "Authorization: Bearer $NOTES_TOKEN" --data-binary @"$FILE" "$NOTES_BASE_URL/api/images") \
  || { echo "error: upload failed" >&2; exit 1; }
URL=$(printf '%s' "$RESP" | sed -n 's/.*"url":"\([^"]*\)".*/\1/p')
[ -n "$URL" ] || { echo "error: unexpected response: $RESP" >&2; exit 1; }
echo "![${ALT}](${URL})"
