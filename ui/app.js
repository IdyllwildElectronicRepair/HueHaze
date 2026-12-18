"use strict";

const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
const demo = !invoke;
const defaultFrames = [
  {color:"#ad8dff", seconds:2, fade:true},
  {color:"#66e0ff", seconds:2, fade:true},
  {color:"#64e3ad", seconds:2, fade:true}
];
const icons = {
  strip:'<svg viewBox="0 0 32 32" aria-hidden="true"><rect x="3" y="9" width="26" height="14" rx="5"/><path d="M9 16h1m5 0h1m5 0h1"/></svg>',
  hex:'<svg viewBox="0 0 32 32" aria-hidden="true"><path d="M16 3 28 10v12l-12 7L4 22V10Z"/><path d="m16 3 0 26M4 10l24 12M4 22l24-12"/></svg>'
};
const devices = new Map(), selected = new Set();
let busy = false, playing = false, stopRequested = false, music = null;
let activePlayback, controlRevision = 0, aiPending = false, modelReady = false;
const defaultModel = "gemma4:e4b";
const savedEffectsKey = "rustysync.effects.v1";
// Shared control: this phone is a hub, or it has joined one (remembered across launches).
const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
function remember(key, value) {
  try { value == null ? localStorage.removeItem(key) : localStorage.setItem(key, JSON.stringify(value)); } catch {}
}
function recall(key) { try { return JSON.parse(localStorage.getItem(key)); } catch { return null; } }
function newCode() {
  // 256 is a multiple of 32, so every character is equally likely.
  return Array.from(crypto.getRandomValues(new Uint8Array(8)), n => CODE_ALPHABET[n % 32]).join("");
}
let hubCode = recall("huehaze.hub.code");
if (typeof hubCode !== "string" || hubCode.length !== 8) hubCode = newCode();
let hubOn = false, hubAddress = null, lastHubKey = "", remotePlaying = false, hubLights = [];
let joined = recall("huehaze.join");
if (!joined || typeof joined.host !== "string" || typeof joined.code !== "string") joined = null;
const controls = ["pattern-kind","pattern-palette","pattern-color","pattern-step","pattern-bpm","tap-tempo","pattern-minutes","make-pattern","music-palette","music-sensitivity","weather-place","hub-toggle","hub-new-code","scan-wifi","scan-ble","diagnose","apply","off","play","save","add-frame","quick-color","brightness","effect-name","effect-brightness","loop"];
function readSaved() {
  try {
    const data = recall(savedEffectsKey);
    return Array.isArray(data) ? data.filter(item =>
      item && typeof item.name === "string" && [...item.name].length <= 40 && validEffect(item.effect)
    ).slice(0,30) : [];
  } catch { return []; }
}
let presets = readSaved();

