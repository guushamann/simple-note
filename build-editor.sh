#!/usr/bin/env bash
# Rebuild the WYSIWYG editor bundle (assets/editor.js). Only needed when editor/src changes;
# the built bundle is committed, so `cargo build` needs no Node.
set -euo pipefail
cd "$(dirname "$0")/editor"
npm install --no-audit --no-fund
npx esbuild src/index.js --bundle --minify --format=iife --global-name=SNEditor --outfile=../assets/editor.js
cp node_modules/htmx.org/dist/htmx.min.js ../assets/htmx.min.js
cp node_modules/mermaid/dist/mermaid.min.js ../assets/mermaid.min.js
