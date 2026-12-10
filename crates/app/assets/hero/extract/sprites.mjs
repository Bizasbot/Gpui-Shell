import { createRequire } from "module";
const require = createRequire("C:/Users/ROG/AppData/Roaming/npm/node_modules/omniroute/node_modules/");
const { chromium } = require("playwright-core");
import fs from "fs";
const OUT = process.argv[2] || "out";
fs.mkdirSync(OUT, { recursive: true });
const css = fs.readFileSync("C:/DESARROLLO - ALEX/Gentleman-Terminal/src/styles-rail-hero.css", "utf8");
const svg = fs.readFileSync("alan.svg", "utf8");
const PX = 200, PY = 100, K = 2; // svg offset in the page, device scale
const b = await chromium.launch({ executablePath: process.env.LOCALAPPDATA + "/ms-playwright/chromium-1243/chrome-win64/chrome.exe" });
const p = await b.newPage({ viewport: { width: 1100, height: 700 }, deviceScaleFactor: K });
await p.setContent(`<html data-motion="potato"><body style="margin:0;background:transparent"><style>${css}
.rlhero{position:absolute;left:${PX}px;top:${PY}px;margin:0;width:600px;height:300px;aspect-ratio:auto;border:0;background:transparent;overflow:visible}
.rlhero .ahero{overflow:visible}</style><div class="rlhero working">${svg}</div></body></html>`);

// A sprite: what to show (selectors / expressions), what to hide, a scene clip.
// `show` and `hide` are JS expressions evaluated in the page; `fix` runs after.
const S = []; // [name, {show, hide, fix, clip, bg, jpeg, group}]
const add = (name, o) => S.push([name, o]);
const SV = `document.querySelector("svg.ahero")`;
const top = (i) => `${SV}.children[${i}]`;
const head = `document.querySelector(".a-head")`;
const hc = (i) => `${head}.children[${i}]`;
const eyes = hc(14);
const rose = top(13);
const eg = `document.querySelector(".a-egroup")`;
const full = [0, 0, 600, 300];