function report(message, error = false) {
  $("status").textContent = message;
  $("status").classList.toggle("error", error);
}
function deviceId(d) { return d.address ? "ble:" + d.address : d.kind + ":" + d.ip; }
function transport(d) {
  if (d.kind === "sp668e") return "SP668E · Bluetooth · experimental";
  if (d.kind === "banlanx") return "BanLanX · Bluetooth";
  return (d.kind === "govee" ? "Govee" : "WLED") + " · Wi-Fi";
}
function conflictingIP(ip, kind) {
  return ip && [...devices.values()].some(d => d.ip === ip && d.kind !== kind);
}
function addDevices(list, autoSelect = false) {
  let accepted = 0;
  for (const d of list) {
    const id = deviceId(d);
    if (!devices.has(id) && devices.size >= 64) continue;
    if (conflictingIP(d.ip, d.kind)) continue;
    if (devices.has(id) && devices.get(id).kind !== d.kind) selected.delete(id);
    devices.set(id, d);
    accepted++;
    if (autoSelect && selected.size < 12) selected.add(id);
  }
  renderDevices();
  return accepted;
}
function renderDevices() {
  const list = $("devices");
  list.replaceChildren();
  if (joined) {
    if (!hubLights.length) {
      const empty = document.createElement("p");
      empty.className = "empty"; empty.textContent = "The hub phone has no lights selected.";
      list.append(empty);
    }
    for (const name of hubLights) {
      const row = document.createElement("div"); row.className = "device remote";
      const icon = document.createElement("span"); icon.className = "device-icon"; icon.innerHTML = icons.strip;
      const text = document.createElement("span");
      const title = document.createElement("strong"); title.textContent = name;
      const sub = document.createElement("small"); sub.textContent = "Selected on the hub phone";
      text.append(title, sub); row.append(icon, text); list.append(row);
    }
    updateControls();
    return;
  }
  if (!devices.size) {
    const empty = document.createElement("p");
    empty.className = "empty"; empty.textContent = "Open Setup to scan or add a light by IP.";
    list.append(empty);
  }
  for (const [id,d] of devices) {
    const row = document.createElement("label"); row.className = "device";
    const icon = document.createElement("span"); icon.className = "device-icon";
    icon.innerHTML = d.address ? icons.hex : icons.strip;
    const text = document.createElement("span");
    const name = document.createElement("strong"); name.textContent = d.name;
    const sub = document.createElement("small"); sub.textContent = transport(d) + (demo ? " · Demo" : "");
    text.append(name,sub);
    const check = document.createElement("input"); check.type = "checkbox";
    check.checked = selected.has(id);
    check.disabled = busy; check.setAttribute("aria-label","Select " + d.name);
    check.addEventListener("change",() => {
      if (check.checked && selected.size >= 12) {
        check.checked = false; report("Select at most 12 lights.",true); return;
      }
      if (check.checked) selected.add(id); else selected.delete(id);
      updateControls();
    });
    row.append(icon,text,check); list.append(row);
  }
  updateControls();
}
function targets() { return Array.from(selected, id => devices.get(id)); }
function updateControls() {
  const count = joined ? hubLights.length : selected.size;
  $("selected-count").textContent = joined ? count + " on hub" : count + " selected";
  $("summary").textContent = count
    ? count + (count === 1 ? " light" : " lights") + (joined ? " via the hub phone" : " selected" + (demo ? " · preview" : " · ready to send"))
    : "Select your lights to get started.";
  if (hubOn) {
    const key = [...selected].join("|");
    if (key !== lastHubKey) {
      lastHubKey = key;
      invoke("hub_set_devices", {devices: targets()}).catch(e => report(String(e), true));
    }
  }
  for (const id of controls) $(id).disabled = busy;
  document.querySelectorAll(".frame input,.frame select,.frame button,.device input,.swatches button,#manual-form input,#manual-form select,#manual-form button,.saved button").forEach(el => el.disabled=busy);
  const frames = $("frames").children;
  if (frames.length === 1) frames[0].querySelector(".remove").disabled = true;
  $("add-frame").disabled = busy || frames.length >= 64;
  $("diagnose").disabled = busy || demo || !targets().some(d => d.kind !== "wled");
  document.querySelector(".hero").classList.toggle("playing", playing);
  $("stop").disabled = joined ? busy : !(playing || remotePlaying) || stopRequested;
  for (const id of ["apply","off","play"]) $(id).disabled = busy || !count || demo;
  for (const id of ["hub-toggle","hub-new-code"]) $(id).disabled = busy || demo;
  document.querySelectorAll("#join-form input,#join-form button,#leave-hub").forEach(el => el.disabled = busy || demo);
  // A joined phone uses the hub's lights, so it doesn't find or add its own.
  $("weather-form").querySelector("button").disabled = busy;
  // Music sync needs the lights' connections, so it runs on the phone that holds them.
  $("music-toggle").disabled = music ? stopRequested : busy || demo || !!joined || !selected.size;
  $("music-toggle").textContent = music ? "Stop music sync" : "Start music sync";
  $("music-toggle").className = (music ? "stop" : "primary") + " full";
  for (const id of ["scan-wifi","scan-ble"]) $(id).disabled = busy || demo || !!joined;
  $("manual-form").querySelector("button").disabled = busy || demo || !!joined;
  $("play").textContent = playing ? "Playing…" : "Play effect";
  $("ask-send").disabled = demo || aiPending || (busy && !playing);
  $("ai-test").disabled = demo || aiPending;
  $("model-download").disabled = demo || aiPending;
  $("model-remove").disabled = demo || aiPending;
  $("clear-data").disabled = busy || aiPending || remotePlaying;
}
async function operation(message, fn, isPlay = false) {
  if (busy) return;
  controlRevision++;
  busy = true; playing = isPlay; stopRequested = false; updateControls(); report(message);
  try {
    return await fn();
  } catch (e) {
    report(String(e),true);
  } finally {
    busy = false; playing = false; stopRequested = false; updateControls();
  }
}
async function scan(kind) {
  const button = $(kind === "wifi" ? "scan-wifi" : "scan-ble");
  const label = button.lastChild;
  const original = label.textContent; label.textContent = " Scanning…";
  await operation("Looking for " + (kind === "wifi" ? "Wi-Fi" : "Bluetooth") + " lights…",async () => {
    let found;
    try {
      found = await invoke(kind === "wifi" ? "scan_wifi" : "scan_bluetooth");
    } catch (error) {
      if (kind !== "wifi") throw error;
      $("ip").closest("details").open = true;
      throw new Error("Wi-Fi scan unavailable. Check Local Network permission or add the light by IP. " + String(error));
    }
    if (addDevices(found) < found.length) { report("Some lights were skipped. Check the 64-light limit and conflicting IP addresses.",true); return; }
    if (found.length) {
      selectTab("lights");
      report("Found " + found.length + " candidate(s). Select the lights you own.");
    } else if (kind === "wifi") {
      $("ip").closest("details").open = true;
      report("No Govee LAN replies. Check LAN Control and Local Network permission, then try the light’s local IP.", true);
    } else {
      report("No known Bluetooth lights found. Check Bluetooth permission and close BanLanX, then try again.", true);
    }
  });
  label.textContent = original;
}
$("scan-wifi").onclick = () => scan("wifi");
$("scan-ble").onclick = () => scan("bluetooth");
$("manual-form").onsubmit = event => {
  event.preventDefault();
  if (busy || demo) return;
  const ip = $("ip").value.trim(), parts = ip.split(".");
  if (parts.length !== 4 || parts.some(p => !/^(0|[1-9]\d{0,2})$/.test(p) || Number(p)>255)) {
    report("Enter a valid private IPv4 address.",true); return;
  }
  const [a,b,,d] = parts.map(Number);
  if (!(a===10 || (a===172 && b>=16 && b<=31) || (a===192 && b===168) || (a===169 && b===254)) || d===255) {
    report("Only private or link-local IPv4 addresses are supported.",true); return;
  }
  const kind = $("brand").value;
  if (conflictingIP(ip, kind)) { report("This address is already registered with another light type.",true); return; }
  if (!addDevices([{kind,ip,name:(kind==="govee"?"Govee":"WLED")+" "+ip}],true)) {
    report("The light list is full (64 lights).",true); return;
  }
  $("ip").value = "";
  report(kind === "govee" ? "Govee light added. Use Check selected lights to verify its LAN connection." : "WLED light added. Find it in Lights.");
};
$("diagnose").onclick = () => operation("Checking selected lights…", async () => {
  const list = $("check-results");
  list.replaceChildren();
  const checks = await invoke("diagnose_lights", {devices: targets().filter(d => d.kind !== "wled")});
  for (const {name, ok, detail} of checks) {
    const result = document.createElement("li");
    result.classList.toggle("error", !ok);
    const label = document.createElement("strong");
    label.textContent = name;
    result.append(label, document.createTextNode(detail));
    list.append(result);
  }
  const failures = checks.filter(check => !check.ok).length;
  report(failures ? "Some lights need attention. See Connection check." : "Connection checks passed.", failures > 0);
});
function rgb(hex) {
  return {r:parseInt(hex.slice(1,3),16),g:parseInt(hex.slice(3,5),16),b:parseInt(hex.slice(5,7),16)};
}
function hex(color) { return "#" + [color.r,color.g,color.b].map(v=>v.toString(16).padStart(2,"0")).join(""); }
function setColor(value) {
  $("quick-color").value = value; $("hex-value").textContent = value.toUpperCase();
  document.documentElement.style.setProperty("--glow",value);
  document.querySelectorAll("[data-color]").forEach(button => button.setAttribute("aria-pressed",String(button.dataset.color===value)));
}
$("quick-color").oninput = e => setColor(e.target.value);
$("swatches").onclick = e => { const button=e.target.closest("button"); if (button && !busy) setColor(button.dataset.color); };
for (const id of ["brightness","effect-brightness"]) $(id).oninput = () => $(id+"-value").textContent = $(id).value+"%";
// Runs a light command here, or on the hub phone when this phone has joined one.
async function lights(cmd, args = {}) {
  if (!joined) { await invoke(cmd, args); return null; }
  const command = cmd === "play_effect" ? {cmd:"play", effect:args.effect} : cmd === "power_off" ? {cmd:"off"} : {cmd:"stop"};
  const reply = await invoke("remote_send", {host:joined.host, code:joined.code, command});
  hubLights = reply.lights; renderDevices();
  return reply.message;
}
function applyColor(color = rgb($("quick-color").value), brightness = Number($("brightness").value)) {
  return operation("Sending color…",async () => {
    const hub = await lights("play_effect",{devices:targets(),effect:{frames:[{color,duration_ms:200,fade:false}],looping:false,brightness}});
    report(hub || "Color commands sent. Check your lights.");
  });
}
function powerOff() {
  return operation("Sending power-off commands…",async () => {
    const hub = await lights("power_off",{devices:targets()});
    report(hub || "Power-off commands sent.");
  });
}
$("apply").onclick = () => applyColor();
$("off").onclick = powerOff;
function validEffect(effect) {
  return effect && typeof effect.looping==="boolean" && Number.isInteger(effect.brightness) && effect.brightness>=1 && effect.brightness<=100 &&
    Array.isArray(effect.frames) && effect.frames.length>=1 && effect.frames.length<=64 &&
    effect.frames.every(f => f && f.color && [f.color.r,f.color.g,f.color.b].every(v=>Number.isInteger(v)&&v>=0&&v<=255) &&
      Number.isInteger(f.duration_ms) && f.duration_ms>=200 && f.duration_ms<=60000 && typeof f.fade==="boolean");
}
function makeField(label,element) {
  const wrapper=document.createElement("label");
  const span=document.createElement("span"); span.textContent=label;
  wrapper.append(span,element); return wrapper;
}
function addFrame(frame) {
  const row=document.createElement("div"); row.className="frame";
  const color=document.createElement("input"); color.type="color"; color.value=frame.color;
  const seconds=document.createElement("input"); seconds.type="number"; seconds.min="0.2"; seconds.max="60"; seconds.step="0.2"; seconds.value=frame.seconds; seconds.inputMode="decimal";
  const fade=document.createElement("select");
  for(const [value,text] of [["fade","Fade"],["hold","Hold"]]) {
    const option=document.createElement("option"); option.value=value; option.textContent=text; fade.append(option);
  }
  fade.value=frame.fade?"fade":"hold";
  const remove=document.createElement("button"); remove.type="button"; remove.className="remove"; remove.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>'; remove.setAttribute("aria-label","Remove keyframe");
  remove.onclick=()=> { if($("frames").children.length>1&&!busy){row.remove(); renderTimeline(); updateControls();} };
  row.append(makeField("Color",color),makeField("Seconds",seconds),makeField("Transition",fade),remove);
  row.oninput=renderTimeline; row.onchange=renderTimeline; $("frames").append(row);
}
function frames() {
  return Array.from($("frames").children, row => ({
    color:rgb(row.querySelector("input[type=color]").value),
    duration_ms:Math.round(Number(row.querySelector("input[type=number]").value)*1000),
    fade:row.querySelector("select").value==="fade"
  }));
}
function renderTimeline() {
  const all=frames(); const total=all.reduce((sum,f)=>sum+f.duration_ms,0);
  $("total").textContent=Number.isFinite(total)?(total/1000).toFixed(1)+" s":"Invalid duration";
  const preview=$("timeline-preview"); preview.replaceChildren();
  all.forEach((f,i)=>{
    const span=document.createElement("span"); span.style.flexGrow=String(Math.max(1,f.duration_ms || 1));
    const next=all[i+1] || ($("loop").checked?all[0]:f);
    span.style.background=f.fade?"linear-gradient(90deg,"+hex(f.color)+","+hex(next.color)+")":hex(f.color);
    preview.append(span);
  });
}
function getEffect() {
  const effect={frames:frames(),looping:$("loop").checked,brightness:Number($("effect-brightness").value)};
  if(!validEffect(effect)) throw new Error("Use 1–64 keyframes, a duration of 0.2–60 seconds, and brightness 1–100%.");
  return effect;
}
function loadEffect(name,effect) {
  $("effect-name").value=name; $("frames").replaceChildren();
  for(const f of effect.frames) addFrame({color:hex(f.color),seconds:f.duration_ms/1000,fade:f.fade});
  $("loop").checked=effect.looping; $("effect-brightness").value=effect.brightness;
  $("effect-brightness-value").textContent=effect.brightness+"%";
  renderTimeline(); updateControls();
}
function savePresets(next) {
  try {
    localStorage.setItem(savedEffectsKey,JSON.stringify(next));
    presets=next; renderSaved(); return true;
  } catch { report("Couldn't save effects on this device.",true); return false; }
}
function renderSaved() {
  const list=$("saved"); list.replaceChildren();
  if(!presets.length) {const p=document.createElement("p");p.className="empty";p.textContent="No saved effects yet.";list.append(p);}
  for (const {name,effect} of presets) {
    const row=document.createElement("div"); row.className="saved-row";
    const load=document.createElement("button"); load.textContent=name;
    const remove=document.createElement("button"); remove.textContent="Delete"; remove.setAttribute("aria-label","Delete "+name);
    load.onclick=()=>{if(!busy){loadEffect(name,effect);report("Loaded "+name+".");}};
    remove.onclick=()=>{if(!busy&&savePresets(presets.filter(p=>p.name!==name)))report("Deleted "+name+".");};
    row.append(load,remove);list.append(row);
  }
  updateControls();
}
$("loop").onchange=renderTimeline;
$("add-frame").onclick=()=>{if(!busy&&$("frames").children.length<64){addFrame({color:"#ff8dc7",seconds:2,fade:true});renderTimeline();updateControls();}};
$("save").onclick=()=>{
  if(busy)return;
  try {
    const name=$("effect-name").value.trim(); if(!name)throw new Error("Enter an effect name.");
    const effect=getEffect();const next=presets.filter(p=>p.name!==name);
    if(next.length>=30)throw new Error("Delete an effect before saving more than 30.");
    if(savePresets([...next,{name,effect}])) report("Saved "+name+".");
  } catch(e){report(e.message,true);}
};
function playEffect(effect, message = "Preparing lights; timing starts after connections are ready…") {
  if (joined) {
    return operation("Sending the effect to the hub phone…", async () => {
      const message = await lights("play_effect", {effect});
      remotePlaying = message.startsWith("Playing");
      report(message);
    });
  }
  activePlayback = operation(message,async()=>{
    await invoke("play_effect",{devices:targets(),effect});
    report(stopRequested ? "Playback stopped. Last color remains on the lights." : "Effect finished.");
  },true);
  return activePlayback;
}
$("play").onclick=()=>{
  try { return playEffect(getEffect()); } catch(e) { report(e.message,true); }
};
async function stopPlayback() {
  if (joined) {
    operation("Stopping on the hub phone…", async () => { report(await lights("stop")); remotePlaying = false; });
    return;
  }
  if ((!playing && !remotePlaying) || stopRequested) return;
  stopRequested=true;updateControls();report("Stopping after pending commands…");
  try {
    const stopped = await invoke("stop");
    if (!stopped && playing) {
      stopRequested=false;updateControls();report("Playback is starting. Tap Stop again.");
    }
    return stopped;
  } catch(e){stopRequested=false;updateControls();report(String(e),true);}
}
$("stop").onclick = () => {
  controlRevision++;
  return stopPlayback();
};
document.addEventListener("visibilitychange", () => {
  if (document.hidden) controlRevision++;
  // iOS may close the hub's listening socket while suspended; reopen it on return.
  if (!document.hidden && hubOn && !busy) operation("Resuming sharing…", async () => { await startHub(); report("Sharing as hub."); });
  if (document.hidden && playing && !stopRequested) $("stop").click();
});
window.__TAURI__?.event?.listen("sync-frame",({payload})=>{
  if(playing && !stopRequested) {
    document.documentElement.style.setProperty("--glow",hex(payload.color));
    $("play").textContent = "Playing · " + (payload.elapsed_ms/1000).toFixed(1) + " s";
  }
}).catch(e=>report(String(e),true));
// Pattern maker: fills the timeline editor, so every pattern can be tweaked, saved and shared.
for (const select of document.querySelectorAll(".palette-select"))
  for (const [key, p] of Object.entries(Patterns.palettes)) select.add(new Option(p.name, key));
