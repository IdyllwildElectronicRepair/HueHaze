# HueHaze review

## HueHaze 1.3.0 and HuzeAI

The Ponytail audit covered the changed Rust, JavaScript, markup, styles,
build configuration, and tests. It followed each Ask action through
validation and the existing local or paired-phone controls. A phone uses
one Gemma job at a time. Lights still update at most five times per second.

### Findings fixed

1. **A failed audio setup could leave the microphone open.** Music sync
   now records the stream as soon as permission is granted. The existing
   cleanup releases the tracks if audio setup fails. The browser test
   forces that failure and checks that the track ends.
2. **A stalled weather response could leave the screen busy.** The timer
   now covers both the response headers and the body. The app and README
   say that the town name and its geocoded coordinates go to Open-Meteo.
3. **A slow AI reply could use an obsolete server setting.** Editing the
   model source, host, or model invalidates the outstanding Ask request.
   Test connection also checks that its settings still match the screen.
4. **An unusually large Ollama reply could exhaust memory before
   validation.** Both commands cap responses at 1 MiB. A local server
   fixture tests the rejection.
5. **The on-device model needs a complete file.** Downloading writes to a
   temporary file. A size and SHA-256 match are required before it is
   opened for inference. Download, inference and removal share one lock.
   The local Ask command runs with llama.cpp and has no HTTP client.
   Generated actions pass through the existing schema and effect checks.
6. **The real model exposed a crash that the simulator missed.** The
   sampler already advances its grammar for each token. Advancing it a
   second time corrupted the grammar state and terminated inference. The
   generation loop now samples each token once. The local JSON grammar
   keeps the tool discriminator first, and the prompt includes tool
   examples so Gemma can distinguish power, color and scene requests.

### Software verification

- All 13 core and 15 native Rust tests passed. Mac formatting and
  Clippy checks passed. The tests cover device validation, simulated
  Ollama, hub behavior, response limits and the local model grammar.
- The live Mint contract test confirmed `gemma4:e4b` was available over
  the LAN and returned the expected power-off action through
  `ai_ask`. The test stopped before sending any light commands.
- With network access blocked, the Mac ran power-off, color at 35%
  brightness and an aurora scene through the downloaded Gemma model.
  All three replies passed native validation. The combined CPU test took
  about ten minutes, including three separate model loads. This was a
  functional test; phone inference speed remains unmeasured.
- Chromium tests cover discovery, manual IP, connection diagnostics,
  power, color, effects, presets, all seven pattern types, weather, music
  with a fake microphone, and shared control. With network disabled in
  the browser, the mocked mobile bridge exercises the local Ask command
  without calling Ollama. The tests also cover model download and removal
  controls, settings persistence, Stop, and stale replies.
- The Humanizer pass covered every README section and the mobile copy.
  It removed repeated install explanations, shortened action labels
  and corrected the weather privacy claim. Rendering at 320, 390 and
  1280 px passed the dark theme, text contrast and 48 px navigation checks.
- Both Mac-built packages passed archive, ARM64, app ID and version,
  permissions, embedded asset and unsigned checks. Neither contains
  model weights. The APK passed the 16 KiB archive and ELF alignment
  checks.

Phone memory pressure, first-time model download, inference speed, audio,
LAN and Bluetooth permissions, accessibility, and physical light behavior
still require signed tests on Android and iPhone. Weather still needs
internet access when requested.

## HueHaze 1.2.0 and HuzeAI

Reviewed the assistant change from the prompt and Settings fields through
Ollama, action validation, and the local and paired-phone light controls.
The expected load is one in-flight AI request per phone, with up to 12
selected lights and the existing five-updates-per-second playback limit.

1. The HTTP client could follow a redirect or use an environment proxy
   despite validating that the address was local. Both Ollama commands
   now use direct HTTP with redirects disabled. A connection test requires
   a successful HTTP status and a model list.