add("beam", { show: [`document.querySelector(".a-beam")`], fix: `document.querySelector(".a-beam").style.opacity=1`, clip: [-200, 0, 330, 300] });
add("mon_base", { show: [`document.querySelector(".a-mon")`], hide: [`...document.querySelectorAll(".a-mon .a-line,.a-mon .a-chip,.a-mon .a-caret,.a-mon .a-prog,.a-mon .a-real,.a-mon .a-scan,.a-mon .a-monrose,.a-mon text")`, `document.querySelector(".a-mon path[fill='url(#a4-glass)']")`], clip: [-20, -10, 260, 240] });
add("mon_glass", { show: [`document.querySelector(".a-mon path[fill='url(#a4-glass)']")`], clip: [10, 15, 90, 140] });
add("mon_rose", { show: [`document.querySelector(".a-monrose")`], fix: `document.querySelector(".a-monrose").style.opacity=1`, clip: [10, 112, 40, 40] });
add("mon_scan", { show: [`document.querySelector(".a-mon .a-scan")`], fix: `document.querySelector(".a-scan").style.opacity=1`, clip: [10, 15, 210, 20] });
add("torso", { show: [`document.querySelector(".a-torso")`, top(6), top(9), top(10)], clip: [205, 185, 190, 115] });
add("head_base", { show: [head], hide: [hc(14), hc(15), hc(16), hc(18)], clip: [195, -20, 210, 225] });
add("eyes_under", { show: [`${eyes}.children[0]`, `${eyes}.children[1]`, `${eyes}.children[2]`], clip: [250, 70, 100, 40] });
add("irises", { show: [`${eyes}.children[3]`], clip: [255, 75, 90, 30] });
add("eyes_over", { show: [4, 5, 6, 7].map((i) => `${eyes}.children[${i}]`), clip: [250, 70, 100, 40] });
add("lid", { show: [`${eyes}.children[8]`], fix: `${eyes}.children[8].style.transform="none"`, clip: [250, 70, 40, 30] });
add("brows", { show: [hc(15)], clip: [250, 62, 100, 20] });
add("glasses", { show: [hc(16)], hide: [`...document.querySelectorAll(".a-lensweep,.a-lensglint")`], clip: [205, 55, 190, 100] });
add("lensweep", { show: [`document.querySelector(".a-lensweep")`], fix: `document.querySelector(".a-lensweep").style.opacity=1`, clip: [250, 55, 50, 100] });
add("mus_body", { show: [hc(18)], hide: [`...document.querySelectorAll(".a-mus-l,.a-mus-r")`], clip: [240, 140, 120, 40] });
for (const a of [0, 10, 24, 40]) {
  add(`mus_r_${a}`, { show: [`document.querySelector(".a-mus-r")`], fix: `document.querySelector(".a-mus-r").style.transform="rotate(${-a}deg)"`, clip: [310, 135, 50, 45], group: "mus_r" });
  add(`mus_l_${a}`, { show: [`document.querySelector(".a-mus-l")`], fix: `document.querySelector(".a-mus-l").style.transform="rotate(${a}deg)"`, clip: [240, 135, 50, 45], group: "mus_l" });
}
add("sweat", { show: [`document.querySelector(".a-sweat")`], fix: `document.querySelector(".a-sweat").style.opacity=1`, clip: [390, 60, 20, 20] });
// rose
add("rose_stem", { show: [rose], hide: [`...document.querySelectorAll(".a-rosehalo,.a-roseglow,.a-unfurl,.a-hring,.a-rosebloom,.a-shimmer,.a-petal,.a-stemlight")`, `${rose}.children[3]`, `${rose}.children[8]`, `${rose}.children[9]`], clip: [355, 30, 190, 240] });
add("rose_bloom", { show: [`document.querySelector(".a-rosebloom")`], bloom: 1, clip: [380, 70, 150, 150] });
add("rose_glow", { show: [`document.querySelector(".a-rosehalo")`, `document.querySelector(".a-roseglow")`], fix: `document.querySelector(".a-rosehalo").style.opacity=1;document.querySelector(".a-roseglow").style.opacity=.9`, clip: [355, 30, 190, 190] });
add("rose_unfurl", { show: [`document.querySelectorAll(".a-unfurl")[0]`, `document.querySelectorAll(".a-unfurl")[1]`], fix: `document.querySelectorAll(".a-unfurl").forEach(e=>e.style.opacity=.9)`, clip: [400, 70, 100, 90] });
add("rose_ring", { show: [`document.querySelector(".a-hring")`], fix: `document.querySelectorAll(".a-hring").forEach(e=>e.style.opacity=.9)`, clip: [395, 67, 110, 110] });
add("rose_shimmer", { show: [`document.querySelectorAll(".a-shimmer")[0]`, `document.querySelectorAll(".a-shimmer")[1]`, `document.querySelectorAll(".a-shimmer")[2]`], fix: `document.querySelectorAll(".a-shimmer").forEach(e=>e.style.opacity=.9)`, clip: [410, 85, 70, 60] });
add("rose_petal", { show: [`document.querySelectorAll(".a-petal")[0]`], fix: `document.querySelectorAll(".a-petal")[0].style.opacity=1`, clip: [465, 105, 20, 15] });
add("rose_stemlight", { show: [`document.querySelector(".a-stemlight")`], fix: `document.querySelector(".a-stemlight").style.opacity=1`, clip: [440, 150, 20, 70] });
// elephant
const eghop = `${eg}.querySelector(".a-eghop")`;
add("eg_halo", { show: [`${eg}.querySelector(".a-halo")`], clip: [60, 160, 110, 80] });
add("eg_body", { show: [eghop], hide: [`...${eg}.querySelectorAll(".a-earl,.a-earr,.a-eghead")`], clip: [70, 165, 90, 70] });
for (const a of [0, 6, 12, 18]) {
  add(`eg_earl_${a}`, { show: [`${eg}.querySelector(".a-earl")`], fix: `${eg}.querySelector(".a-earl").style.transform="rotate(${-a}deg) scaleX(${1 - a * 0.011})"`, clip: [70, 160, 50, 60], group: "eg_earl" });
  add(`eg_earr_${a}`, { show: [`${eg}.querySelector(".a-earr")`], fix: `${eg}.querySelector(".a-earr").style.transform="rotate(${a * 0.9}deg) scaleX(${1 - a * 0.011})"`, clip: [105, 160, 50, 60], group: "eg_earr" });
}
add("eg_head", { show: [`${eg}.querySelector(".a-eghead")`], hide: [`${eg}.querySelector(".a-trunk")`, `${eg}.querySelector(".a-eglid")`], clip: [95, 165, 50, 50] });
for (const a of [-16, -8, 0, 7]) add(`eg_trunk_${a < 0 ? "m" + -a : a}`, { show: [`${eg}.querySelector(".a-trunk")`], fix: `${eg}.querySelector(".a-trunk").style.transform="rotate(${a}deg)"`, clip: [105, 185, 50, 50], group: "eg_trunk" });
add("eg_lid", { show: [`${eg}.querySelector(".a-eglid")`], fix: `${eg}.querySelector(".a-eglid").style.transform="none"`, clip: [100, 180, 20, 20] });
add("eg_frag", { show: [`${eg}.querySelectorAll(".a-frag")[0]`], fix: `${eg}.querySelectorAll(".a-frag")[0].style.opacity=1`, clip: [70, 160, 20, 20] });
add("eg_label", { show: [`document.querySelector(".a-label")`], clip: [85, 228, 55, 16] });
// keyboards + arms + hands
add("arms", { show: [14, 15, 16, 17].map(top), clip: [180, 230, 240, 70] });
add("kbd", { show: [top(18)], hide: [`...document.querySelectorAll(".a-keyglow")`], clip: [170, 240, 260, 70] });
add("keyglow", { show: [`document.querySelector(".a-keyglow")`], fix: `document.querySelector(".a-keyglow").style.opacity=1`, clip: [180, 250, 30, 25] });
add("hand_l", { show: [top(19)], hide: [`document.querySelector(".a-handblur")`], clip: [190, 228, 70, 60] });
add("hand_r", { show: [top(20)], hide: [`${top(20)}.querySelector(".a-handblur")`], clip: [340, 228, 70, 60] });
add("handblur", { show: [`document.querySelector(".a-handblur")`], fix: `document.querySelectorAll(".a-handblur").forEach(e=>e.style.opacity=.9)`, clip: [195, 245, 60, 20] });
for (let i = 0; i < 6; i++) add(`spark_${i}`, { show: [`document.querySelectorAll(".a-spark")[${i}]`], fix: `document.querySelectorAll(".a-spark")[${i}].style.opacity=1`, clip: [0, 0, 0, 0], auto: `document.querySelectorAll(".a-spark")[${i}]` });