for (const [key, k] of Object.entries(Patterns.kinds)) $("pattern-kind").add(new Option(k.name, key));
function showParams() {
  const kind = $("pattern-kind").value;
  document.querySelectorAll(".maker .param").forEach(el => el.hidden = !el.dataset.for.split(" ").includes(kind));
}
$("pattern-kind").onchange = showParams;
$("pattern-color").oninput = e => $("pattern-color-value").textContent = e.target.value.toUpperCase();
$("pattern-step").oninput = e => $("pattern-step-value").textContent = Number(e.target.value).toFixed(1) + " s";
$("pattern-minutes").oninput = e => $("pattern-minutes-value").textContent = e.target.value + " min";
$("music-sensitivity").oninput = e => $("music-sensitivity-value").textContent = e.target.value;
let taps = [];
$("tap-tempo").onclick = () => {
  const now = performance.now();
  taps = [...taps.filter(t => now - t < 3000), now].slice(-5);
  if (taps.length > 1) $("pattern-bpm").value = Math.round(60000 * (taps.length - 1) / (now - taps[0]));
};
function loadPattern(name, built) {
  loadEffect(name, {frames: built.frames, looping: built.looping, brightness: Number($("effect-brightness").value)});
  document.querySelector(".studio").scrollIntoView({behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "start"});
}
$("make-pattern").onclick = () => {
  const kind = $("pattern-kind").value, bpm = Number($("pattern-bpm").value);
  if (kind === "tempo" && !(bpm >= 40 && bpm <= 240)) { report("Set a tempo from 40 to 240 BPM.", true); return; }
  const palette = $("pattern-palette").value;
  const built = Patterns.build(kind, {palette, color: $("pattern-color").value, step: Number($("pattern-step").value), bpm, minutes: Number($("pattern-minutes").value)});
  const name = (kind === "vibe" ? Patterns.palettes[palette].name : Patterns.kinds[kind].name.replace(" (tempo)", " " + bpm + " BPM"));
  loadPattern(name, built);
  report(name + " is in the timeline. Tap Play effect, or edit it and Save.");
};