2. An Ollama reply can arrive after the user starts another command,
   changes the selected lights, or backgrounds the app. HuzeAI discards
   those replies. It uses the same Apply, Play, Power off, Stop and Music
   sync functions as the manual controls, including hub routing.
3. The Settings label wrapped on a 320 px screen. The five equal tabs
   now fit on one line at the default font size. The buttons keep at
   least 48 px of touch area, and navigation honors reduced motion.

### Release checks

- 13 core and 13 native Rust tests passed. Native tests exercised a
  simulated Ollama endpoint, including model readiness, a missing model,
  invalid replies, one retry, and redirect rejection. Clippy and
  formatting passed on the Mac.
- Chromium exercised every HuzeAI action and the existing lights,
  presets, effects, pattern maker, shared control, weather and music
  paths with fake mobile commands, weather responses and microphone.
  It also checked settings persistence, confirmed clearing, and rejecting
  an AI reply received after a newer light command.
- Rendered every tab at 320, 390 and 1280 px. The interface stayed dark
  with the system set to light. Usable text contrast, keyboard focus,
  48 px pills and no horizontal overflow passed. Impeccable flagged
  the existing font, light-art glow and timeline colors. Its static
  active-tab contrast warning did not account for the sliding pill.
  The rendered active text measured 7.86:1 against the pill.
- Both Mac-built packages passed ARM64, archive, app version and ID,
  permissions, embedded asset, and unsigned checks. The APK also passed
  16 KiB ZIP alignment.

Ready for signed device testing. Production Ollama and Gemma responses,
phone LAN and microphone permissions, BLE and Wi-Fi delivery, two-phone
timing and accessibility still require the shop setup and real devices.

## RustySync 0.1.1

Reviewed the authored core, Tauri handlers, UI, setup scripts, configuration,
and workflow. Followed device input through scan, selection, validation,
diagnostics, playback, power-off, and disconnect. The expected load is one
user controlling up to 12 lights at 5 updates per second.

### Findings fixed

1. **SP668E GATT selection** (`src-tauri/src/lib.rs`). A controller with
   writable FFE1 under FFE0 could be rejected before the first light command.
   The SP668E path now prefers writable E0FF/FFE1 and falls back to writable
   FFE0/FFE1. Preparation records the selected service for the write. The
   SP668E command encoding stays attached to the model. If both services
   fail, the diagnostic names the expected and observed IDs before any
   light command. The fallback was exercised with a virtual adapter.
2. **Govee setup on iPhone** (`ui/index.html`, `ui/app.js`,
   `scan_wifi`). An iOS Wi-Fi scan could produce an empty list even with
   Local Network access because this build lacks the Apple multicast
   entitlement. Setup opens with the manual IP form. A scan request on
   iOS returns an explicit entitlement message. The setup card explains
   per-light LAN Control and the same-Wi-Fi requirement.
3. **Connection diagnostics** (`core/src/lib.rs`, `diagnose_lights`).
   An accepted IP or Bluetooth candidate could appear usable without a
   protocol-level check. The Govee check expects a valid unicast status
   reply from the entered address. The Bluetooth check opens the link,
   inspects GATT and closes it. The connection check leaves power and color
   untouched. Both Wi-Fi scan and status use one UDP 4002 bind helper with
   an explicit port-conflict error.
4. **Mobile navigation** (`ui/index.html`, `ui/styles.css`, `ui/app.js`).
   Find or add lights now leads to Setup. Device selection, color, effects
   and setup use separate cards. The menu has three pill-shaped controls
   and a sliding indicator. Pane entry and playback feedback honor
   reduced motion. Browser checks cover 320–1440 CSS pixels, both color
   schemes, 48 CSS pixel button targets and keyboard focus.

### Verification on the Mac

