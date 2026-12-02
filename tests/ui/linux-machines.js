// Linux machines: the list of machines (containers labelled as one), their actions, and the form that makes a new one
// with its limits, startup script, SSH agent and extra networks. Escape closes the form without sending anything.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const machine = { Id: "m1", Names: ["/machine-dev"], Image: "alpine:3.22", State: "running", Status: "Up 2 hours", Created: Date.now() / 1000 - 7200, Ports: [],
  Labels: { "dev.hangar.machine": "dev" }, NetworkSettings: { Networks: { bridge: {}, lab: {} } } };
hangar.on({ type: "lists", containers: [...ui.containers, machine], images: [], volumes: [], networks: [
  { Id: "n0", Name: "bridge", Driver: "bridge" }, { Id: "n1", Name: "lab", Driver: "bridge" }], });

t("the machines are listed with their image, state and networks", () => {
  show("machines");
  const rows = [...document.querySelectorAll('#content table[data-view="machines"] tbody tr')];
  eq(rows.map((r) => r.children[0].textContent.trim()), ["dev"], "one machine");
  eq([rows[0].children[1].textContent.trim(), rows[0].children[3].textContent.trim()], ["alpine:3.22", "bridge, lab"], "image and networks");
});
t("Stop and Restart send the container's action", () => {
  sent.length = 0;
  document.querySelector('[data-mact="stop"][data-mid="m1"]').click();
  document.querySelector('[data-mact="restart"][data-mid="m1"]').click();
  eq(sent.filter((x) => x.type === "container").map((x) => [x.action, x.id]), [["stop", "m1"], ["restart", "m1"]], "sent");
});
t("the new machine's form has the fields the host reads", () => {
  document.querySelector("#mach-new").click();
  const f = document.querySelector("#mwiz form");
  eq(["name", "distro", "cpus", "memory", "startup", "ssh_agent"].every((n) => f.elements[n]), true, "fields");
  eq([...f.elements.distro.options].map((o) => o.value), ["ubuntu", "debian", "alpine", "arch", "fedora", "rocky", "opensuse"], "distros");
  eq([...f.querySelectorAll('input[name="networks"]')].map((i) => i.value), ["lab"], "only user networks");
});
t("creating sends the form to the host, and the form goes away", () => {
  const f = document.querySelector("#mwiz form");
  f.elements.name.value = "dev2"; f.elements.distro.value = "alpine"; f.elements.cpus.value = "1.5"; f.elements.memory.value = "2g";
  f.elements.startup.value = "echo hi"; f.elements.ssh_agent.checked = true; f.querySelector('input[name="networks"]').checked = true;
  sent.length = 0;
  f.requestSubmit();
  eq(sent.filter((x) => x.type === "machine").map((x) => x.value), [{ name: "dev2", distro: "alpine", cpus: "1.5", memory: "2g", startup: "echo hi", ssh_agent: true, networks: ["lab"] }], "sent");
  eq($("mwiz"), null, "closed");
});
t("Escape closes the form without sending", () => {
  document.querySelector("#mach-new").click();
  sent.length = 0;
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  eq([$("mwiz"), sent.filter((x) => x.type === "machine").length], [null, 0], "closed, nothing sent");
});
t("with no machines, the list says so", () => {
  hangar.on({ type: "lists", containers: ui.containers.filter((c) => !c.Labels?.["dev.hangar.machine"]), images: [], volumes: [], networks: [] });
  show("machines");
  eq($("content").textContent.includes("No Linux machines yet"), true, "empty");
});
report(R);