// Weather vibe: one lookup by place name, then the pattern runs locally.
async function getJSON(url) {
  const abort = new AbortController(), timer = setTimeout(() => abort.abort(), 8000); // AbortSignal.timeout needs iOS 16
  try {
    const response = await fetch(url, {signal: abort.signal});
    if (!response.ok) throw new Error("Weather service error " + response.status);
    return await response.json();
  } finally {
    clearTimeout(timer);
  }
}
$("weather-form").onsubmit = event => {
  event.preventDefault();
  const place = $("weather-place").value.trim();
  operation("Looking up the weather…", async () => {
    let hit, now;
    try {
      hit = (await getJSON("https://geocoding-api.open-meteo.com/v1/search?count=1&language=en&format=json&name=" + encodeURIComponent(place))).results?.[0];
      if (hit) now = (await getJSON("https://api.open-meteo.com/v1/forecast?latitude=" + hit.latitude + "&longitude=" + hit.longitude + "&current=temperature_2m,weather_code,is_day,wind_speed_10m")).current;
    } catch (e) { throw new Error("Couldn't reach the weather service. Check the phone's internet connection."); }
    if (!hit) throw new Error("No place called “" + place + "”. Try a nearby city.");
    const w = {code: now?.weather_code, temp: now?.temperature_2m, isDay: now?.is_day === 1, wind: now?.wind_speed_10m};
    if (![w.code, w.temp, w.wind].every(Number.isFinite)) throw new Error("The weather service sent an unexpected reply.");
    remember("huehaze.weather.place", place);
    const built = Patterns.weather(w), where = [hit.name, hit.admin1 || hit.country].filter(Boolean).join(", ");
    loadPattern(built.label + " · " + where, built);
    report(built.label + ", " + Math.round(w.temp) + "°C in " + where + ". The pattern is in the timeline; tap Play effect.");
  });
};
$("weather-place").value = recall("huehaze.weather.place") || "";

