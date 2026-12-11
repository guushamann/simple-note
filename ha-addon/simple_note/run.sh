#!/bin/sh
# Maps the Home Assistant add-on options to simple-note's environment.
OPT=/data/options.json
SN_USER="$(jq -r '.username // empty' "$OPT")"
SN_PASSWORD="$(jq -r '.password // empty' "$OPT")"
SN_API_TOKEN="$(jq -r '.api_token // empty' "$OPT")"
if [ -z "$SN_USER" ] || [ -z "$SN_PASSWORD" ]; then
  echo "Set a username and password in the add-on Configuration tab." >&2
  exit 1
fi
# Notes live in the add-on config folder (/addon_configs/<id>_simple_note on the host).
export SN_USER SN_PASSWORD SN_API_TOKEN
export SN_BIND=0.0.0.0 SN_PORT=3000 SN_DATA_DIR=/config
exec /usr/local/bin/simple-note