const only = process.argv.slice(3);
const manifest = [];
for (const [name, o] of S) {
  if (only.length && !only.includes(name)) continue;
  await p.evaluate(`(()=>{const r=document.querySelector(".rlhero");r.querySelector("svg").style.visibility="hidden";r.querySelector("defs").style.visibility="visible";
    const show=[${(o.show || []).join(",")}];const hide=[${(o.hide || []).join(",")}];
    show.forEach(e=>e&&(e.style.visibility="visible"));hide.forEach(e=>e&&(e.style.visibility="hidden"));
    ${o.fix || ""}})()`);
  let clip = o.clip;
  if (o.auto) { // clip around the element's own scene box (+ glow)
    const bb = await p.evaluate(`(()=>{const e=${o.auto};const r=e.getBoundingClientRect();return [r.x-${PX},r.y-${PY},r.width,r.height]})()`);
    clip = [bb[0] - 6, bb[1] - 6, bb[2] + 12, bb[3] + 12];
  }
  const [x, y, w, h] = clip;
  const bg = o.bg || (o.bloom ? "#000" : null);
  await p.evaluate(`document.body.style.background=${JSON.stringify(bg || "transparent")}`);
  const buf = await p.screenshot({ clip: { x: x + PX, y: y + PY, width: w, height: h }, omitBackground: !bg });
  fs.writeFileSync(`${OUT}/${name}.raw.png`, buf);
  manifest.push({ name, clip: [x, y, w, h], jpeg: !!o.jpeg, bloom: !!o.bloom, group: o.group || null, auto: !!o.auto });
  // reset
  await p.evaluate(`(()=>{location.reload})`);
  await p.setContent(`<html data-motion="potato"><body style="margin:0;background:transparent"><style>${css}
.rlhero{position:absolute;left:${PX}px;top:${PY}px;margin:0;width:600px;height:300px;aspect-ratio:auto;border:0;background:transparent;overflow:visible}
.rlhero .ahero{overflow:visible}</style><div class="rlhero working">${svg}</div></body></html>`);
}
fs.writeFileSync(`${OUT}/raw-manifest.json`, JSON.stringify(manifest, null, 1));
await b.close();
console.log("done", manifest.length);