// Music sync: bass energy from the microphone picks the beat (60–250 Hz, as in Symphony
// LED Studio); the native loop sends the latest color at the shared 5 Hz pace.
async function startMusic(onColor) {
  if (!navigator.mediaDevices?.getUserMedia) throw new Error("This phone can't share its microphone with HueHaze. Try the Beat (tempo) pattern instead.");
  let stream;
  try { stream = await navigator.mediaDevices.getUserMedia({audio: {echoCancellation: false, noiseSuppression: false, autoGainControl: false}}); }
  catch (e) { throw new Error("Microphone access was blocked. Allow it for HueHaze in the phone's Settings, then try again."); }
  music = {stream, ctx: null, frame: 0};
  const ctx = music.ctx = new AudioContext();
  const analyser = ctx.createAnalyser();
  await ctx.resume(); // iOS creates the context suspended after the permission prompt
  analyser.fftSize = 1024; analyser.smoothingTimeConstant = 0.2;
  ctx.createMediaStreamSource(stream).connect(analyser);
  const bins = new Uint8Array(analyser.frequencyBinCount), hz = ctx.sampleRate / analyser.fftSize;
  const lo = Math.max(1, Math.floor(60 / hz)), hi = Math.ceil(250 / hz);
  const colors = Patterns.palettes[$("music-palette").value].colors.map(Patterns.toRgb);
  let average = 0, index = 0, lastBeat = 0, lastSend = 0;
  const tick = now => {
    analyser.getByteFrequencyData(bins);
    let energy = 0;
    for (let i = lo; i <= hi; i++) energy += bins[i];
    energy /= (hi - lo + 1) * 255;
    average = average * 0.95 + energy * 0.05;
    const threshold = 1.5 - Number($("music-sensitivity").value) * 0.05;
    if (energy > 0.12 && energy > average * threshold && now - lastBeat > 250) { index = (index + 1) % colors.length; lastBeat = now; }
    const level = Math.min(1, energy * 1.6);
    $("music-level").style.width = Math.round(level * 100) + "%";
    if (now - lastSend >= 100) { lastSend = now; onColor(Patterns.scale(colors[index], 0.25 + 0.75 * level)); }
    music.frame = requestAnimationFrame(tick);
  };
  music.frame = requestAnimationFrame(tick);
  return colors[0];
}
function stopMusic() {
  if (!music) return;
  cancelAnimationFrame(music.frame);
  music.stream.getTracks().forEach(t => t.stop());
  music.ctx?.close().catch(() => {});
  music = null; $("music-level").style.width = "0%";
}
function playMusic() {
  activePlayback = operation("Starting music sync…", async () => {
    try {
      const first = await startMusic(color => invoke("live_color", {color}).catch(() => {}));
      updateControls(); report("Listening. Colors change on the beat.");
      await invoke("play_live", {devices: targets(), brightness: Number($("effect-brightness").value), color: first});
      report(stopRequested ? "Music sync stopped. Last color remains on the lights." : "Music sync ended.");
    } finally { stopMusic(); }
  }, true);
  return activePlayback;
}
$("music-toggle").onclick = () => {
  if (music) return $("stop").click();
  return playMusic();
};
showParams();

