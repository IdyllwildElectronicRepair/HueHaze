"""Browser-only UI smoke tests. Requires playwright + Chromium; no hardware calls."""
import os
import re
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

url = (Path(__file__).resolve().parents[1] / "ui/index.html").as_uri()
with sync_playwright() as playwright:
    executable = os.environ.get("CHROMIUM_PATH")
    browser = playwright.chromium.launch(executable_path=executable, args=["--no-sandbox", "--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"])
    page = browser.new_page(viewport={"width": 375, "height": 812}, color_scheme="dark")
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(url)
    assert page.locator("#mode-label").inner_text() == "UI preview"
    assert page.locator("#selected-count").inner_text() == "2 selected"
    assert page.locator("#apply").is_disabled()
    page.get_by_role("checkbox", name="Select Govee H6176").uncheck()
    assert page.locator("#selected-count").inner_text() == "1 selected"
    page.get_by_role("button", name="Ice blue").click()
    assert page.locator("#hex-value").inner_text() == "#66E0FF"
    assert page.evaluate("""[...document.querySelectorAll('button')].every(b =>
        !b.offsetWidth || (b.offsetHeight >= 48 && b.offsetWidth >= 48 &&
        parseFloat(getComputedStyle(b).borderRadius) >= b.offsetHeight / 2))""")
    page.evaluate("scrollTo(0, document.body.scrollHeight)")
    page.locator("#effects-tab").dispatch_event("click")
    assert page.locator("#effects-title").bounding_box()["y"] < 180
    assert page.evaluate("getComputedStyle(document.querySelector('#effects .panel')).animationDuration") != "0s"
    assert page.locator("#total").inner_text() == "6.0 s"
    page.get_by_role("button", name="Add keyframe").click()
    assert page.locator("#total").inner_text() == "8.0 s"
    page.locator(".frame input[type=number]").first.fill("0")
    page.get_by_role("button", name="Save", exact=True).click()
    assert "duration" in page.locator("#status").inner_text()
    page.locator(".frame input[type=number]").first.fill("2")
    page.locator("#effect-name").fill("Smoke Test")
    page.get_by_role("button", name="Save", exact=True).click()
    assert page.get_by_role("button", name="Smoke Test", exact=True).is_visible()
    page.reload()
    page.get_by_role("button", name="Effects", exact=True).click()
    page.get_by_role("button", name="Smoke Test", exact=True).click()
    assert page.locator("#frames .frame").count() == 4
    page.get_by_role("button",name="Delete Smoke Test").click()
    assert page.locator("#saved").inner_text() == "No saved effects yet."
    for width,height in [(320,640),(375,812),(844,390),(768,1024),(1024,768),(1440,900)]:
        page.set_viewport_size({"width":width,"height":height})
        for scheme in ["dark","light"]:
            page.emulate_media(color_scheme=scheme,reduced_motion="reduce")
            assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()") == "#0e0c17", "always dark"
            for tab in ["lights","effects","ask","setup","settings"]:
                page.locator("#"+tab+"-tab").click()
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (width,scheme,tab)
                assert page.evaluate("getComputedStyle(document.querySelector(\".pane:not([hidden]) .panel\")).animationName === \"none\"")
                assert page.evaluate("""[...document.querySelectorAll('button')].every(b =>
                    !b.offsetWidth || (b.offsetHeight >= 48 && b.offsetWidth >= 48))"""), (width,tab)
    page.set_viewport_size({"width":375,"height":812})
    page.evaluate("document.documentElement.style.fontSize='32px'")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert not errors, errors
    assert page.locator("#app-version").text_content() == json.loads(
        (Path(__file__).resolve().parents[1] / "src-tauri/tauri.conf.json").read_text()
    )["version"]
    native = browser.new_page(viewport={"width": 390, "height": 844}, color_scheme="dark")
    native.on("pageerror", lambda error: errors.append(str(error)))
    native.add_init_script(r"""
        window.calls = [];
        window.__TAURI__ = {
          core: {invoke: async (cmd, args) => {
            window.calls.push({cmd,args});
            if(cmd === 'scan_wifi' && window.ios) throw 'Wi-Fi discovery needs Apple’s multicast entitlement.';
            if(cmd === 'scan_wifi' && window.noWifi) return [];
            if(cmd === 'diagnose_lights') return args.devices.map(d => ({
              name:d.name, ok:d.kind === 'govee',
              detail:d.kind === 'govee' ? 'LAN reply received.' : 'Expected E0FF / FFE1. Found FFE0. No command sent.'
            }));
            if(cmd === 'scan_wifi') return [{kind:'govee',ip:'192.168.1.10',name:'H6176'}];
            if(cmd === 'scan_bluetooth') return [{kind:'sp668e',address:'test-hex',name:'Hexagon SP668E'}];
            if(cmd === 'play_effect' && args.effect.looping) {
              return new Promise(resolve => {window.finishPlayback=resolve});
            }
            if(cmd === 'stop') {
              if (window.starting) return false;
              window.finishPlayback?.(); return true;
            }
          }},
          event:{listen:async(name,fn)=>{window[name==='sync-frame'?'frame':'hubActivity']=fn}}
        };
    """)
    native.goto(url)
    assert native.locator("#mode-label").inner_text() == "Local control"
    native.get_by_role("button",name="Find or add lights").click()
    assert native.locator("#setup-tab").get_attribute("aria-pressed") == "true"
    assert native.locator("#ip").is_visible()
    native.locator(".manual summary").click()
    native.evaluate("window.ios=true")
    native.get_by_role("button",name="Scan Wi-Fi").click()
    assert "multicast entitlement" in native.locator("#status").inner_text()
    assert native.locator("#ip").is_visible()
    native.evaluate("window.ios=false")
    native.evaluate("window.noWifi=true")
    native.get_by_role("button",name="Scan Wi-Fi").click()
    assert native.locator(".manual").get_attribute("open") is not None
    assert "No Govee LAN replies" in native.locator("#status").inner_text()
    native.evaluate("window.noWifi=false")
    for ip in ["8.8.8.8", "192.168.1.255", "10.1.2.300", "10.01.1.1"]:
        native.locator("#ip").fill(ip)
        native.locator("#manual-form button").click()
        assert native.locator("#status.error").count() == 1
    native.locator("#brand").select_option("wled")
    native.locator("#ip").fill("10.0.0.2")
    native.locator("#manual-form button").click()
    native.locator("#lights-tab").click()
    native.get_by_role("checkbox",name="Select WLED 10.0.0.2").uncheck()
    native.locator("#setup-tab").click()
    native.locator("#brand").select_option("govee")
    native.locator("#ip").fill("10.0.0.2")
    native.locator("#manual-form button").click()
    assert "already registered" in native.locator("#status").inner_text()
    native.get_by_role("button",name="Scan Wi-Fi").click()
    native.get_by_role("checkbox",name="Select H6176").check()
    native.locator("#setup-tab").click()
    native.get_by_role("button",name="Scan BLE").click()
    native.get_by_role("checkbox",name="Select Hexagon SP668E").check()
    native.locator("#setup-tab").click()
    native.get_by_role("button",name="Check selected lights").click()
    assert native.locator("#check-results li").count() == 2
    assert "No command sent" in native.locator("#check-results li.error").inner_text()
    native.locator("#lights-tab").click()
    native.get_by_role("button",name="Apply color").click()
    assert native.locator("#status").inner_text() == "Color commands sent. Check your lights."
    assert native.evaluate("calls.at(-1).args.devices.length") == 2
    native.get_by_role("button",name="Power off").click()
    assert native.evaluate("calls.at(-1).cmd") == "power_off"
    native.get_by_role("button",name="Effects",exact=True).click()
    native.get_by_role("button",name="Play effect").click()
    assert native.locator("#stop").is_enabled()
    native.evaluate("frame({payload:{color:{r:1,g:2,b:3},elapsed_ms:1200}})")
    assert "1.2 s" in native.locator("#play").inner_text()
    native.evaluate("window.starting=true")
    native.locator("#stop").click()
    assert native.locator("#stop").is_enabled()
    native.evaluate("window.starting=false")
    native.get_by_role("button",name="Stop playback").click()
    native.wait_for_function("document.querySelector('#status').textContent.includes('Playback stopped')")
    assert native.locator("#stop").is_disabled()
    native.locator("#play").click()
    native.evaluate("""Object.defineProperty(document, 'hidden', {value:true});
        document.dispatchEvent(new Event('visibilitychange'))""")
    native.wait_for_function("calls.at(-1).cmd === 'stop'")
    assert native.locator("#stop").is_disabled()
    native.locator("#lights-tab").click()
    native.evaluate("""addDevices(Array.from({length:62}, (_,i) =>
        ({kind:'govee',name:'Lamp',ip:'10.1.1.'+(i+1)})))""")
    assert native.locator(".device").count() == 64
    native.locator("#setup-tab").click()
    native.locator("#ip").fill("192.168.1.3")
    native.locator("#manual-form button").click()
    assert "full" in native.locator("#status.error").inner_text()
    assert native.locator("#ip").input_value() == "192.168.1.3"
    assert not errors, errors

    # Shared control: hub phone and a paired phone, with remembered pairing.
    share = browser.new_page(viewport={"width": 390, "height": 844}, color_scheme="dark")
    share.on("pageerror", lambda error: errors.append(str(error)))
    share.add_init_script(r"""
        window.calls = [];
        const lights = ['Strip', 'Hexagon'];
        window.__TAURI__ = {
          core: {invoke: async (cmd, args) => {
            window.calls.push({cmd, args});
            if (cmd === 'hub_start') return '192.168.1.20';
            if (cmd === 'ai_ask') return {tool: 'set_power', on: false};
            if (cmd === 'remote_send') {
              if (args.code.replace('-', '').toUpperCase() !== 'K7QM4XPA') throw 'Wrong pairing code. Check the code on the hub phone.';
              const message = {status: 'Connected to the hub phone.', play: args.command.effect?.looping ? 'Playing on the hub phone.' : 'Done on the hub phone.',
                off: 'Done on the hub phone.', stop: 'Stopping on the hub phone.'}[args.command.cmd];
              return {ok: true, message, lights};
            }
            if (cmd === 'scan_bluetooth') return [{kind:'sp668e', address:'hex', name:'Hexagon SP668E'}];
            return [];
          }},
          event: {listen: async (name, fn) => {
            if (name === 'hub-activity') window.hubActivity = fn;
          }}
        };
    """)
    share.goto(url)
    share.locator("#setup-tab").click()
    share.get_by_role("button", name="Share this phone").click()
    share.wait_for_function("calls.some(c => c.cmd === 'hub_start')")
    code = share.locator("#hub-code").inner_text()
    assert re.fullmatch(r"[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}", code), code
    assert share.locator("#hub-address").inner_text() == "192.168.1.20"
    assert share.locator("#mode-label").inner_text() == "Sharing as hub"
    share.get_by_role("button", name="Scan BLE").click()
    share.locator("#lights-tab").click()
    share.get_by_role("checkbox", name="Select Hexagon SP668E").check()
    assert share.evaluate("calls.filter(c => c.cmd === 'hub_set_devices').at(-1).args.devices.length") == 1
    share.evaluate("hubActivity({payload: {message: 'A paired phone sent effect…', playing: true}})")
    assert share.locator("#stop").is_enabled()
    share.evaluate("hubActivity({payload: {message: 'Effect finished.', playing: false}})")
    assert share.locator("#stop").is_disabled()
    share.reload()
    share.wait_for_function("calls.some(c => c.cmd === 'hub_start')")
    assert share.locator("#hub-code").inner_text() == code, "hub keeps its code across launches"

    share.locator("#setup-tab").click()
    share.locator("#hub-ip").fill("192.168.1.20")
    share.locator("#hub-code-input").fill("AAAA-AAAA")
    share.get_by_role("button", name="Join hub").click()
    assert "Wrong pairing code" in share.locator("#status.error").inner_text()
    assert share.locator("#join-form").is_visible()
    share.locator("#hub-code-input").fill("k7qm-4xpa")
    share.get_by_role("button", name="Join hub").click()
    share.wait_for_function("document.querySelector('#joined').hidden === false")
    assert share.evaluate("calls.some(c => c.cmd === 'hub_stop')"), "joining stops this phone's own hub"
    assert share.locator("#mode-label").inner_text() == "Joined hub"
    assert not share.locator("#join-form").is_visible()
    share.locator("#lights-tab").click()
    assert share.locator(".device.remote").count() == 2
    assert share.locator("#selected-count").inner_text() == "2 on hub"
    share.get_by_role("button", name="Apply color").click()
    assert share.evaluate("calls.at(-1).args.command.cmd") == "play"
    assert share.locator("#status").inner_text() == "Done on the hub phone."
    share.get_by_role("button", name="Power off").click()
    assert share.evaluate("calls.at(-1).args.command.cmd") == "off"
    share.get_by_role("button", name="Effects", exact=True).click()
    share.get_by_role("button", name="Play effect").click()
    assert share.locator("#status").inner_text() == "Playing on the hub phone."
    share.get_by_role("button", name="Stop playback").click()
    assert share.evaluate("calls.at(-1).args.command.cmd") == "stop"
    share.locator("#settings-tab").click()
    share.select_option("#ai-engine", "lan")
    share.locator("#ai-server").fill("192.168.1.30")
    share.locator("#ask-tab").click()
    share.locator("#ask-prompt").fill("Power off the shop lights")
    share.locator("#ask-prompt").press("Enter")
    share.wait_for_function("calls.at(-1).cmd === 'remote_send' && calls.at(-2).cmd === 'ai_ask'")
    assert share.evaluate("calls.at(-1).args.command.cmd") == "off"

    share.reload()
    share.wait_for_function("calls.some(c => c.cmd === 'remote_send')")
    assert share.locator("#mode-label").inner_text() == "Joined hub", "pairing is remembered"
    assert not share.evaluate("calls.some(c => c.cmd === 'hub_start')"), "a joined phone doesn't also start a hub"
    share.locator("#setup-tab").click()
    share.get_by_role("button", name="Leave hub").click()
    assert share.locator("#join-form").is_visible()
    assert share.evaluate("localStorage.getItem('huehaze.join')") is None
    assert share.locator("#mode-label").inner_text() == "Local control"
    # Pattern maker, weather vibe and music sync.
    studio = browser.new_page(viewport={"width": 390, "height": 844}, color_scheme="dark")
    studio.on("pageerror", lambda error: errors.append(str(error)))
    studio.add_init_script(r"""
        window.calls = [];
        window.__TAURI__ = {
          core: {invoke: async (cmd, args) => {
            window.calls.push({cmd, args});
            if (cmd === 'play_live') return new Promise(resolve => {window.finishLive = resolve});
            if (cmd === 'stop') { window.finishLive?.(); return true; }
          }},
          event: {listen: async () => {}}
        };
    """)
    studio.goto(url)
    studio.locator("#effects-tab").click()
    kinds = studio.evaluate("Object.keys(Patterns.kinds)")
    assert set(kinds) == {"vibe", "rainbow", "breathe", "strobe", "candle", "tempo", "sunrise"}, kinds
    for kind in kinds:
        studio.select_option("#pattern-kind", kind)
        visible = studio.evaluate("[...document.querySelectorAll('.maker .param')].filter(e => !e.hidden).map(e => e.dataset.for)")
        assert all(kind in v.split() for v in visible), (kind, visible)
        studio.locator("#make-pattern").click()
        effect = studio.evaluate("getEffect()")  # throws if the engine's limits are broken
        assert 1 <= len(effect["frames"]) <= 64, kind
        assert effect["looping"] == (kind != "sunrise"), kind
    studio.select_option("#pattern-kind", "tempo")
    studio.fill("#pattern-bpm", "180")
    studio.locator("#make-pattern").click()
    assert studio.evaluate("getEffect().frames.every(f => f.duration_ms >= 200)"), "fast tempos play half-time"
    assert studio.locator("#effect-name").input_value() == "Beat 180 BPM"
    studio.fill("#pattern-bpm", "500")
    studio.locator("#make-pattern").click()
    assert "40 to 240 BPM" in studio.locator("#status").inner_text()
    # Generators stay inside the engine's limits at the slider ends.
    assert studio.evaluate("""[0.2, 10].every(step => Object.keys(Patterns.kinds).every(k =>
        Patterns.build(k, {palette:'party', color:'#ff9a3d', step, bpm:240, minutes:30}).frames.every(f =>
        f.duration_ms >= 200 && f.duration_ms <= 60000)))""")
    assert studio.evaluate("Patterns.build('sunrise', {minutes:30}).frames.length") <= 64

    studio.route("**/geocoding-api.open-meteo.com/**", lambda route: route.fulfill(json={"results": [] if "Nowhere" in route.request.url else [{"name": "Denver", "admin1": "Colorado", "latitude": 39.7, "longitude": -105}]}))
    studio.route("**/api.open-meteo.com/**", lambda route: route.fulfill(json={"current": {"weather_code": 95, "temperature_2m": 31.2, "is_day": 1, "wind_speed_10m": 20}}))
    studio.fill("#weather-place", "Nowhere")
    studio.get_by_role("button", name="Use current weather").click()
    studio.wait_for_function("document.querySelector('#status').textContent.includes('No place')")
    studio.fill("#weather-place", "Denver")
    studio.get_by_role("button", name="Use current weather").click()
    studio.wait_for_function("document.querySelector('#status').textContent.includes('Thunderstorm, 31°C in Denver, Colorado')")
    assert studio.evaluate("getEffect().frames.some(f => f.color.r === 255 && f.color.g === 255 && f.color.b === 255)"), "storms flash white"
    assert studio.evaluate("JSON.parse(localStorage.getItem('huehaze.weather.place'))") == "Denver"
    assert studio.evaluate("Patterns.weather({code:0, temp:15, isDay:false, wind:0}).label") == "Clear"
    assert studio.evaluate("[0,2,45,61,81,73,96].map(Patterns.weatherGroup).join()") == "clear,cloudy,fog,rain,rain,snow,storm"

    assert studio.locator("#music-toggle").is_disabled(), "music sync needs a selected light"
    studio.locator("#setup-tab").click()
    studio.fill("#ip", "192.168.1.10")
    studio.locator("#manual-form button").click()
    studio.locator("#effects-tab").click()
    studio.evaluate("""() => {
      const audio = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      window.NativeAudioContext = window.AudioContext;
      window.AudioContext = class { constructor() { throw Error('Audio setup failed'); } };
      navigator.mediaDevices.getUserMedia = async (...args) => window.failedStream = await audio(...args);
    }""")
    studio.locator("#music-toggle").click()
    studio.wait_for_function("document.querySelector('#status').textContent.includes('Audio setup failed')")
    assert studio.evaluate("failedStream.getTracks().every(track => track.readyState === 'ended')")
    studio.evaluate("() => { window.AudioContext = window.NativeAudioContext; }")
    studio.locator("#music-toggle").click()
    studio.wait_for_function("calls.some(c => c.cmd === 'play_live') && calls.some(c => c.cmd === 'live_color')")
    live = studio.evaluate("calls.find(c => c.cmd === 'play_live').args")
    assert live["devices"][0]["ip"] == "192.168.1.10" and live["brightness"] == 70
    assert studio.locator("#music-toggle").inner_text() == "Stop music sync"
    studio.locator("#music-toggle").click()
    studio.wait_for_function("document.querySelector('#music-toggle').textContent === 'Start music sync'")
    assert studio.evaluate("calls.some(c => c.cmd === 'stop')")
    assert "Music sync stopped" in studio.locator("#status").inner_text()

    assistant = browser.new_page(viewport={"width": 320, "height": 760}, color_scheme="light")
    assistant.on("pageerror", lambda error: errors.append(str(error)))
    assistant.add_init_script(r"""
        window.calls = [];
        window.__TAURI__ = {
          core: {invoke: async (cmd, args) => {
            window.calls.push({cmd, args});
            if (cmd === "ai_ping") return "Connected. " + args.model + " is ready.";
            if (cmd === "ai_local_ready") return false;
            if (cmd === "ai_download_model" && window.failDownload) throw "Gemma download stopped";
            if (cmd === "ai_download_model" || cmd === "ai_remove_model") return;
            if (cmd === "ai_ask_local") return {tool: "set_power", on: false};
            if (cmd === "remote_send") return {message: "Connected to the hub phone.", lights: ["Strip"]};
            if (cmd === "ai_ask") {
              if (window.aiError) throw "Can't reach Ollama";
              if (window.deferAsk) return new Promise(resolve => {window.finishAsk = resolve});
              return window.action;
            }
            if ((cmd === "play_effect" && args.effect.looping) || cmd === "play_live")
              return new Promise(resolve => {window.finishEffect = resolve});
            if (cmd === "stop") { window.finishEffect?.(); return true; }
            return [];
          }},
          event: {listen: async () => {}}
        };
    """)
    assistant.goto(url)
    assistant.locator("#ask-tab").click()
    assistant.get_by_role("button", name="Aurora", exact=True).click()
    assert assistant.locator("#ask-prompt").input_value() == "Aurora"
    assistant.locator("#ask-prompt").press("Enter")
    assert "Ollama server address in Settings" in assistant.locator("#status.error").inner_text()
    assert not assistant.evaluate("calls.some(c => c.cmd === 'ai_ask')")
    assert assistant.get_by_role("heading", name="Ask HuzeAI").is_visible()
    assistant.get_by_role("button", name="HuzeAI settings").click()
    assert assistant.get_by_role("heading", name="HuzeAI", exact=True).is_visible()
    assistant.evaluate("window.failDownload = true")
    assistant.locator("#model-download").click()
    assert "Gemma download stopped" in assistant.locator("#status.error").inner_text()
    assert not assistant.locator("#model-progress").is_visible()
    assistant.evaluate("window.failDownload = false")
    assistant.locator("#model-download").click()
    assert "ready" in assistant.locator("#model-status").inner_text()
    assert assistant.locator("#ai-engine").input_value() == "lan"
    assistant.select_option("#ai-engine", "local")
    assistant.context.set_offline(True)
    assistant.locator("#setup-tab").click()
    assistant.fill("#ip", "192.168.1.10")
    assistant.locator("#manual-form button").click()
    assistant.locator("#ask-tab").click()
    assistant.fill("#ask-prompt", "Turn the lights off")
    assistant.locator("#ask-prompt").press("Enter")
    assert assistant.evaluate("calls.at(-2).cmd === 'ai_ask_local' && calls.at(-1).cmd === 'power_off'")
    assert not assistant.evaluate("calls.some(c => c.cmd === 'ai_ask')")
    assistant.context.set_offline(False)
    assistant.locator("#settings-tab").click()
    assistant.once("dialog", lambda dialog: dialog.accept())
    assistant.locator("#model-remove").click()
    assert assistant.locator("#model-download").is_visible()
    assistant.select_option("#ai-engine", "lan")
    assistant.locator("#ask-tab").click()
    assistant.fill("#ask-prompt", "Aurora")
    assistant.locator("#ask-prompt").press("Enter")
    assert "address in Settings" in assistant.locator("#status.error").inner_text()
    assistant.locator("#settings-tab").click()
    assert assistant.locator("#ai-model").input_value() == "gemma4:e4b"
    assistant.fill("#ai-server", "192.168.1.30:11434")
    assistant.fill("#ai-model", "gemma4:e2b")
    assistant.get_by_role("button", name="Test connection").click()
    assert "Connected. gemma4:e2b is ready." in assistant.locator("#status").inner_text()
    assistant.locator("#default-brightness").press("Home")
    assistant.locator("#default-brightness").press("ArrowRight")
    assistant.reload()
    assistant.locator("#settings-tab").click()
    assert assistant.locator("#ai-server").input_value() == "192.168.1.30:11434"
    assert assistant.locator("#ai-model").input_value() == "gemma4:e2b"
    assert assistant.locator("#default-brightness-value").inner_text() == "2%"
    assert assistant.locator("#effect-brightness").input_value() == "2"

    def ask(prompt, action, wait=False):
        assistant.locator("#ask-tab").click()
        assistant.evaluate("(action) => window.action = action", action)
        assistant.fill("#ask-prompt", prompt)
        assistant.locator("#ask-prompt").press("Enter")
        if not wait:
            assistant.wait_for_function("!document.querySelector('#ask-send').disabled")

    scene = {"tool": "scene", "name": "AI Aurora", "effect": {"looping": True, "brightness": 43, "frames": [
        {"color": {"r": 10, "g": 80, "b": 255}, "duration_ms": 2400, "fade": True},
        {"color": {"r": 100, "g": 20, "b": 30}, "duration_ms": 200, "fade": False},
    ]}}
    ask("Aurora without lights", scene)
    assert "Select lights to play it" in assistant.locator("#status").inner_text()
    assert assistant.locator("#effects-tab").get_attribute("aria-pressed") == "true"
    assert not assistant.evaluate("calls.some(c => c.cmd === 'play_effect')")
    assistant.locator("#setup-tab").click()
    assistant.fill("#ip", "192.168.1.10")
    assistant.locator("#manual-form button").click()
    ask("Aurora in the shop", scene)
    assert assistant.locator("#effect-name").input_value() == "AI Aurora"
    assert assistant.locator("#frames .frame").count() == 2
    assert assistant.evaluate("calls.at(-1).args.effect") == scene["effect"]
    ask("Stop the scene", {"tool": "stop"})
    assert "Playback stopped" in assistant.locator("#status").inner_text()
    ask("Restart the scene", scene)
    ask("Set warm orange", {"tool": "set_color", "color": {"r": 255, "g": 135, "b": 48}, "brightness": 60})
    assert assistant.evaluate("calls.at(-2).cmd") == "stop", "replacement stops the previous playback"
    assert assistant.locator("#hex-value").text_content() == "#FF8730"
    assert assistant.evaluate("calls.at(-1).args.effect.frames[0].duration_ms") == 200
    ask("Turn on", {"tool": "set_power", "on": True})
    assert assistant.evaluate("calls.at(-1).args.effect.brightness") == 60
    ask("Turn off", {"tool": "set_power", "on": False})
    assert assistant.evaluate("calls.at(-1).cmd") == "power_off"
    ask("Sync to music", {"tool": "music_sync", "start": True, "palette": "party"})
    assistant.wait_for_function("calls.some(c => c.cmd === 'play_live')")
    assert assistant.locator("#music-palette").input_value() == "party"
    ask("Stop music sync", {"tool": "music_sync", "start": False, "palette": "party"})
    assistant.wait_for_function("document.querySelector('#music-toggle').textContent === 'Start music sync'")
    assert assistant.locator("#ask-history button").count() == 5
    assistant.evaluate("window.aiError = true")
    ask("A request that fails", scene)
    assert "Can't reach Ollama" in assistant.locator("#status.error").inner_text()
    assistant.evaluate("window.aiError = false; window.deferAsk = true")
    ask("Stale result", scene, wait=True)
    assistant.wait_for_function("!!window.finishAsk")
    assistant.locator("#lights-tab").click()
    assistant.get_by_role("button", name="Power off", exact=True).click()
    assistant.evaluate("() => window.finishAsk(window.action)")
    assistant.wait_for_function("document.querySelector('#status').textContent.includes('controls changed')")
    assert assistant.evaluate("calls.at(-1).cmd") == "power_off"
    assistant.evaluate("""localStorage.setItem("unrelated", "keep");
        localStorage.setItem("huehaze.join", '{"host":"192.168.1.20","code":"K7QM4XPA"}')""")
    assistant.reload()
    assistant.locator("#ask-tab").click()
    assert assistant.locator("#ask-history button").first.inner_text() == "Stale result"
    assistant.locator("#settings-tab").click()
    assistant.once("dialog", lambda dialog: dialog.dismiss())
    assistant.locator("#clear-data").click()
    assert assistant.locator("#ai-server").input_value() == "192.168.1.30:11434"
    assistant.once("dialog", lambda dialog: dialog.accept())
    assistant.locator("#clear-data").click()
    assert assistant.locator("#ai-server").input_value() == ""
    assert assistant.locator("#default-brightness-value").inner_text() == "70%"
    assert assistant.evaluate("localStorage.getItem('huehaze.join')") is None
    assert assistant.evaluate("localStorage.getItem('unrelated')") == "keep"
    assert assistant.locator("#ask-history button").count() == 0
    assert not errors, errors
    browser.close()
    print("UI smoke + mocked mobile bridge: passed")
