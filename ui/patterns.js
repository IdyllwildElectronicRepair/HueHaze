"use strict";
// Pattern generators. Each returns keyframes for the existing effect engine, so every
// pattern is whole-light color and runs the same on Govee, BanLanX and WLED.
const Patterns = (() => {
  const MIN_MS = 200, MAX_MS = 60000;
  const palettes = {
    chill: {name: "Chill", colors: ["#6a8dff", "#8f7dff", "#5fc4e8", "#7d6bd6"]},
    party: {name: "Party", colors: ["#ff3d8b", "#ffb020", "#3dd6ff", "#9b5cff", "#3dff9b"]},
    sunset: {name: "Sunset", colors: ["#ff6a3d", "#ff3d6e", "#b14dff", "#ffa83d"]},
    ocean: {name: "Ocean", colors: ["#0077ff", "#00c2d1", "#00e0a4", "#2a4dff"]},
    forest: {name: "Forest", colors: ["#2fbf5b", "#a3d936", "#1f8f6b", "#d9c536"]},
    neon: {name: "Neon", colors: ["#ff00e6", "#00f0ff", "#8cff00", "#ff2d55"]},
    cozy: {name: "Cozy", colors: ["#ff9a3d", "#ffb86b", "#ff7a45", "#ffcf8a"]}
  };
  const toRgb = hex => ({r: parseInt(hex.slice(1, 3), 16), g: parseInt(hex.slice(3, 5), 16), b: parseInt(hex.slice(5, 7), 16)});
  const color = c => typeof c === "string" ? toRgb(c) : c;
  const frame = (c, ms, fade = true) => ({color: color(c), duration_ms: Math.round(Math.min(MAX_MS, Math.max(MIN_MS, ms))), fade});
  const scale = (c, k) => ({r: Math.round(c.r * k), g: Math.round(c.g * k), b: Math.round(c.b * k)});
  const mix = (a, b, k) => ({r: Math.round(a.r + (b.r - a.r) * k), g: Math.round(a.g + (b.g - a.g) * k), b: Math.round(a.b + (b.b - a.b) * k)});
  function hue(h) {
    const f = n => { const k = (n + h / 30) % 12; return Math.round(255 * (0.5 - 0.5 * Math.max(-1, Math.min(k - 3, 9 - k, 1)))); };
    return {r: f(0), g: f(8), b: f(4)};
  }
  // Seeded so a candle rebuilt with the same settings flickers the same way.
  function random(seed) {
    let t = seed >>> 0;
    return () => { t = (t + 0x6d2b79f5) >>> 0; let x = Math.imul(t ^ (t >>> 15), 1 | t); x ^= x + Math.imul(x ^ (x >>> 7), 61 | x); return ((x ^ (x >>> 14)) >>> 0) / 4294967296; };
  }
  const BLACK = {r: 0, g: 0, b: 0};

  // p: {palette, color, step (seconds), bpm, minutes}
  const kinds = {
    vibe: {name: "Color vibe", build: p => palettes[p.palette].colors.map(c => frame(c, p.step * 1000))},
    rainbow: {name: "Rainbow", build: p => Array.from({length: 12}, (_, i) => frame(hue(i * 30), p.step * 1000))},
    breathe: {name: "Breathe", build: p => [frame(p.color, p.step * 1000), frame(scale(color(p.color), 0.08), p.step * 1000)]},
    strobe: {name: "Strobe", build: p => [frame(p.color, MIN_MS, false), frame(BLACK, p.step * 1000, false)]},
    candle: {name: "Candle", build: p => {
      const next = random(7), base = color(p.color);
      return Array.from({length: 24}, () => frame(scale(base, 0.55 + 0.45 * next()), (0.4 + next()) * p.step * 500));
    }},
    tempo: {name: "Beat (tempo)", build: p => {
      let beat = 60000 / p.bpm;
      while (beat < 2 * MIN_MS) beat *= 2; // faster than 150 BPM plays half-time; lights update 5 times a second
      return palettes[p.palette].colors.flatMap(c => [frame(c, MIN_MS, false), frame(scale(color(c), 0.2), beat - MIN_MS)]);
    }},
    sunrise: {name: "Sunrise", looping: false, build: p => {
      const stops = ["#1a0005", "#7a1500", "#ff5a1a", "#ffb35c", "#fff1d6"].map(toRgb);
      const total = p.minutes * 60000, count = Math.max(4, Math.ceil(total / MAX_MS));
      return Array.from({length: count + 1}, (_, i) => {
        const at = (i / count) * (stops.length - 1), lo = Math.min(Math.floor(at), stops.length - 2);
        return frame(mix(stops[lo], stops[lo + 1], at - lo), i < count ? total / count : MIN_MS, i < count);
      });
    }}
  };
  function build(kind, params) {
    const k = kinds[kind];
    return {frames: k.build(params), looping: k.looping !== false};
  }

  // Open-Meteo WMO weather codes, grouped into the looks a light can show.
  function weatherGroup(code) {
    if (code <= 1) return "clear";
    if (code <= 3) return "cloudy";
    if (code <= 48) return "fog";
    if (code <= 67 || (code >= 80 && code <= 82)) return "rain";
    if (code <= 86) return "snow";
    return "storm";
  }
  const looks = {
    clear: {day: ["#ffd36b", "#7fd4ff", "#fff1c2"], night: ["#2a3d9e", "#4b2a9e", "#1c2d6e"], label: "Clear"},
    cloudy: {day: ["#9aa7c7", "#c1c9de", "#7d88a8"], label: "Cloudy"},
    fog: {day: ["#b9b4c9", "#d6d2e3", "#a39fb8"], label: "Foggy"},
    rain: {day: ["#2f6fd6", "#3d8fe0", "#2547a8", "#5a7fd6"], label: "Rain"},
    snow: {day: ["#e8f4ff", "#bfe3ff", "#ffffff"], label: "Snow"},
    storm: {day: ["#3a2a8a", "#2a1f66", "#5a3db8"], label: "Thunderstorm"}
  };
  // w: {code, temp (°C), isDay, wind (km/h)}
  function weather(w) {
    const group = weatherGroup(w.code), look = looks[group];
    const warm = toRgb("#ff9a3d"), ice = toRgb("#7fdcff");
    const tint = w.temp > 25 ? [warm, Math.min(0.35, (w.temp - 25) / 15)] : w.temp < 5 ? [ice, Math.min(0.35, (5 - w.temp) / 20)] : null;
    const step = Math.min(6, Math.max(1, 6 - w.wind / 10)) * 1000;
    const colors = (!w.isDay && look.night ? look.night : look.day).map(hex => {
      let c = toRgb(hex);
      if (tint) c = mix(c, tint[0], tint[1]);
      return !w.isDay && !look.night ? scale(c, 0.55) : c;
    });
    const frames = colors.map(c => frame(c, step));
    if (group === "storm") frames.splice(2, 0, frame("#ffffff", MIN_MS, false));
    return {frames, looping: true, label: look.label};
  }
  return {palettes, kinds, build, weather, weatherGroup, scale, toRgb};
})();