const panels = ["lights", "effects", "ask", "setup", "settings"];
function selectTab(name, focus = false) {
  document.querySelector(".tabs").dataset.view = name;
  for (const id of panels) {
    $(id).hidden = id !== name;
    $(id + "-tab").setAttribute("aria-pressed", String(id === name));
  }
  const workbench = document.querySelector(".workbench");
  if (workbench.getBoundingClientRect().top < 0) workbench.scrollIntoView();
  if (focus) $(name + "-tab").focus({preventScroll:true});
}
for (const id of panels) $(id + "-tab").onclick = () => selectTab(id);
$("open-setup").onclick = () => selectTab("setup", true);
$("open-ai-settings").onclick = () => selectTab("settings", true);
function renderShare() {
  $("hub-details").hidden = !hubOn;
  $("hub-address").textContent = hubAddress || "Check Wi-Fi settings";
  $("hub-code").textContent = hubCode.slice(0,4) + "-" + hubCode.slice(4);
  $("hub-toggle").textContent = hubOn ? "Stop sharing" : "Share this phone";
  $("hub-toggle").className = hubOn ? "secondary" : "primary";
  $("join-form").hidden = !!joined;
  $("joined").hidden = !joined;
  if (joined) $("joined-host").textContent = joined.host;
  $("share-state").hidden = !(hubOn || joined);
  $("share-state").textContent = hubOn ? "Hub" : "Joined";
  if (!demo) $("mode-label").textContent = hubOn ? "Sharing as hub" : joined ? "Joined hub" : "Local control";
}
async function startHub() {
  hubAddress = await invoke("hub_start", {code:hubCode, devices:targets()});
  hubOn = true; lastHubKey = [...selected].join("|");
  remember("huehaze.hub.code", hubCode);
  remember("huehaze.hub.on", true); renderShare();
}
async function stopHub() {
  await invoke("hub_stop");
  hubOn = false; remotePlaying = false; remember("huehaze.hub.on", null); renderShare();
}
function leaveHub() {
  joined = null; hubLights = []; remotePlaying = false;
  remember("huehaze.join", null); renderShare(); renderDevices();
}
$("hub-toggle").onclick = () => operation(hubOn ? "Stopping sharing…" : "Starting the hub…", async () => {
  if (hubOn) { await stopHub(); report("Sharing stopped. Paired phones can no longer control these lights."); return; }
  if (joined) leaveHub();
  await startHub();
  report("Sharing. On the other phone, open Setup › Join a hub and enter this address and code.");
});
$("hub-new-code").onclick = () => operation("Making a new pairing code…", async () => {
  hubCode = newCode(); remember("huehaze.hub.code", hubCode);
  if (hubOn) await startHub();
  renderShare();
  report("New pairing code. Paired phones need to join again with it.");
});
$("join-form").onsubmit = event => {
  event.preventDefault();
  if (busy || demo) return;
  const host = $("hub-ip").value.trim(), code = $("hub-code-input").value;
  operation("Connecting to the hub phone…", async () => {
    const reply = await invoke("remote_send", {host, code, command:{cmd:"status"}});
    if (hubOn) await stopHub();
    joined = {host, code}; remember("huehaze.join", joined);
    hubLights = reply.lights; $("hub-code-input").value = "";
    renderShare(); renderDevices();
    report("Joined the hub phone. Your taps now control its lights.");
  });
};
$("leave-hub").onclick = () => { if (!busy) { leaveHub(); report("Left the hub. This phone controls its own lights again."); } };
window.__TAURI__?.event?.listen("hub-activity", ({payload}) => {
  remotePlaying = payload.playing; if (!payload.playing && !playing) stopRequested = false; report(payload.message); updateControls();
}).catch(e => report(String(e), true));

