// The Activity Monitor: the guest's figures as cards, each container's CPU and network rates from two samples taken
// apart, the table sorted by CPU, a Linux machine named as one, and Kill asking twice before it acts.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const cells = () => [...document.querySelectorAll(".actmon tbody tr")];
const cards = () => [...document.querySelectorAll(".actmon-card .v")].map((v) => v.textContent);

// A machine beside the fixture's containers: a Linux machine is a container labelled dev.hangar.machine.
const machine = { Id: "m1", Names: ["/machine-dev"], Image: "ubuntu:24.04", State: "running", Status: "Up 1 hour", Created: Date.now() / 1000 - 3600, Ports: [], Labels: { "dev.hangar.machine": "dev" } };
hangar.on({ type: "lists", containers: [...ui.containers, machine], images: [], volumes: [], networks: [] });

// Two samples two seconds apart: the guest's totals and each container's counters grow by k times a step.
const vmAt = (k) => ({ cpus: 4, cpu_busy_ticks: 100 + 50 * k, cpu_total_ticks: 1000 + 200 * k, mem_total_kib: 8 * 1048576, mem_used_kib: 2 * 1048576,
  mem_available_kib: 6 * 1048576, mem_stall: 0, oom_kills: 0, uptime_ns: 1e9, disk_read_bytes: 2e6 * k, disk_write_bytes: 0, net_rx_bytes: 2000 * k, net_tx_bytes: 0 });
const ctr = (id, k, cpuUsec, rx) => ({ id, cpu_usage_usec: cpuUsec * k, mem_bytes: 200e6, mem_max: 0, pids: 3, online_cpus: 4, rx_bytes: rx * k, tx_bytes: 0, io_read_bytes: 0, io_write_bytes: 0 });
const sampleAt = (k) => ({ type: "activity", ok: true, sample: { at_ms: 1000 + 2000 * k, vm: vmAt(k), containers: [ctr("a1", k, 1e6, 1000), ctr("m1", k, 4e5, 0), ctr("a2", k, 0, 0)] } });

hangar.on(sampleAt(0));
sent.length = 0;
show("activity");
t("opening the monitor asks the host for a sample", () => {
  eq(sent.some((x) => x.type === "activity"), true, "asked");
});
hangar.on(sampleAt(1));
t("the cards read the guest: CPU, memory, disk and network", () => {
  eq(cards(), ["25%", "25%", "1.0 MB/s", "1.0 KB/s"], "cards");
});
t("the table is sorted by CPU, busiest first, and names each container", () => {
  eq(cells().map((r) => r.querySelector(".name span").textContent), ["web", "machine-dev", "api"], "order");
  eq(cells().map((r) => r.children[2].textContent), ["12.5%", "5.0%", "0.0%"], "CPU per container, as a share of the VM's CPUs");
});
t("a container labelled as a Linux machine says so", () => {
  eq(cells()[1].children[1].textContent, "Linux machine", "kind");
  eq(cells()[0].children[1].textContent, "Container", "kind of a plain container");
});
t("Kill asks twice: the first press only arms it", () => {
  sent.length = 0;
  document.querySelector('[data-actn="kill"][data-actid="a1"]').click();
  eq([sent.filter((x) => x.type === "container").length, document.querySelector('[data-actn="kill"][data-actid="a1"]').textContent.trim()], [0, "Confirm kill"], "armed, nothing sent");
});
t("the second press kills the container", () => {
  sent.length = 0;
  document.querySelector('[data-actn="kill"][data-actid="a1"]').click();
  eq(sent.filter((x) => x.type === "container").map((x) => [x.action, x.id]), [["kill", "a1"]], "sent");
});
t("Restart sends the restart at once", () => {
  sent.length = 0;
  document.querySelector('[data-actn="restart"][data-actid="m1"]').click();
  eq(sent.filter((x) => x.type === "container").map((x) => [x.action, x.id]), [["restart", "m1"]], "sent");
});
t("a failed sample says why, and the last figures stay", () => {
  hangar.on({ type: "activity", ok: false, error: "the guest is busy" });
  eq([$("content").textContent.includes("the guest is busy"), cells().length], [true, 3], "error shown, table kept");
  hangar.on(sampleAt(2));
  eq($("content").textContent.includes("the guest is busy"), false, "cleared by the next sample");
});
t("pods group by namespace, and each list is busiest first", () => {
  hangar.on({ type: "k8stop", ok: true, pods: [{ ns: "default", name: "web-1", cpu_m: 12, mem: 40 * 1048576 }, { ns: "kube-system", name: "coredns", cpu_m: 300, mem: 1073741824 }, { ns: "default", name: "db-0", cpu_m: 30, mem: 2 * 1048576 }] });
  const rowsOf = (view) => [...document.querySelectorAll(`table[data-view="${view}"] tbody tr`)].map((r) => [...r.children].map((c) => c.textContent.trim()));
  eq(rowsOf("actns").map((r) => r.slice(0, 3)), [["kube-system", "1", "300m"], ["default", "2", "42m"]], "namespaces");
  eq(rowsOf("actpods").map((r) => r[1]), ["coredns", "db-0", "web-1"], "pods");
});
t("a pod's restart deletes it, and asks twice first", () => {
  sent.length = 0;
  document.querySelector('[data-actn="podrestart"][data-actid="default/web-1"]').click();
  eq(sent.filter((x) => x.type === "k8s").length, 0, "armed only");
  document.querySelector('[data-actn="podrestart"][data-actid="default/web-1"]').click();
  eq(sent.filter((x) => x.type === "k8s").map((x) => [x.action, x.value]), [["delete", { ns: "default", pod: "web-1" }]], "deleted");
});
t("without Kubernetes running, the pods say so", () => {
  hangar.on({ type: "k8stop", ok: false, error: "Kubernetes isn't running" });
  eq($("content").textContent.includes("Kubernetes isn't running"), true, "noted");
});
report(R);
