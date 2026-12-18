![HueHaze](docs/banner.png)

# HueHaze

HueHaze controls the Govee H6176 over Wi-Fi and the BanLanX SP668E over
Bluetooth. It also supports older BanLanX controllers and WLED. You can set
colors, play effects, or share control with another phone. Light control
uses the local network or Bluetooth, without an account.

- [Install on iPhone with Feather](#install-on-iphone-with-feather)
- [Install on iPhone with Sideloadly](#install-on-iphone-with-sideloadly)
- [Install on Android](#install-on-android)
- [First setup in the shop](#first-setup-in-the-shop)
- [Ask HuzeAI](#ask-huzeai)
- [Control from two phones](#control-from-two-phones)
- [For developers](#for-developers)

## Download

Download an unsigned build from the
[Releases](https://github.com/IdyllwildElectronicRepair/HueHaze/releases) page.

| File | For |
|---|---|
| `HueHaze-<version>-ios-arm64-unsigned.ipa` | iPhone and iPad, iOS 15 or later |
| `HueHaze-<version>-android-arm64-unsigned.apk` | Android 8.0 or later, 64-bit ARM |

Sign the build before installing. On iPhone, use your certificate or an
Apple ID. On Android, use your Android signing key.

## Install on iPhone with Feather

Install [Feather](https://github.com/khcrysalis/Feather) on the iPhone. Have
your signing certificate (`.p12` file and password) and a provisioning
profile (`.mobileprovision`) for `com.huehaze.app` or a wildcard app ID ready.

1. Open Feather → **Settings** → **Certificates** →
   **+**. Choose your `.p12` file and your `.mobileprovision` file, enter the
   certificate password, and save.
2. In Safari, open the Releases page and download
   `HueHaze-…-ios-arm64-unsigned.ipa`. In the download
   list, tap the file → **Share** → **Feather**. You can also import it in
   Feather with **Library** → **+** → **Import from Files**.
3. In Feather's **Library**, tap **HueHaze** → **Sign**. Pick your
   certificate. Leave the bundle ID as `com.huehaze.app` unless your
   provisioning profile needs a different one. Tap **Sign**.
4. When signing finishes, tap **Install**, then confirm. The
   HueHaze icon appears on the home screen.
5. On iOS 16 or later, if iOS asks for Developer Mode:
   **Settings** → **Privacy & Security** → **Developer Mode** → on, then
   restart. If iOS says the developer is untrusted: **Settings** →
   **General** → **VPN & Device Management** → your certificate → **Trust**.
6. Open HueHaze and allow **Bluetooth** and **Local Network**.

To update, sign and install the new IPA the same way. Saved effects and
pairing stay on the phone.

## Install on iPhone with Sideloadly

[Sideloadly](https://sideloadly.io) runs on a Mac or Windows PC and installs
over a USB cable.

1. Install Sideloadly and open it. Connect the iPhone with a cable, unlock
   it, and tap **Trust** if the phone asks.
2. Drag `HueHaze-…-ios-arm64-unsigned.ipa` into Sideloadly. Your iPhone
   should appear under **iDevice**.
3. Pick a signing method.
   - With your own certificate (recommended), open **Advanced options** →
     **Signing mode** → use your certificate, and select your `.p12`,
     password and `.mobileprovision`.
   - With a free Apple ID, type it in **Apple account**. Apps signed
     this way stop opening after 7 days. Install again from Sideloadly to
     renew.
4. Click **Start** and wait for **Done**. Enter your Apple ID password or
   2-factor code only in Sideloadly's own window, if it asks.
5. On the iPhone, do step 5 and step 6 from the Feather section: Developer
   Mode, trust the developer, then allow Bluetooth and Local Network.

## Install on Android

Sign the APK with your own Android key first. On a computer with the Android
SDK build tools:

```sh
zipalign -p -f 4 HueHaze-<version>-android-arm64-unsigned.apk HueHaze-aligned.apk
apksigner sign --ks your-key.jks --out HueHaze.apk HueHaze-aligned.apk
adb install -r HueHaze.apk
```

You can also copy the signed `HueHaze.apk` to the phone and open it in
**Files**. Android asks once to allow installs from that app. On first launch,
allow **Nearby devices** (Bluetooth) and, on Android 17 or later, **Local
network**.

## First setup in the shop

1. In the Govee Home app, open the H6176 → settings → turn on
   **LAN Control**. The light and the phone must be on the same Wi-Fi.
2. In BanLanX, set the SP668E to a static color at low
   brightness, then close BanLanX completely. The hexagon talks to only one
   app at a time.
3. In HueHaze, open **Setup**:
   - On iPhone, add the Govee light under **Add by IP address**. Find its IP in
     your router's device list. Automatic Wi-Fi scanning needs an Apple
     permission this build does not have.
   - On Android, tap **Scan Wi-Fi** or add it by IP.
   - Tap **Scan BLE** to find the hexagon controller.
4. On **Lights**, tick the lights you want, then tap **Check selected lights**
   in Setup. It checks that each light answers, without changing it.
5. Pick a color and tap **Apply color**, or build an effect on **Effects** and
   tap **Play effect**.

## Patterns, music and weather

Open **Effects** to use these controls with the Govee strip or hexagon panels.

- **Pattern maker.** Pick Color vibe (seven palettes such as Chill, Party and
  Sunset), Rainbow, Breathe, Strobe, Candle, Beat or Sunrise, adjust it, and
  tap **Create pattern**. It lands in the timeline editor, where you can
  change any step, then **Play effect** or **Save** it. For Beat, type the
  tempo or tap **Tap tempo** along with the song.
- **Music sync.** Tap **Start music sync** and the lights change color on the
  bass beat of music playing in the room. HueHaze listens through the phone's
  microphone and analyzes the sound on the phone. It records nothing and sends
  no audio anywhere. Raise **Beat sensitivity** if the lights miss beats.
  Run it on the phone that holds the lights (the hub, when sharing).
- **Weather vibe.** Enter a town and tap **Use current weather**. The pattern
  uses warm colors on hot days, cool colors on cold days, and flashes for
  storms. It is dimmer at night and faster in wind. HueHaze sends the town
  name and the coordinates returned for it to [Open-Meteo](https://open-meteo.com).
  It needs no account or GPS access.

Lights take at most five color changes a second. Faster writes make some
Bluetooth controllers freeze, so very fast beats and strobes are smoothed to
that pace.

## Ask HuzeAI

Open **Ask** and type a request like “slow aurora with green and violet
fades.” You can also ask for a color, turn lights on or off, stop playback,
or start music sync. Scenes open in **Effects**, where you can edit and save
them. They play automatically if lights are selected. Tap an idea or one of
your last five saved prompts to fill the prompt box.

### Host Gemma on Linux Mint

Open an SSH session to the Mint server and follow the
[Ollama Linux install guide](https://docs.ollama.com/linux). Run
`hostname -I` on the server to find its LAN IPv4 address. Once Ollama is
installed as a service, run `sudo systemctl edit ollama` and add this
override with the server’s actual LAN address:

```ini
[Service]
Environment="OLLAMA_HOST=192.168.1.30:11434"
Environment="OLLAMA_NO_CLOUD=1"
```

Restart the service and download Gemma from the server shell. Substitute
your server address in both commands.

```sh
sudo systemctl enable --now ollama
sudo systemctl restart ollama
OLLAMA_HOST=192.168.1.30:11434 ollama pull gemma4:e4b
curl -fsS http://192.168.1.30:11434/api/tags
```

On the phone, open **Settings → HuzeAI**, choose **On the Ollama server**,
enter the same address, and tap **Test connection**. Leave the model set
to [`gemma4:e4b`](https://ollama.com/library/gemma4:e4b). Allow Local Network
access when prompted. SSH is for maintaining the server. HueHaze sends
prompts over HTTP to Ollama, whose LAN API requires no authentication.
Keep port 11434 on a trusted private network and leave it off the public
internet. [Ollama server settings](https://docs.ollama.com/faq)

A joined phone still sends its lighting commands through the hub.
Music sync uses the microphone on the phone that holds the lights.

### Download Gemma directly to your phone

In **Settings → HuzeAI → Offline model**, tap **Download Gemma (4.6 GB)**
while online. Keep HueHaze open until the app verifies the file. Then
select **On this phone** under **Run Gemma**. Ask works without internet
access or the Mint server. Wi-Fi lights still need a local network,
Bluetooth lights need Bluetooth, and paired phones need access to the
hub to send commands.

The phone runs [Gemma 4 E4B](https://huggingface.co/ggml-org/gemma-4-E4B-it-GGUF)
with 4-bit weights and [llama.cpp](https://github.com/ggml-org/llama.cpp).
Generation uses the phone’s memory and can take a while. **Remove Gemma** frees the
model’s storage. The server remains the default unless you switch modes.

**Settings → App preferences** sets the starting brightness for Quick
color and the timeline. **Clear saved data** asks for confirmation before
removing saved effects, pairing, prompt history and preferences from this
phone.

## Control from two phones

The hexagon controller accepts one Bluetooth connection at a time, so one
phone is the hub that talks to the lights. The second phone sends its
commands to the hub over the shop Wi-Fi. Either phone can change colors, play
or stop effects and turn the lights off, and the latest command wins.

On the hub phone (the one that stays in the shop):

1. Set up and select the lights as above.
2. Go to **Setup** → **Share control** → **Share this phone**.
3. HueHaze shows the hub's address (for example `192.168.1.20`) and an
   8-character pairing code.

On the second phone:

1. Connect to the same shop Wi-Fi.
2. Go to **Setup** → **Join a hub**, then enter the hub's address and code.
   Tap **Join hub**.
3. The **Lights** tab now lists the hub's lights. Colors, effects and power
   off run on the hub.

Both phones remember the pairing. The hub resumes sharing with the same code
when the app reopens, and the second phone stays joined. To lock out a phone, tap **New code** on the hub. To control lights
directly again, tap **Leave hub** on the second phone.

Keep HueHaze open on the hub phone. Phones pause apps in the background, and
a paused hub can't answer. If the hub's address changes
(for example after a router restart), join again with the new address. On
iPhone, the hub needs Local Network access: **Settings** → **Privacy &
Security** → **Local Network** → **HueHaze**.

The pairing code keeps other phones on the Wi-Fi out. It travels unencrypted,
so use it only on a network you trust. Five wrong codes in a row pause
pairing for 30 seconds.

## Troubleshooting

| Problem | Try this |
|---|---|
| Hexagon: "Expected … / FFE1 … No command sent" | Close BanLanX on every phone and tablet, then **Check selected lights** again. The message lists the services the controller reported. |
| Govee doesn't show up | Turn on LAN Control in Govee Home, check that the phone and light share a Wi-Fi network, and add the light by IP. |
| "Can't reach the hub phone" | Both phones on the same Wi-Fi, HueHaze open on the hub, and the address still matches the hub screen. |
| "Wrong pairing code" | Enter the code shown on the hub. If someone tapped **New code**, use the new one. |
| App won't open on iPhone | Turn on Developer Mode and trust the certificate (Feather step 5). Apps signed with a free Apple ID expire after 7 days. |

## Device compatibility

| Device | Transport | Implementation | Verification |
|---|---|---|---|
| Govee H6176 and similar LAN-enabled models | Wi-Fi / UDP | Govee local discovery, power, brightness, whole-light RGB | Documented protocol; no physical test |
| BanLanX SP668E Hexagon | BLE | Model-specific encoded power and RGB+brightness writes, E0FF/FFE1 preferred, FFE0/FFE1 fallback | Known packet fixtures from the public issue capture; experimental, not hardware tested |
| SP611E / SP620E / SP621E | BLE | Older UniLED BanLanX2 protocol, FFE0/FFE1 | Source-derived packet fixtures; no physical test |
| WLED | Wi-Fi / HTTP | Manual IPv4 entry; JSON state and power control | Documented API; no physical test |

Other models may not work. Govee's LAN commands set one color for the whole
light. The SP668E adapter does not change firmware,
wiring or per-panel assignment. HueHaze sends no bytes to a Bluetooth light
until it finds the expected writable characteristic.

## What the app does

- Discovers LAN-enabled Govee lights and named Bluetooth controllers, and adds
  Govee/WLED lights by private IPv4 address.
- Controls up to 12 selected lights together: color and brightness, or power off.
- Builds effects of up to 64 timed keyframes with fade/hold, brightness and
  looping, and saves up to 30 effects on the phone.
- Makes patterns (palettes, rainbow, breathe, strobe, candle, tempo beat,
  sunrise), follows live music through the microphone, and matches the
  current weather.
- Shares control between phones through a hub phone on the local network,
  with a remembered pairing code.
- Times effects from one Rust clock and sends to all lights at once, up to 5
  updates per second. Lights stay roughly in step, within network delay.
- Stop leaves the last color on the lights. Keep HueHaze open during playback
  because the phone may pause it in the background.
- Govee uses UDP. Check the lights to confirm they received the command.

Open `ui/index.html` in a browser for a preview with demo lights. Hardware
controls work only in the mobile app.

## For developers

The app ID is `com.huehaze.app`. Versions up to 0.1.1 were RustySync with
`com.rustysync.app`, so HueHaze installs as a separate app. Delete the old app
and re-save any effects you made in it. Crate names still say `rustysync`.
Protocol, timing and transport code is Rust (`core/`, `src-tauri/`). The
interface is plain HTML, CSS and JavaScript in `ui/`, run by Tauri 2.

Read [AGENTS.md](AGENTS.md) for project rules and [REVIEW.md](REVIEW.md) for
review results and untested hardware behavior.

```sh
gh repo clone IdyllwildElectronicRepair/HueHaze && cd HueHaze
npm ci
```

### Build an unsigned Android APK

Install Rust stable, Node.js, CMake, Android SDK 37 with NDK r29 and JDK 21.
Set `ANDROID_NDK` to your NDK r29 directory and `ANDROID_API_LEVEL` to 26
for the llama.cpp build.

```sh
rustup target add aarch64-linux-android
npm run tauri -- android init --ci --skip-targets-install
python3 scripts/configure-android.py
npm run tauri -- android build --ci --apk --target aarch64
```

### Build an unsigned iPhone IPA

Use macOS with full Xcode, XcodeGen and CMake.

```sh
rustup target add aarch64-apple-ios
npm run tauri -- ios init --ci --skip-targets-install
python3 scripts/configure-ios.py
npm run tauri -- ios build --ci --target aarch64 --no-sign
```

Automatic Govee discovery on iOS needs Apple's multicast networking
entitlement ([TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)).
Without it, use manual IP entry. Unicast control and the two-phone hub need
only Local Network permission.

### Test

```sh
cargo test --workspace --locked
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
node --check ui/app.js
python3 tests/ui_smoke.py   # needs playwright + Chromium
```

### Hardware test procedure

1. Govee Home: enable LAN Control on the H6176 and note its IP from your router.
2. BanLanX: set the SP668E to a static color at low brightness, then close the
   app to release its Bluetooth connection.
3. Add Govee by IP (iPhone) or Scan Wi-Fi (Android). Scan Bluetooth and confirm
   the SP668E. Select both and run **Setup → Check selected lights**. If
   Bluetooth reports a mismatch, record the advertised name, firmware and listed
   service IDs before trying a color command.
4. Test each light alone at 10% brightness: red, green, blue, then power off.
5. Select both and play a slow 3-color effect with 3-second fades. Check Stop,
   disconnect and reconnect.
6. Two phones: share from one, join from the other, and check color, effect,
   Stop and power off from both. Reopen both apps and confirm the pairing is
   remembered.
7. Repeat on Android and iPhone. Judge sync by the actual LEDs, not by the
   app's send timing.

### GitHub Actions

**Actions → Unsigned mobile packages → Run workflow** builds the same unsigned
packages on GitHub. Private-repository Actions can use paid minutes, so build
locally by default.

## Upstream references and licensing

HueHaze is written from upstream protocol documentation and observed
behavior. It copies no code from the Python and C++ projects below:

- [Home Assistant Govee integration](https://www.home-assistant.io/integrations/govee_light_local/) and [Govee LAN API](https://app-h5.govee.com/user-manual/wlan-guide)
- [UniLED](https://github.com/monty68/uniled) MIT, older BanLanX2 protocol; copyright and license retained in `licenses/UniLED-MIT.txt`.
- [UniLED issue #137](https://github.com/monty68/uniled/issues/137), public SP668E HCI capture; only command examples are represented in tests.
- [WLED JSON API](https://kno.wled.ge/interfaces/json-api/) for interoperability.
- [LedFx](https://github.com/LedFx/LedFx) concept reference for time-based cross-device effects; no source copied.
- [Tauri BLE client plugin](https://docs.rs/crate/tauri-plugin-blec/0.19.0).
- [Symphony LED Studio](https://github.com/imharrymartin/Symphony-LED-Studio) (MIT), reference for bass-band beat detection; no code copied.
- [govee-toolkit](https://github.com/damient/govee-toolkit) (MIT), reference for Bluetooth write pacing and scene ideas; no code copied.
- [Open-Meteo](https://open-meteo.com) free weather API, used for Weather vibe.
- [llama.cpp](https://github.com/ggml-org/llama.cpp) runs Gemma on the phone. Its license is in `licenses/llama.cpp-MIT.txt`.
- [UI/UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) and [Impeccable](https://impeccable.style) design direction.
- [Ponytail](https://github.com/DietrichGebert/ponytail) implementation and review workflow.

Project source is private. Third-party licenses apply to their components; no
blanket license has been chosen for the new source.