function aiSettings() {
  return {server:$("ai-server").value.trim(), model:$("ai-model").value.trim() || defaultModel};
}
for (const field of ["server", "model"]) {
  const input = $("ai-" + field);
  const saved = recall("huehaze.ai." + field);
  if (typeof saved === "string") input.value = saved;
  input.oninput = () => {
    controlRevision++;
    remember("huehaze.ai." + field, input.value.trim());
  };
}
const engine = $("ai-engine");
const storedEngine = recall("huehaze.ai.engine");
engine.value = storedEngine === "local" ? "local" : "lan";
function renderAiMode() {
  const local = engine.value === "local";
  $("ai-form").hidden = local;
  $("ask-privacy").textContent = local
    ? "Gemma runs on this phone after a one-time download."
    : "Prompts go to your Ollama server over the private network.";
  $("model-status").textContent = modelReady
    ? "Gemma 4 E4B is ready to use offline."
    : "Download Gemma 4 E4B to use Ask without the server.";
  $("model-download").hidden = modelReady;
  $("model-remove").hidden = !modelReady;
}
engine.onchange = () => {
  controlRevision++;
  remember("huehaze.ai.engine", engine.value);
  renderAiMode();
};
renderAiMode();
if (!demo) invoke("ai_local_ready").then(ready => {
  modelReady = ready === true;
  renderAiMode();
}).catch(error => report(String(error), true));
function setDefaultBrightness(value) {
  for (const id of ["brightness", "effect-brightness", "default-brightness"]) {
    $(id).value = value;
    $(id + "-value").textContent = value + "%";
  }
}
const savedBrightness = recall("huehaze.default-brightness");
if (Number.isInteger(savedBrightness) && savedBrightness >= 1 && savedBrightness <= 100) {
  setDefaultBrightness(savedBrightness);
}
$("default-brightness").oninput = () => {
  const value = Number($("default-brightness").value);
  setDefaultBrightness(value);
  remember("huehaze.default-brightness", value);
};

let promptHistory = recall("huehaze.ai.history");
promptHistory = Array.isArray(promptHistory) ? promptHistory.filter(p => typeof p === "string" && p.length > 0).slice(0,5) : [];
function renderPromptHistory() {
  const recent = $("ask-history");
  recent.replaceChildren();
  for (const prompt of promptHistory) {
    const button = document.createElement("button");
    button.type = "button"; button.className = "secondary"; button.textContent = prompt;
    recent.append(button);
  }
  $("ask-recent").hidden = !promptHistory.length;
}
for (const id of ["ask-ideas", "ask-history"]) $(id).onclick = event => {
  const button = event.target.closest("button");
  if (!button) return;
  $("ask-prompt").value = button.textContent;
  $("ask-prompt").focus();
};
renderPromptHistory();

async function aiTask(message, run) {
  if (demo || aiPending) return;
  aiPending = true; updateControls(); report(message);
  try {
    await run();
  } catch (error) {
    report(error?.message || String(error), true);
  } finally {
    aiPending = false; updateControls();
  }
}
$("ai-form").onsubmit = event => {
  event.preventDefault();
  const settings = aiSettings();
  if (!settings.server) { report("Enter the Ollama server address first.", true); return; }
  return aiTask("Testing connection to " + settings.server + "…", async () => {
    const result = await invoke("ai_ping", settings);
    const current = aiSettings();
    report(current.server === settings.server && current.model === settings.model
      ? result : "The AI settings changed. Test the connection again.");
  });
};
$("model-download").onclick = () => aiTask("Downloading Gemma. Keep HueHaze open.", async () => {
  const bar = $("model-progress");
  bar.value = 0; bar.hidden = false;
  try {
    await invoke("ai_download_model");
    modelReady = true;
    renderAiMode();
    report("Gemma is ready. Choose On this phone to use Ask offline.");
  } finally {
    bar.hidden = true;
  }
});
$("model-remove").onclick = () => {
  if (!confirm("Remove the Gemma download from this phone?")) return;
  return aiTask("Removing Gemma…", async () => {
    await invoke("ai_remove_model");
    modelReady = false;
    renderAiMode();
    report("Gemma removed.");
  });
};
window.__TAURI__?.event?.listen("model-progress", ({payload}) => {
  $("model-progress").value = payload;
}).catch(error => report(String(error), true));

