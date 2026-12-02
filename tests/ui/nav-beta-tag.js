// parity: macos windows linux
// The sidebar's Compose and USB entries, each with a two-digit count, in each of the 42 languages: neither carries a
// Beta tag any more (both are out of beta); the name is never cut; the count stays inside its entry; no New tag is left.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
ui.vm = "running";
const ctrs = Array.from({ length: 26 }, (_, i) => ({ Id: "c" + i, Names: [`/p${i}-web-1`], Image: "nginx", State: "running", Status: "Up 1 hour", Created: 1, Ports: [],
  Labels: { "com.docker.compose.project": "p" + i, "com.docker.compose.service": "web" } }));
hangar.on({ type: "lists", containers: ctrs, images: [], volumes: [], networks: [] });
hangar.on({ type: "usb", devices: Array.from({ length: 12 }, (_, i) => ({ key: "0x0" + i, name: "Dongle " + i, state: "hangar" })) });
const entry = (v) => { const b = document.querySelector(`nav button[data-view="${v}"]`); return { b, lbl: b.querySelector(".lbl"), tag: b.querySelector(".beta"), count: b.querySelector(".count") }; };
t("no New tag is left", () => { if (document.querySelector("nav .new, .beta.new")) throw new Error(document.querySelector("nav .new, .beta.new").outerHTML); });
for (const [id] of LANGS) t(`${id}: Compose and USB have no Beta tag, and their names and counts fit`, () => {
  prefs.lang = id; setLang(id); setLang(id); render();
  if (LANG !== id) throw new Error("the window isn't in " + id);
  for (const [v, n] of [["compose", "26"], ["usb", "12"]]) {
    const { b, lbl, tag, count } = entry(v);
    if (tag) throw new Error(`${v} still has a Beta tag: ${tag.outerHTML}`);
    if (count.textContent !== n) throw new Error(`${v} count ${count.textContent}`);
    if (lbl.scrollWidth > lbl.clientWidth) throw new Error(`${v} "${lbl.textContent}" cut: ${lbl.scrollWidth} > ${lbl.clientWidth}`);
    const r = (el) => el.getBoundingClientRect(), box = r(b);
    for (const el of [lbl, count]) if (el.offsetWidth && (r(el).left < box.left - 0.5 || r(el).right > box.right + 0.5)) throw new Error(`${v} ${el.className} leaves the entry`);
  }
});
t("the Compose and USB names are plain, and the entries look the same", () => {
  prefs.lang = "en"; setLang("en"); render();
  if (entry("compose").lbl.textContent !== "Compose") throw new Error(entry("compose").lbl.textContent);
  const a = getComputedStyle(entry("compose").lbl), b = getComputedStyle(entry("usb").lbl);
  for (const k of ["color", "fontSize", "fontWeight"]) if (a[k] !== b[k]) throw new Error(`${k}: ${a[k]} vs ${b[k]}`);
});
report(R);