- 13 core tests and 4 native tests passed. Core covers effect constraints
  and timing, cancellation, packet vectors, and validation of UDP replies.
  Native covers operation exclusion, GATT selection, disconnect error
  reporting and HTTP redirect handling. Formatting and Clippy passed on
  the core, native Mac crate and both ARM64 mobile targets.
- Two temporary simulation cases passed. The mock BLE radio exercised
  SP668E on E0FF and FFE0, legacy BanLanX on FFE0, unrelated advertisements,
  a read-only FFE1, diagnostic disconnect without writes, power, RGB,
  and reconnect. The harness ran a one-shot effect through the native
  handler on the mock Tauri runtime and checked its frame event and cleanup.
  Loopback UDP and HTTP covered Govee and WLED power and color requests,
  Govee brightness and UDP 4002 contention.
- Chromium tested real UI controls with a fake mobile bridge, including
  manual setup, the iOS discovery error, no results, grouped commands,
  diagnostic results, saving, playback and Stop. The UI and transport
  simulations exercise the app paths. The actual iOS and Android
  Bluetooth stacks, OS permission dialogs and firmware require devices.
- Both local ARM64 packages passed archive integrity, platform,
  identifier, version, permission declarations, and absence-of-signature
  checks. The Android APK passed 16 KiB ZIP and ELF segment alignment.
  Both packages contain the reviewed UI markup, JavaScript, stylesheet
  and font. See the release notes for the release fingerprints.

**Verdict** — Ready for owner-signed device testing. Validate the exact
SP668E firmware and its packet encoding on the service shown in Setup,
H6176 LAN Control and response, iPhone/Android permissions, mixed playback,
Stop, backgrounding, reconnection, and mobile accessibility. The audit
covered authored code and did not include third-party source.

## What this change does

RustySync discovers model-specific local lights, validates a user-defined effect and device selection, and renders each color from one monotonic clock. It sends the resulting frame concurrently to Wi-Fi and Bluetooth devices, checks command errors that the transports expose, and releases BLE links when done. The UI supports group selection, direct color and power controls, editable effects, and local presets.

Expected load: one user, 1–12 selected lights, 1–64 keyframes, up to five frame dispatches per second. This is not a server, parallel user system, or per-pixel streaming implementation.

Reviewed all authored Rust, HTML, CSS, JavaScript, tests, build configuration, manifests, workflow and documentation; traced the inputs from UI through validation to each transport and the stop/disconnect path. Generated lock files were checked for dependency resolution and build consistency; third-party implementation source was not audited. UI/UX Pro Max's generated design direction, native touch rules and accessibility checklist were applied.

## Findings fixed

1. **First frame could be missed by a slow start** (`core/src/lib.rs`, run_effect). The first scheduled tick may happen late; elapsed time must start at zero. Now the first dispatch uses the exact initial keyframe, later dispatches use the shared monotonic clock. Tested cancellation and constant one-shot playback.
2. **A Stop request could arrive before Rust had registered the operation** (`src-tauri/src/lib.rs`, stop; `ui/app.js`, stop handler). It previously acknowledged success even when nothing had been stopped. Now the command returns whether it found an active run, so the UI can re-enable Stop if necessary.
3. **Unverified SP668E mode command** (`core/src/lib.rs`, protocol; `src-tauri/src/lib.rs`, initialize). The capture establishes RGB and power writes, but the exact meaning of an additional mode-change frame was uncertain. Removed that frame; instruct users to select static mode in the vendor app. Captured RGB/power vectors remain in unit tests.
4. **Same Wi-Fi IP could be registered under two different protocols** (`src-tauri/src/lib.rs`, prepare_all). Duplicate detection now checks the endpoint as well as Bluetooth address. The UI prevents assigning two protocols to one manually entered IP.
5. **Cleanup errors could be silently lost** (`src-tauri/src/lib.rs`, finish and close_all). If a BLE disconnect fails, the app now communicates the failure, including when a prior operation also failed.
6. **Repeated color-frame announcements could overwhelm screen readers** (`ui/app.js`). Timing updates the button visually rather than sending a live status announcement for every frame. Important status changes remain announced. Added stop-on-hide request, larger labels and clear button loading/disabled states.
7. **Malformed saved entries could discard otherwise valid presets** (`ui/app.js`, readSaved). Null items are skipped, valid preset structure is checked, and storage errors are surfaced.
8. **Risky playback branches needed tests** (`core/src/lib.rs`). Added validation at min/max boundaries, captured controller vectors, transport failure, cancellation, invalid-effect rejection and no redundant dispatch of a constant color; exercised UI operations with mock Tauri calls.