$("ask-form").onsubmit = event => {
  event.preventDefault();
  if (busy && !playing) return;
  const prompt = $("ask-prompt").value.trim();
  if (!prompt || [...prompt].length > 500) {
    report("Enter a lighting prompt of 1–500 characters.", true); return;
  }
  const local = engine.value === "local";
  const settings = aiSettings();
  if (local && !modelReady) { report("Download Gemma in Settings to use Ask on this phone.", true); return; }
  if (!local && !settings.server) { report("Enter the Ollama server address in Settings first.", true); return; }
  return aiTask(local ? "Running Gemma on this phone…" : "Asking " + settings.server + "…", async () => {
    const revision = controlRevision;
    const lightsAtSubmit = JSON.stringify([joined?.host, ...selected, ...hubLights]);
    promptHistory = [prompt, ...promptHistory.filter(p => p !== prompt)].slice(0,5);
    remember("huehaze.ai.history", promptHistory); renderPromptHistory();
    const action = local ? await invoke("ai_ask_local", {prompt}) : await invoke("ai_ask", {...settings, prompt});
    if (document.hidden || revision !== controlRevision ||
        lightsAtSubmit !== JSON.stringify([joined?.host, ...selected, ...hubLights])) {
      report("The controls changed while HuzeAI was working. Send the prompt again.", true); return;
    }
    report("Checking the design…");
    if (action.tool === "stop" || (action.tool === "music_sync" && !action.start)) {
      if ((action.tool === "stop" && !$("stop").disabled) || music) await stopPlayback();
      else report(action.tool === "stop" ? "Nothing is playing." : "Music sync is off.");
      return;
    }
    if (action.tool === "music_sync" && joined) {
      report("Start music sync on the hub phone that controls the lights.", true); return;
    }
    const hasLights = joined ? hubLights.length : selected.size;
    if (action.tool !== "scene" && !hasLights) {
      report("Select a light before sending a command.", true); return;
    }
    if (playing) {
      const finished = activePlayback;
      if (!(await stopPlayback())) return;
      await finished;
      if (document.hidden || revision !== controlRevision) return;
    }
    $("ask-prompt").value = "";
    switch (action.tool) {
      case "scene":
        loadEffect(action.name, action.effect);
        selectTab("effects", true);
        if (hasLights) playEffect(action.effect, "Scene is in the timeline. Preparing lights…");
        else report("Scene added. Select lights to play it.");
        break;
      case "set_color":
        setColor(hex(action.color));
        $("brightness").value = action.brightness;
        $("brightness").oninput();
        applyColor(action.color, action.brightness);
        break;
      case "set_power":
        if (action.on) applyColor(); else powerOff();
        break;
      case "music_sync":
        $("music-palette").value = action.palette;
        selectTab("effects", true);
        playMusic();
        break;
      default:
        report("HueHaze did not recognize that action.", true);
    }
  });
};

$("clear-data").onclick = () => {
  if (!confirm("Clear saved effects, pairing, prompts, and preferences on this phone?")) return;
  return operation("Clearing saved data…", async () => {
    if (hubOn) await stopHub();
    for (const key of [
      savedEffectsKey, "huehaze.hub.code", "huehaze.hub.on", "huehaze.join",
      "huehaze.weather.place", "huehaze.ai.server", "huehaze.ai.model", "huehaze.ai.engine",
      "huehaze.ai.history", "huehaze.default-brightness",
    ]) localStorage.removeItem(key);
    hubCode = newCode();
    leaveHub();
    presets = []; renderSaved();
    promptHistory = []; renderPromptHistory();
    for (const id of ["ai-server", "ask-prompt", "weather-place"]) $(id).value = "";
    $("ai-model").value = defaultModel;
    engine.value = "lan";
    renderAiMode();
    setDefaultBrightness(70);
    report("Saved data cleared on this phone.");
  });
};

selectTab("lights");
defaultFrames.forEach(addFrame); renderTimeline(); renderSaved(); setColor($("quick-color").value);
if(demo){
  $("mode-label").textContent="UI preview";
  addDevices([{kind:"govee",ip:"192.168.1.10",name:"Govee H6176"},{kind:"sp668e",address:"demo-hex",name:"Hexagon SP668E"}],true);
  report("Preview with demo lights. Open the mobile app to control your lights.");
}else{
  renderDevices();
  if (joined) {
    invoke("remote_send", {host:joined.host, code:joined.code, command:{cmd:"status"}})
      .then(reply => { hubLights = reply.lights; renderDevices(); report("Joined the hub phone at " + joined.host + "."); })
      .catch(e => report("Hub phone not reachable: " + String(e), true));
  } else if (recall("huehaze.hub.on")) {
    operation("Resuming sharing…", async () => { await startHub(); report("Sharing as hub. Select the lights to share."); });
  }
}
renderShare();
