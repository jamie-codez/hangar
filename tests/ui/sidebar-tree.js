// The sidebar as a tree: its groups fold their lists, the folds are kept in ui.json (navCollapsed) and come back
// with the window, and the folded rail still shows every view's icon.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const heading = (id) => document.querySelector(`aside .gtog[data-group="${id}"]`);
const listOf = (id) => heading(id).closest(".navgrp").querySelector(":scope > .gbody");
const view = (v) => document.querySelector(`aside nav button[data-view="${v}"]`);
const shownOnScreen = (el) => el.getClientRects().length > 0;
const saved = () => sent.filter((x) => x.type === "setpref" && x.name === "navCollapsed").map((x) => x.value);

t("the tree lists every group, in the order it reads", () => {
  eq([...document.querySelectorAll("aside .gtog[data-group]")].map((b) => b.dataset.group),
    ["hangar", "docker", "kubernetes", "kubernetes/workloads", "kubernetes/network", "kubernetes/config", "machines", "netlab"], "groups");
});
t("a heading folds its list, and the fold is saved to ui.json", () => {
  prefs.navCollapsed = []; sent.length = 0;
  heading("docker").click();
  eq([listOf("docker").hidden, heading("docker").getAttribute("aria-expanded")], [true, "false"], "folded");
  eq(shownOnScreen(view("containers")), false, "its views are out of sight");
  eq(saved(), [["docker"]], "saved");
});
t("opening it again clears the fold, and saves that too", () => {
  sent.length = 0;
  heading("docker").click();
  eq([listOf("docker").hidden, heading("docker").getAttribute("aria-expanded"), shownOnScreen(view("containers"))], [false, "true", true], "open");
  eq(saved(), [[]], "saved");
});
t("the saved folds come back with the window, nested ones too", () => {
  hangar.on({ type: "prefs", prefs: { navCollapsed: ["hangar", "kubernetes/network"] } });
  eq([listOf("hangar").hidden, listOf("kubernetes/network").hidden, listOf("docker").hidden, listOf("kubernetes").hidden], [true, true, false, false], "restored");
  hangar.on({ type: "prefs", prefs: { navCollapsed: [] } });
  eq(listOf("hangar").hidden, false, "cleared");
});
t("folded, the rail still shows every view's icon", () => {
  hangar.on({ type: "prefs", prefs: { navCollapsed: ["kubernetes/config"] } });
  setRail(true);
  try {
    eq([shownOnScreen(view("pvcs")), shownOnScreen(view("containers"))], [true, true], "icons shown");
  } finally {
    setRail(false);
    hangar.on({ type: "prefs", prefs: { navCollapsed: [] } });
  }
});
t("Settings is titled Settings & Diagnostics", () => {
  show("settings");
  eq($("title").textContent, "Settings & Diagnostics", "title");
});
report(R);