## Previous Linux validation results

| Check | Result |
|---|---|
| Rust unit tests | 11 passed, 0 failed |
| Rust formatting (workspace and mobile crate) | passed |
| Rust Clippy, core, warnings treated as errors | passed |
| Android aarch64 cross-target cargo check | passed |
| Android aarch64 Clippy, all targets, warnings as errors | passed |
| JavaScript syntax | passed |
| Chromium UI smoke | passed: keyframe edit, validation, color and device selection, local save/reload/delete |
| Chromium mocked mobile bridge | passed: Wi-Fi and BLE scan results, group apply, power-off, play and stop |
| Responsive UI | passed no horizontal overflow at 375px, landscape 844px, 768px tablet and 1440px; system light/dark, reduced motion, 200% root font size (mobile) |
| iOS aarch64 check | blocked by absent Xcode/xcrun and Apple SDK on Linux |

### Previous Linux limitations

**Must fix before a physical-hardware release:** test both intended devices on Android/iOS, including actual BLE GATT write behavior, SP668E mode and brightness, Govee H6176 response and latency, simultaneous playback, disconnect/reconnect, and stop/background behavior. Packet fixtures verify encoding against a public capture, not a physical controller. The Wi-Fi API is UDP, so a sent datagram is not confirmation that the light received it.

**Must finish before distributing an iOS build:** generate the Tauri mobile project on macOS and compile, sign, and test it on an iPhone. Configure CoreBluetooth and local network permissions. Automatic Govee discovery on iOS requires Apple's multicast networking entitlement; manual IP entry is the supported fallback.

**Intentional shortcuts:** whole-light color only; five updates per second; up to twelve selected devices; 30 locally saved effects; SP668E known name discovery; no background service, per-pixel effects, arbitrary unknown-device writes, music analysis, cloud sync, or account system. These protect the initial scope while the transport behavior is validated.

Verdict: **Ready for developer/hardware testing, not for a production release.**

Not checked: installable APK/AAB or signed IPA, physical LED hardware, OS-level VoiceOver/TalkBack and real-device Dynamic Type, dependency security audit, Apple entitlement approval, hosted repository CI.

## Local Mac review, December 17, 2026

Reviewed the authored core, native commands and transport adapters, UI, test
suite, config, permission scripts and workflows. Traced scan, selection,
playback, Stop, power-off and error cleanup for the existing single-user
limits above. No dependency or vendored skill audit was performed.

### Findings fixed on the Mac

1. A scan could register a Govee candidate over a manually assigned WLED IP.
   Both paths now check conflicts. A changed BLE protocol clears selection,
   so the next command requires the user to select that controller again.
2. At 64 lights a manual addition could silently fail while clearing the IP
   and reporting success. The form now retains the address and reports the
   full list. Scans also report skipped entries.
3. An HTTP redirect from a WLED endpoint could report success despite no
   command reaching a controller. The adapter now accepts only 2xx responses
   and keeps redirect following disabled. A local HTTP 302 test covers it.
4. The mobile tabs scrolled out of reach on long timelines. On tall phones
   they now stay visible and switching from a scrolled pane returns to the
   controls. Kept both panes on wide screens, centered headings and device
   labels, and added pill buttons, press feedback and short transitions.
   The reduced-motion setting disables the animation and transitions.
