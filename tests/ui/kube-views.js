// The Kubernetes lists and the drawer of one object: a kind's rows with its own columns, the namespace filter, the
// drawer's tabs and actions (Scale asks nothing, Delete asks twice), and a Secret's values masked until revealed.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const rowsOf = (view) => [...document.querySelectorAll(`#content table[data-view="${view}"] tbody tr`)];
const drawer = () => $("kdrawer");
const rowNamed = (view, name) => rowsOf(view).find((r) => r.querySelector(".link").textContent === name);

hangar.on({ type: "kres", kind: "namespaces", columns: [{ key: "phase", label: "Phase" }], error: "", synced: true, items: [
  { ns: "", name: "default", state: "Active", tone: "ok", created: "2026-11-01T00:00:00Z", values: { phase: "Active" }, labels: {} },
  { ns: "", name: "shop", state: "Active", tone: "ok", created: "2026-11-02T00:00:00Z", values: { phase: "Active" }, labels: {} }] });
hangar.on({ type: "kres", kind: "deployments", columns: [{ key: "ready", label: "Ready" }, { key: "images", label: "Images" }], error: "", synced: true, items: [
  { ns: "shop", name: "web", state: "2/3 ready", tone: "warn", created: "2026-11-20T10:00:00Z", values: { ready: "2/3", images: "nginx:1.27" }, labels: { app: "web" } },
  { ns: "default", name: "api", state: "Ready", tone: "ok", created: "2026-11-21T10:00:00Z", values: { ready: "1/1", images: "node:22" }, labels: {} }] });

