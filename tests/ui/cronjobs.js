// CronJobs in the Kubernetes section: a nav entry under Workloads, a list with its own columns (schedule, last run,
// active runs, images), and its state (Scheduled, Running, Suspended, Never run) as the summary gives it.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const cols = [{ key: "schedule", label: "Schedule" }, { key: "last", label: "Last run" }, { key: "active", label: "Active" }, { key: "images", label: "Images" }];
hangar.on({ type: "kres", kind: "cronjobs", columns: cols, error: "", synced: true, items: [
  { ns: "ops", name: "nightly", state: "Scheduled", tone: "ok", created: "2026-11-20T10:00:00Z", values: { schedule: "0 2 * * *", last: "2026-11-28T02:00:00Z", active: 0, images: "backup:1" }, labels: {} },
  { ns: "ops", name: "weekly", state: "Suspended", tone: "", created: "2026-11-21T10:00:00Z", values: { schedule: "0 4 * * 0", last: "", active: 0, images: "report:2" }, labels: {} }] });
show("cronjobs");
t("the nav lists CronJobs under Workloads, after Jobs", () => {
  const b = document.querySelector('nav [data-view="cronjobs"]');
  eq([!!b, b?.closest("section")?.dataset.navgrp, b?.previousElementSibling?.dataset.view], [true, "kubernetes/workloads", "jobs"], "nav");
});
t("the page is titled CronJobs, with a row per cron job and its own columns", () => {
  const head = [...document.querySelectorAll('table[data-view="cronjobs"] thead th')].map((x) => x.textContent.trim());
  const rows = [...document.querySelectorAll('table[data-view="cronjobs"] tbody tr')].map((r) => r.children[0].textContent.trim());
  eq([$("title").textContent, head.includes("Schedule"), head.includes("Last run"), head.includes("Active"), rows], ["CronJobs", true, true, true, ["nightly", "weekly"]], "page");
});
t("a cron job shows its schedule and its state", () => {
  const r = [...document.querySelectorAll('table[data-view="cronjobs"] tbody tr')].find((x) => x.textContent.includes("nightly"));
  eq([r.textContent.includes("0 2 * * *"), r.querySelector(".kstate")?.textContent.trim()], [true, "Scheduled"], "row");
});
report(R);