5. The Android manifest merger rejected API 24 because the pinned BLE plugin
   requires API 26. The Android-specific Tauri config sets the minimum to 26.
   A fresh project generated with compile and target SDK 37 passed the
   permission script twice without duplicate insertions.

### Checks passed

- 11 core Rust tests and three native tests on macOS. Native tests cover
  duplicate endpoints, operation exclusion, cancellation, cleanup failures and
  the HTTP redirect. Both crates passed formatting. Workspace Clippy and
  ARM64 iPhoneOS and Android checks and Clippy passed with warnings denied.
- A separate local loopback test received Govee on, 10% brightness, red and
  off packets at UDP port 4003. A temporary desktop harness used the BLE
  plugin's mock radio to scan, reject an unrelated device and an incorrect
  service, write to virtual SP668E and SP611E controllers, stop, disconnect,
  reconnect and power off. Neither harness was linked into the releases.
- JavaScript syntax and Chromium smoke tests with preview and mocked Tauri
  commands passed. Tested manual IPv4 errors, conflicting types, list limits,
  group commands, playback progress, Stop during startup and on hide, and
  preset editing and persistence. Also checked malformed presets, storage
  write failures, color input, brightness endpoints and changed BLE types.
- Checked 320, 375, 768, 844, 1024 and 1440 CSS pixel layouts in both themes,
  reduced motion, visible button dimensions of at least 48 by 48 CSS pixels,
  and 200% root font sizing at 375 pixels. Reviewed phone and tablet previews.
  Keyboard focus and tab switching passed. Sampled normal text, secondary
  text, CTA and error color pairs exceeded 4.5:1 in both themes.
- The unsigned iPhoneOS archive passed ZIP integrity, single application,
  bundle identifier, ARM64 Mach-O, CoreBluetooth linkage, local network and
  Bluetooth usage description checks. No signature load command, signature
  directory or provisioning profile was present. codesign reported unsigned.
- The Android release passed ZIP and package checks with minimum API 26,
  target 37 and only arm64-v8a. The packaged Rust library is AArch64 ELF
  with 16 KiB segment alignment. Both standard and 16 KiB zipalign checks
  passed. No APK signing block or JAR signature files were present.
  apksigner reported a missing META-INF/MANIFEST.MF, as expected for the
  unsigned build. The compiled AndroidManifest.xml was present and readable.
  It declares network access, local network, Bluetooth scan and connect.
  The BLE library also declares coarse and fine location and marks scanning
  neverForLocation. Check OS permission behavior on real phones.
- Both packages use com.rustysync.app version 0.1.0. Embedded JavaScript,
  CSS and font bytes matched the source. See the release notes for sizes and hashes.
  Gradle reported upstream plugin API and Java 8 target deprecations.
  Recheck before upgrading the generated project to Gradle 10.

### Still requires hardware

Run the README procedure on **both** mobile platforms after owner signing.
Verify permission prompts and denial recovery, multicast and manual unicast,
H6176 power, brightness and RGB response, SP668E advertisements, E0FF/FFE1
write mode and color scaling, mixed-device timing, Stop, backgrounding,
link loss and reconnect. Check VoiceOver, TalkBack, system text scaling,
safe areas and touch behavior on the devices. No phone, real light, LAN scan,
firmware change, entitlement approval or signed installation was tested.

## HueHaze 1.0.0 review, December 17, 2026 (Claude)

Scope: the HueHaze display rename, the Impeccable UI polish, and the new
two-phone **Share control** hub (`src-tauri/src/hub.rs`, the
`play_on`/`off_on`/`take_over` changes in `src-tauri/src/lib.rs`, and the
`ui/` changes). Ponytail Review and Audit were applied to every authored
line. Callers of the changed `play_effect`/`power_off` paths were traced.
Expected load: two phones, 1–12 lights, a few commands a minute.

### Design

