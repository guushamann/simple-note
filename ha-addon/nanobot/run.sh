#!/bin/sh
# Turns the Home Assistant add-on options into nanobot's config.json, installs the notes-image
# skill, then starts the gateway. Only the keys below are managed; everything else in config.json
# (e.g. changes made later in nanobot itself) is preserved across restarts.
set -e
OPT=/data/options.json
opt() { jq -r ".$1 // empty" "$OPT"; }

export HOME=/config/home          # = /addon_configs/<id>_nanobot/home on the host
NB="$HOME/.nanobot"
CFG="$NB/config.json"
mkdir -p "$NB/workspace/skills"
[ -s "$CFG" ] || echo '{}' > "$CFG"

jq -n \
  --arg gkey "$(opt gemini_api_key)" \
  --arg gmodel "$(opt gemini_model)" \
  --arg imodel "$(opt image_model)" \
  --arg ttoken "$(opt telegram_token)" \
  --arg tuser "$(opt telegram_user_id)" \
  --arg murl "$(opt notes_mcp_url)" \
  --arg mtoken "$(opt notes_mcp_token)" \
  --arg webpw "$(opt webui_password)" \
  --argjson extra_cidrs "${EXTRA_SSRF_CIDRS:-[]}" '
  {}
  * (if $gkey != "" then {
      providers: { gemini: { apiKey: $gkey } },
      modelPresets: { primary: { provider: "gemini", model: $gmodel } },
      agents: { defaults: { modelPreset: "primary" } }
    } else {} end)
  * (if $gkey != "" and $imodel != "" then {
      tools: { imageGeneration: { enabled: true, provider: "gemini", model: $imodel } }
    } else {} end)
  * (if $ttoken != "" then {
      channels: { telegram: ({ enabled: true, token: $ttoken }
        * (if $tuser != "" then { allowFrom: [$tuser] } else {} end)) }
    } else {} end)
  * (if $webpw != "" then {
      channels: { websocket: { enabled: true, host: "0.0.0.0", port: 8765,
                               tokenIssueSecret: $webpw, websocketRequiresToken: true } }
    } else {} end)
  * (if $murl != "" then {
      tools: {
        ssrfWhitelist: (["172.30.32.0/23", "fd0c:ac1e:2100::/48"] + $extra_cidrs),
        mcpServers: { notes: ({ type: "streamableHttp", url: $murl }
          * (if $mtoken != "" then { headers: { Authorization: ("Bearer " + $mtoken) } } else {} end)) }
      }
    } else {} end)
' > /tmp/managed.json

jq -s '.[0] * .[1]' "$CFG" /tmp/managed.json > /tmp/merged.json
mv /tmp/merged.json "$CFG"
rm -f /tmp/managed.json

# Private credentials for the upload helper (read by the skill script, never shown to the model).
MURL="$(opt notes_mcp_url)"
if [ -n "$MURL" ]; then
  umask 077
  printf 'NOTES_BASE_URL=%s\nNOTES_TOKEN=%s\n' "${MURL%/mcp}" "$(opt notes_mcp_token)" > "$NB/notes-upload.conf"
fi

# (Re)install the bundled skill so updates of the add-on apply.
rm -rf "$NB/workspace/skills/notes-image"
cp -r /opt/skills/notes-image "$NB/workspace/skills/notes-image"

chown -R 1000:1000 "$HOME"
chmod 600 "$CFG" "$NB/notes-upload.conf" 2>/dev/null || true

echo "Starting nanobot (config: $CFG)"
RUN_AS="setpriv --reuid=1000 --regid=1000 --init-groups env HOME=$HOME"
# NANOBOT_MESSAGE: one-shot mode used for testing (nanobot agent -m "...")
if [ -n "$NANOBOT_MESSAGE" ]; then exec $RUN_AS nanobot agent -m "$NANOBOT_MESSAGE"; fi
exec $RUN_AS nanobot gateway
