# HuzeAI

In 1.3, **On the Ollama server** is the default. For Linux Mint setup over SSH, see [the README](../README.md#host-gemma-on-linux-mint). **On this phone** runs Gemma 4 E4B with llama.cpp. It downloads the
4-bit model once, validates its size and SHA-256, and then calls inference
without a network request. That path uses the same lighting schema, Rust
validation and UI dispatcher as Ollama. **On the Ollama server** retains
the Ollama path described below.

## Ollama implementation spec

Ollama runs on a computer on the same LAN as the phones. HueHaze calls
Ollama directly over the LAN without a separate backend or account.

## Facts that shape the design

- App = Rust (`core/`, `src-tauri/`) + plain HTML/CSS/JS in `ui/` (Tauri 2).
  There is no Python app code; do not add one (Ollama already is the server).
- Lights take whole-light color only. Govee H6176 (LAN) and BanLanX SP668E
  (BLE) have no segment control here. "Gradients" = faded keyframes over time.
- Editor model (`core::Effect`): `frames` 1–64 of
  `{color:{r,g,b}, duration_ms 200–60000, fade:bool}`, `looping:bool`,
  `brightness 1–100`. `Effect::validate()` is the single source of truth.
- Sending is paced at 5 Hz in `core::run_frames` (BLE controllers stall if
  written faster). All AI actions go through the existing commands
  (`play_effect`, `power_off`, `stop`, `play_live`) so pacing, take-over
  ("last command wins") and two-phone hub sharing keep working.

## Native controller: `src-tauri/src/ai.rs`

Command `ai_ask(server: String, model: String, prompt: String) -> AiAction`.

1. Validate: `server` is a private/loopback IPv4 or `host:port` on a private
   address (reuse the private-IPv4 rule `Device::validate` uses); prompt 1–500
   chars; model 1–80 chars of `[A-Za-z0-9._:-]`.
2. POST to `/api/chat` at the local address, using port `11434` by default
   (reqwest, direct HTTP) with `stream:false`, `think:false`, `options.temperature 0.4`,
   `messages:[system, user]` and `format: <JSON Schema below>` (Ollama
   structured outputs = constrained decoding). Timeout 90 s.
3. Parse `message.content` into `AiAction` with serde
   `#[serde(deny_unknown_fields)]` (the Pydantic equivalent). For scenes,
   convert to `core::Effect` and run `validate()`; clamp nothing silently.
   One retry on a parse/validation failure, sending the error back to the
   model; then return a clear error.
4. Return the action to the UI. The UI dispatches it with the commands it
   already uses, so joined phones route through the hub automatically.

### Tool schema (one object, `tool` is the discriminator)

```json
{"tool":"set_power","on":true}
{"tool":"set_color","color":"#ff8a3d","brightness":60}
{"tool":"stop"}
{"tool":"music_sync","start":true,"palette":"party"}
{"tool":"generate_editor_scene","name":"Cyberpunk rain","looping":true,
 "brightness":70,"frames":[{"color":"#00e5ff","seconds":1.5,"fade":true},
                           {"color":"#7019ab","seconds":1,"fade":true}]}
```

Limits: color `^#[0-9a-fA-F]{6}$`; brightness 1–100; frames 2–24 for
scenes (keeps decoding fast; editor allows up to 64); seconds 0.2–60;
palette one of `chill party sunset ocean forest neon cozy` (`Patterns.palettes`).
Serde enum: `#[serde(tag="tool", rename_all="snake_case", deny_unknown_fields)]`.

### System prompt (keep it short; E4B is small)

> You are HuzeAI, HueHaze's lighting designer. Lights show one color at a time;
> design motion through keyframes over time. Reply with exactly one JSON
> tool call. For moods, scenes or vibes use generate_editor_scene with 4–12
> frames of a cohesive palette: analogous hues plus one accent, varied
> lightness, never plain primaries unless asked. Calm moods: 3–8 s fades.
> Energetic: 0.4–1.5 s, mix holds and fades. Flicker (fire, candle): many
> short warm frames with uneven timing. Examples: "cyberpunk rain" = deep
> navy, teal, magenta, electric cyan, quick fades with a brief bright flash;
> "cozy hearth" = amber, ember red, soft gold, uneven 0.3–1.2 s fades;
> "aurora" = green, teal, violet, slow 4–7 s fades. Use set_color only for a
> single plain color, set_power for on/off, stop to stop playback,
> music_sync for "dance to the music". Brightness 1–100.

## UI

- Tabs become five, centered: **Lights · Effects · Ask · Setup · Settings**.
  Sliding indicator math uses `--tab-count: 5`. Under 350 px hide icons
  (existing rule); labels stay ≥ 0.8rem.
- **Ask** tab: prompt bar (input + round send button, Enter submits),
  status steps in `#status` (Thinking on <computer>… → Checking the
  design… → Sending to lights… / "Scene is in the timeline"), quick-idea
  chips (Aurora, Cozy hearth, Cyberpunk rain, Ocean calm), last 5 prompts
  (localStorage `huehaze.ai.history`). A scene result loads into the editor
  (`loadEffect`), switches to Effects, and plays it.
- **Settings** tab: AI computer address + model (localStorage
  `huehaze.ai.server`, `huehaze.ai.model`), a "Test connection" button
  (`ai_ping` → GET `/api/tags`, lists whether the model is installed),
  default brightness, about (version), "Clear saved data" (effects,
  pairing, settings) with a confirm.
- CSP: no change needed (Rust makes the HTTP call).
- Same components as the rest: 48 px pills, `.panel`, `.stack`, violet accent.

## Tests

- Rust: schema round-trips; unknown field rejected; bad color/length rejected;
  scene converts to a valid `Effect`; a scene that fails `validate()` errors.
  Use a tiny local TCP server (pattern in `hub.rs` tests) as fake Ollama.
- UI smoke: mock `ai_ask` returning each tool; assert scene lands in the
  editor and plays, set_color calls `play_effect`, set_power off calls
  `power_off`, errors show in `#status`; five tabs fit at 320 px with no
  horizontal scroll; Settings persist across reload.
