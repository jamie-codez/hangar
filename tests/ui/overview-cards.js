// The overview's parts: Compose projects, simulated devices, USB devices in Hangar, the Kubernetes workloads
// (CronJobs among them), and the newest containers, each one click from its page.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const proj = (id, name, state, project) => ({ Id: id, Names: ["/" + name], Image: "nginx", State: state, Status: "Up", Created: Date.now() / 1000 - Number(id.slice(1)), Labels: { "com.docker.compose.project": project }, Ports: [], NetworkSettings: { Networks: {} } });
hangar.on({ type: "lists", containers: [proj("c1", "shop-web", "running", "shop"), proj("c2", "shop-db", "exited", "shop"), proj("c3", "blog", "running", "blog")], images: [], volumes: [], networks: [] });
hangar.on({ type: "usb", can: "attach", devices: [{ key: "k1", name: "Mouse", id: "1:2", state: "hangar" }, { key: "k2", name: "Stick", id: "3:4", state: "host" }] });
hangar.on({ type: "kres", kind: "cronjobs", columns: [], error: "", synced: true, items: [{ ns: "ops", name: "nightly", state: "Scheduled", tone: "ok", values: {}, labels: {} }] });
show("overview");
const cards = () => [...document.querySelectorAll(".ov-card")].filter((c) => !c.classList.contains("ov-recent"));
const card = (title) => cards().find((c) => c.querySelector(".ov-h span")?.textContent === title);
t("the overview has a card for Compose, with projects running out of all", () => {
  eq([card("Compose")?.querySelector(".ov-v").textContent.replace(/\s+/g, " ").trim()], ["2 / 2"], "compose");
});
t("a card for simulated devices, and one for USB devices in Hangar", () => {
  eq([!!card("Simulated devices"), card("USB")?.querySelector(".ov-v").textContent], [true, "1"], "cards");
});
t("a card for the Kubernetes workloads, counting the CronJobs", () => {
  eq([card("Workloads")?.querySelector(".ov-v").textContent, card("Workloads")?.querySelector(".ov-s").textContent], ["1", "CronJobs: 1"], "workloads");
});
t("the newest containers are listed, each opening its own page", () => {
  const rows = [...document.querySelectorAll(".ov-recent .ov-crow")];
  eq([rows.length, rows[0]?.dataset.detail], [3, "c1"], "recent");
  rows[1].click();
  eq([...document.querySelectorAll(".crumb span")].pop()?.textContent, "shop-db", "opened");
});
show("containers");
report(R);
