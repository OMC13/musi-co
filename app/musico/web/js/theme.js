/* Musi-Co themes: every color in the CSS and on the canvases comes from these variables. */
"use strict";

const THEMES = {
  musico: {
    label: "Musi-Co", dark: true,
    bg: "#15171C", bg2: "#1B1E24", panel: "#262A32", panel2: "#2E333C", panel3: "#363B45", line: "#0F1115", line2: "#3B404B",
    text: "#ECEAE4", muted: "#9EA2AD", dim: "#6E7380", accent: "#FF5A3C", accent2: "#FF8466", ink: "#1A0A06", pulse: "#2FD3B5", amber: "#E8B04B",
    top1: "#363B45", top2: "#2B2F37", raise1: "#3C414C", raise2: "#2D3139", sink1: "#121419", sink2: "#1A1D23",
    win: "#20232A", whead1: "#3E434E", whead2: "#2F333B", ws1: "#22262E", ws2: "#14161B",
    step1: "#4A4F5A", step2: "#3B3F48", stepAlt1: "#5A4448", stepAlt2: "#473639", stepOn1: "#E9ECEF", stepOn2: "#AEB4BD",
    cvBg: "#1A1D23", rowA: "#21252C", rowB: "#1E2228", gridBar: "#363B45", gridBeat: "#262A32", gridLine: "#14161B", ruler: "#2A2E36",
    keyW: "#E8E6E0", keyB: "#16181D", prBlack: "#1D2026", prWhite: "#252930", meter: "#0B0C10", lcd: "#FF8466",
  },
  slate: {
    label: "Studio Slate", dark: true,
    bg: "#2A3136", bg2: "#30383E", panel: "#3A444B", panel2: "#434E56", panel3: "#4C5861", line: "#1B2024", line2: "#56626B",
    text: "#E6ECEF", muted: "#A9B6BE", dim: "#7A8790", accent: "#9BD04A", accent2: "#B8E56F", ink: "#152006", pulse: "#5EC8F2", amber: "#F2B04A",
    top1: "#4A555D", top2: "#3B454C", raise1: "#56626B", raise2: "#434E56", sink1: "#20262A", sink2: "#283036",
    win: "#323B41", whead1: "#56636C", whead2: "#46525A", ws1: "#36414A", ws2: "#252C31",
    step1: "#5C6870", step2: "#4C5760", stepAlt1: "#6C5A5A", stepAlt2: "#5A4949", stepOn1: "#F2F5F6", stepOn2: "#BBC6CC",
    cvBg: "#2C343A", rowA: "#323B42", rowB: "#2E363C", gridBar: "#4C5861", gridBeat: "#39434A", gridLine: "#20262A", ruler: "#3E4850",
    keyW: "#EEF1F2", keyB: "#1C2226", prBlack: "#2B3238", prWhite: "#343D44", meter: "#161B1E", lcd: "#B8E56F",
  },
  midnight: {
    label: "Midnight", dark: true,
    bg: "#0E1322", bg2: "#131A2D", panel: "#1B2440", panel2: "#222C4D", panel3: "#2A3559", line: "#070A14", line2: "#33406A",
    text: "#E7ECFA", muted: "#97A3C7", dim: "#65709A", accent: "#4FC3F7", accent2: "#8BD9FF", ink: "#04121C", pulse: "#7CF29C", amber: "#FFC857",
    top1: "#26314F", top2: "#1C2540", raise1: "#2E3A5E", raise2: "#212B48", sink1: "#0A0F1C", sink2: "#111829",
    win: "#151C31", whead1: "#2D3960", whead2: "#212B4A", ws1: "#18213A", ws2: "#0B0F1B",
    step1: "#36426A", step2: "#2A3456", stepAlt1: "#46375E", stepAlt2: "#382C4C", stepOn1: "#E2F4FF", stepOn2: "#8FCBEA",
    cvBg: "#121931", rowA: "#18203A", rowB: "#151C33", gridBar: "#2E3A60", gridBeat: "#1E2846", gridLine: "#0A0F1C", ruler: "#1E2846",
    keyW: "#E3E8F5", keyB: "#0C1020", prBlack: "#141B31", prWhite: "#1B2440", meter: "#060912", lcd: "#8BD9FF",
  },
  tunis: {
    label: "Tunis", dark: true,
    bg: "#0B1F33", bg2: "#0F2740", panel: "#143252", panel2: "#1A3C61", panel3: "#21476F", line: "#06121F", line2: "#2E5682",
    text: "#F4F1EA", muted: "#A9BCD0", dim: "#7189A3", accent: "#E70013", accent2: "#FF4A57", ink: "#FFFFFF", pulse: "#3FC1C9", amber: "#F5C26B",
    top1: "#1D4370", top2: "#153457", raise1: "#26507F", raise2: "#1A3C61", sink1: "#081A2C", sink2: "#0D2338",
    win: "#10283F", whead1: "#235083", whead2: "#183C63", ws1: "#123050", ws2: "#081727",
    step1: "#2A5585", step2: "#1F4570", stepAlt1: "#5A3048", stepAlt2: "#4A263B", stepOn1: "#FFFFFF", stepOn2: "#C9D8E8",
    cvBg: "#0E2640", rowA: "#122D4B", rowB: "#0F2843", gridBar: "#2A5585", gridBeat: "#1A3A5E", gridLine: "#081A2C", ruler: "#163A60",
    keyW: "#F4F1EA", keyB: "#081727", prBlack: "#0D2338", prWhite: "#143252", meter: "#050F1A", lcd: "#FFFFFF",
  },
  neon: {
    label: "Neon", dark: true,
    bg: "#0D0A14", bg2: "#130F1D", panel: "#1C1629", panel2: "#241C35", panel3: "#2D2342", line: "#05030A", line2: "#3B2E57",
    text: "#F1EAFF", muted: "#A898C9", dim: "#6E6190", accent: "#FF3CAC", accent2: "#FF7BC8", ink: "#1A0011", pulse: "#2EF2E0", amber: "#FFD23F",
    top1: "#2A2040", top2: "#1E1730", raise1: "#33284D", raise2: "#251D39", sink1: "#08060E", sink2: "#100C19",
    win: "#161122", whead1: "#30254A", whead2: "#231B37", ws1: "#1B1430", ws2: "#09070F",
    step1: "#3A2E57", step2: "#2D2345", stepAlt1: "#43264E", stepAlt2: "#351E3E", stepOn1: "#BFFFF8", stepOn2: "#2EF2E0",
    cvBg: "#120E1E", rowA: "#191329", rowB: "#151024", gridBar: "#33284D", gridBeat: "#221A36", gridLine: "#08060E", ruler: "#221A36",
    keyW: "#EDE6FA", keyB: "#0A0711", prBlack: "#141022", prWhite: "#1C1629", meter: "#05030A", lcd: "#2EF2E0",
  },
  sand: {
    label: "Sand (light)", dark: false,
    bg: "#E9E3D8", bg2: "#F1ECE3", panel: "#DCD4C6", panel2: "#D2C9B9", panel3: "#C7BDAB", line: "#A99E8A", line2: "#BDB29F",
    text: "#2B2620", muted: "#6B6254", dim: "#8E8473", accent: "#C8553D", accent2: "#E07A5F", ink: "#FFFFFF", pulse: "#2A9D8F", amber: "#B7791F",
    top1: "#F4EFE6", top2: "#E2DACB", raise1: "#FBF8F2", raise2: "#E4DCCD", sink1: "#D3CABA", sink2: "#E0D8CA",
    win: "#EFE9DF", whead1: "#FBF7F0", whead2: "#E6DED0", ws1: "#E2DACB", ws2: "#CFC5B3",
    step1: "#CFC6B6", step2: "#BEB4A2", stepAlt1: "#D9B9AC", stepAlt2: "#C8A596", stepOn1: "#3B342B", stepOn2: "#1E1A15",
    cvBg: "#F3EEE5", rowA: "#ECE5D9", rowB: "#E6DED1", gridBar: "#BDB29F", gridBeat: "#D8CFC0", gridLine: "#C9BFAD", ruler: "#E0D8CA",
    keyW: "#FFFFFF", keyB: "#2B2620", prBlack: "#E2DACB", prWhite: "#EEE8DD", meter: "#2B2620", lcd: "#C8553D",
  },
  mono: {
    label: "Graphite", dark: true,
    bg: "#121212", bg2: "#181818", panel: "#222222", panel2: "#2A2A2A", panel3: "#323232", line: "#080808", line2: "#3A3A3A",
    text: "#EDEDED", muted: "#A0A0A0", dim: "#6A6A6A", accent: "#F5F5F5", accent2: "#FFFFFF", ink: "#111111", pulse: "#9AE6B4", amber: "#E5C07B",
    top1: "#2E2E2E", top2: "#232323", raise1: "#383838", raise2: "#2A2A2A", sink1: "#0E0E0E", sink2: "#161616",
    win: "#1C1C1C", whead1: "#353535", whead2: "#292929", ws1: "#1E1E1E", ws2: "#0F0F0F",
    step1: "#424242", step2: "#353535", stepAlt1: "#4D4040", stepAlt2: "#3E3333", stepOn1: "#FFFFFF", stepOn2: "#BDBDBD",
    cvBg: "#181818", rowA: "#1E1E1E", rowB: "#1A1A1A", gridBar: "#383838", gridBeat: "#262626", gridLine: "#0E0E0E", ruler: "#262626",
    keyW: "#EDEDED", keyB: "#111111", prBlack: "#1A1A1A", prWhite: "#232323", meter: "#080808", lcd: "#FFFFFF",
  },
};
const ACCENTS = ["", "#FF5A3C", "#FF9F1C", "#E8B04B", "#9BD04A", "#2FD3B5", "#4FC3F7", "#8C9BFF", "#C98BFF", "#FF3CAC", "#E70013"];