t("a kind's list shows its name, namespace, state, its own columns and age", () => {
  show("deployments");
  const head = [...document.querySelectorAll('#content table[data-view="deployments"] thead th')].map((th) => th.textContent.replace(/[↑↓]/g, "").trim());
  eq(head.slice(0, 5), ["Name", "Namespace", "State", "Ready", "Images"], "headings");
  eq(rowsOf("deployments").length, 2, "two rows");
});
t("the namespace filter narrows the rows, and names every namespace", () => {
  eq([...document.querySelectorAll("#kres-ns option")].map((o) => o.value), ["", "default", "shop"], "options");
  const sel = document.querySelector("#kres-ns");
  sel.value = "shop"; sel.dispatchEvent(new Event("change", { bubbles: true }));
  eq(rowsOf("deployments").map((r) => r.children[0].textContent.trim()), ["web"], "filtered");
  sel.value = ""; sel.dispatchEvent(new Event("change", { bubbles: true }));
  eq(rowsOf("deployments").length, 2, "all again");
});
t("opening a row asks for the object, and its drawer shows its status", () => {
  sent.length = 0;
  rowNamed("deployments", "web").click();
  eq(sent.filter((x) => x.type === "kres" && x.action === "detail").map((x) => [x.value.kind, x.value.name]), [["deployments", "web"]], "detail asked");
  hangar.on({ type: "kdetail", ok: true, kind: "deployments", ns: "shop", name: "web", object: { metadata: { name: "web", namespace: "shop", labels: { app: "web" }, annotations: { "note": "x" } }, spec: { replicas: 3 } },
    yaml: "metadata:\n  name: web\n", events: [{ type: "Warning", reason: "BackOff", message: "Back-off restarting", count: 4 }] });
  eq([!drawer().hidden, drawer().querySelector(".kd-head h3").textContent], [true, "web"], "open");
  eq(drawer().querySelector('[data-kact="scale"]') !== null && drawer().querySelector("#kd-replicas").value, "3", "replicas read");
});
t("Scale sends the replicas it is set to, and Restart a restart", () => {
  sent.length = 0;
  drawer().querySelector("#kd-replicas").value = "5";
  drawer().querySelector('[data-kact="scale"]').click();
  eq(sent.filter((x) => x.type === "kres" && x.action === "scale").map((x) => [x.value.name, x.value.replicas]), [["web", 5]], "scaled");
  drawer().querySelector('[data-kact="restart"]').click();
  eq(sent.filter((x) => x.type === "kres" && x.action === "restart").map((x) => x.value.name), ["web"], "restarted");
});
t("Delete asks twice, then deletes and closes", () => {
  sent.length = 0;
  drawer().querySelector('[data-kact="delete"]').click();
  eq([sent.filter((x) => x.action === "delete").length, drawer().querySelector('[data-kact="delete"]').textContent.trim()], [0, "Confirm delete"], "armed");
  drawer().querySelector('[data-kact="delete"]').click();
  eq([sent.filter((x) => x.action === "delete").map((x) => [x.value.kind, x.value.name]), drawer().hidden], [[["deployments", "web"]], true], "deleted and closed");
});
t("the drawer's events and labels tabs show what the object carries", () => {
  rowNamed("deployments", "api").click();
  hangar.on({ type: "kdetail", ok: true, kind: "deployments", ns: "default", name: "api", object: { metadata: { name: "api", labels: { tier: "back" }, annotations: {} }, spec: { replicas: 1 } }, yaml: "kind: Deployment\n",
    events: [{ type: "Warning", reason: "BackOff", message: "Back-off restarting", count: 4 }] });
  drawer().querySelector('[data-ktab="events"]').click();
  eq(drawer().querySelector(".kd-events tbody").textContent.includes("Back-off restarting"), true, "event shown");
  drawer().querySelector('[data-ktab="labels"]').click();
  eq(drawer().textContent.includes("tier") && drawer().textContent.includes("back"), true, "label shown");
  drawer().querySelector('[data-kclose]').click();
});
t("a Secret shows its keys masked, reveals on request, and its YAML is read-only", () => {
  hangar.on({ type: "kres", kind: "secrets", columns: [{ key: "type", label: "Type" }, { key: "keys", label: "Keys" }], error: "", synced: true, items: [
    { ns: "shop", name: "db", state: "Opaque", tone: "", created: "2026-11-03T00:00:00Z", values: { type: "Opaque", keys: 2 }, labels: {} }] });
  show("secrets");
  rowsOf("secrets")[0].click();
  hangar.on({ type: "kdetail", ok: true, kind: "secrets", ns: "shop", name: "db", object: { metadata: { name: "db" }, data: { password: "aHVudGVyMg==", user: "YWRtaW4=" } }, yaml: "data:\n  password: aHVudGVyMg==\n" });
  eq(drawer().textContent.includes("hunter2"), false, "not shown while masked");
  eq(drawer().textContent.includes("••••••••"), true, "masked");
  drawer().querySelector("[data-kreveal]").click();
  eq(drawer().textContent.includes("hunter2"), true, "revealed");
  drawer().querySelector('[data-ktab="yaml"]').click();
  eq(drawer().querySelector("#kd-yaml").readOnly, true, "yaml read-only");
  eq(drawer().querySelector('[data-kact="apply"]'), null, "no apply for a secret");
  drawer().querySelector('[data-kclose]').click();
});
t("Apply sends the YAML and shows what the server said", () => {
  show("configmaps");
  hangar.on({ type: "kres", kind: "configmaps", columns: [{ key: "keys", label: "Keys" }], error: "", synced: true, items: [
    { ns: "shop", name: "app", state: "1 key", tone: "", created: "2026-11-04T00:00:00Z", values: { keys: 1 }, labels: {} }] });
  rowsOf("configmaps")[0].click();
  hangar.on({ type: "kdetail", ok: true, kind: "configmaps", ns: "shop", name: "app", object: { metadata: { name: "app" } }, yaml: "data:\n  a: b\n" });
  drawer().querySelector('[data-ktab="yaml"]').click();
  sent.length = 0;
  drawer().querySelector('[data-kact="apply"]').click();
  eq(sent.filter((x) => x.action === "apply").map((x) => x.value.yaml), ["data:\n  a: b\n"], "sent");
  hangar.on({ type: "kapply", ok: true, message: "ConfigMap/app applied" });
  eq(drawer().textContent.includes("ConfigMap/app applied"), true, "shown");
  hangar.on({ type: "kapply", ok: false, error: "the field is immutable" });
  eq(drawer().textContent.includes("the field is immutable"), true, "error shown");
  drawer().querySelector('[data-kclose]').click();
});
t("a kind the cluster doesn't serve: a picture and a sentence, not the API's 404", () => {
  hangar.on({ type: "kres", kind: "ingressroutes", columns: [], error: "ApiError: 404 page not found", status: "missing", synced: false, items: [] });
  show("gatewayroutes");
  const c = $("content");
  eq([!!c.querySelector(".empty svg.art path"), /Not on this cluster/.test(c.textContent), /Gateway Routes aren't served/.test(c.textContent), c.textContent.includes("404"), !!c.querySelector(".kres-gone-detail")],
    [true, true, true, false, false], "missing");
});
t("a cluster that can't be reached says so, and keeps the error one click away", () => {
  hangar.on({ type: "kres", kind: "pvcs", columns: [], error: "kubectl got no answer in 30 s", status: "unreachable", synced: false, items: [] });
  show("pvcs");
  const c = $("content");
  eq([/Can't reach the cluster/.test(c.textContent), c.querySelector(".kres-gone-detail summary")?.textContent, c.querySelector(".kres-gone-detail code")?.textContent], [true, "Details", "kubectl got no answer in 30 s"], "unreachable");
});
t("an empty list shows its picture for the kind, not just a line", () => {
  hangar.on({ type: "kres", kind: "secrets", columns: [], error: "", status: "", synced: true, items: [] });
  show("secrets");
  const c = $("content");
  eq([!!c.querySelector(".empty svg.art path"), c.querySelector(".empty h3")?.textContent, c.querySelector(".empty path")?.getAttribute("d") === PH.lock], [true, "Nothing here yet.", true], "empty");
});
t("a stopped Kubernetes says it isn't running", () => {
  hangar.on({ type: "kres", kind: "pvcs", columns: [], error: "Kubernetes isn't running", status: "stopped", synced: false, items: [] });
  show("pvcs");
  eq([/Kubernetes isn't running/.test($("content").textContent), !!$("content").querySelector(".kres-gone-detail")], [true, false], "stopped");
});
report(R);