One phone is the hub and keeps the lights. The hexagon accepts only one
Bluetooth connection, so the hub is the only phone that talks to it. A
paired phone sends one JSON line per TCP connection to the hub
(port 47710), with an 8-character pairing code from a 32-character
unambiguous alphabet (40 bits, `crypto.getRandomValues`). The hub accepts
private, link-local and loopback peers only. It limits requests to 64 KiB
and 5 seconds, compares codes in constant time, and pauses pairing for 30
seconds after five wrong codes. Light names are sent only after a correct
code. Play and power-off now take over from a running effect ("last
command wins") instead of failing with "another operation is running". The
hub code, hub on/off and the joined hub are kept in localStorage, so
neither phone re-enters the code.

### Findings fixed during review

1. iOS may close a suspended app's listening socket. The hub now restarts
   sharing when the app returns to the foreground.
2. A joined phone could still scan or add its own lights, which its Lights
   tab doesn't show. Scan and Add by IP are disabled while joined.
3. Removed an unused `port` field from `hub_start` and a duplicate 12-light
   check in `hub_set_devices` (`prepare_all` enforces it).
4. Removed an unreachable label branch in the hub executor and simplified
   the stop path.
5. UI: replaced text glyph icons (∿ ＋ ×) with SVG, removed the banned
   eyebrow label, flattened nested cards, unified left alignment, moved to
   a single violet accent and shortened motion to 200–260 ms. Removed a
   colored hover glow flagged by the Impeccable detector.

### Checks run on the Mac

| Check | Result |
|---|---|
| Native app tests (`src-tauri --lib`), incl. 4 hub tests: simulated paired phone status/play/stop/off, code normalization, wrong-code lockout, empty hub, unreadable and oversized requests | 8 passed |
| Core tests | 13 passed |
| Clippy (`-D warnings`), host; `cargo check` for aarch64-linux-android and aarch64-apple-ios | passed |
| UI smoke + mocked mobile bridge, both color schemes, 6 viewports, reduced motion, 200% text, plus hub/join flows with remembered pairing | passed |
| Impeccable detector | 2 intentional findings left: the hero light-art glow and the incumbent Plus Jakarta Sans font |

The app ID changed from `com.rustysync.app` to `com.huehaze.app`.
Phones treat 1.0.0 as a new app. The old RustySync app stays
installed until deleted, and its saved effects do not carry over.

### Not checked

Real phones and lights. In particular, nothing has verified that iOS shows
the Local Network prompt for an incoming hub connection, that the hub
survives backgrounding on Android or iPhone, or real latency between two
phones. The pairing code travels unencrypted on the LAN (marked `shortcut:`
in `hub.rs`). The hub's displayed address is a best guess from the default
route, so it may show the cellular address if Wi-Fi is off.

## HueHaze 1.1.0 additions, December 17, 2026 (Claude)

Scope: banner-matched gradient background, dark mode only, and the pattern
maker (`ui/patterns.js`, Effects tab), Music sync (`play_live`, `live_color`,
`core::run_frames`) and Weather vibe. Symphony LED Studio, govee-toolkit and
AnythingLLM were read as references only; no code was copied. AnythingLLM
needs a desktop or server, so nothing from it runs on the phone.

Review fixes: music sync button now updates once the microphone starts; the
weather lookup no longer relies on `AbortSignal.timeout` (missing before
iOS 16); the audio context is resumed because iOS can create it suspended.

Checks: all text colors keep at least 4.8:1 contrast over the brightest
part of the gradient. The UI test covers every pattern at its slider limits,
weather (mocked replies, including an unknown place) and music sync
start/stop with Chromium's fake microphone, and asserts the app stays dark
when the phone prefers light. Impeccable detect: no new findings.

Not checked: real microphone beat detection on Android and iPhone (iOS
WKWebView microphone access on the app's `tauri://` origin is unverified),
Open-Meteo from the phones, and every pattern on the real lights.