/* TH: the live palette, read by canvas drawing code */
const TH = { ...THEMES.musico };

function hexA(hex, a) { const n = parseInt(hex.slice(1), 16); return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${a})`; }
function inkFor(hex) { const n = parseInt(hex.slice(1), 16); const l = 0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255); return l > 150 ? "#141414" : "#FFFFFF"; }

const Theme = {
  name: "musico", accent: "",
  load() { try { const t = JSON.parse(localStorage.getItem("theme") || "{}"); this.name = THEMES[t.name] ? t.name : "musico"; this.accent = t.accent || ""; } catch (e) {} this.apply(); },
  set(name, accent = this.accent) { this.name = name; this.accent = accent; try { localStorage.setItem("theme", JSON.stringify({ name, accent })); } catch (e) {} this.apply(); },
  apply() {
    const t = { ...THEMES[this.name] };
    if (this.accent) { t.accent = this.accent; t.accent2 = this.accent; t.ink = inkFor(this.accent); }
    Object.assign(TH, t);
    const r = document.documentElement.style;
    for (const [k, v] of Object.entries(t)) if (typeof v === "string" && v.startsWith("#")) r.setProperty("--" + k.replace(/[A-Z0-9]/g, (m) => "-" + m.toLowerCase()), v);
    r.setProperty("--accent-glow", hexA(t.accent, 0.45));
    r.setProperty("--accent-soft", hexA(t.accent, 0.16));
    r.setProperty("--pulse-glow", hexA(t.pulse, 0.5));
    r.setProperty("--shadow", t.dark ? "rgba(0,0,0,.55)" : "rgba(60,45,20,.22)");
    r.setProperty("--hi", t.dark ? "rgba(255,255,255,.07)" : "rgba(255,255,255,.7)");
    r.setProperty("--hover", t.dark ? "rgba(255,255,255,.07)" : "rgba(0,0,0,.06)");
    document.documentElement.classList.toggle("light", !t.dark);
    const k = document.querySelector("#kgrad");
    if (k) { const st = k.querySelectorAll("stop"); if (st.length === 3) { st[0].setAttribute("stop-color", t.dark ? "#666C79" : "#FFFFFF"); st[1].setAttribute("stop-color", t.dark ? "#3A3F49" : "#DED6C8"); st[2].setAttribute("stop-color", t.dark ? "#1E2127" : "#B5AA97"); } }
    if (typeof WM !== "undefined" && typeof S !== "undefined" && S.d) { WM.renderAll(); if (typeof drawPlaylist === "function") { drawPlaylist(); drawPiano(); } }
  },
};
