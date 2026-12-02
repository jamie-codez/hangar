// This round's pages: the overview's cards, a network's own page (containers and devices, add and remove), a
// container's Networks tab, the Workspace (files kept and run), the theme toggle in the top bar, the minimized VM
// card, and no Beta tags on Compose or USB.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const sendOf = (type, action) => sent.filter((x) => x.type === type && (action === undefined || x.action === action));
const web = { Id: "a1", Names: ["/web"], Image: "nginx:alpine", State: "running", Status: "Up 2 hours", Created: Date.now() / 1000 - 7200, Labels: {}, Ports: [],
  NetworkSettings: { Networks: { bridge: { IPAddress: "172.17.0.2", Gateway: "172.17.0.1" }, lab: { IPAddress: "10.10.0.2", Gateway: "10.10.0.1" } } } };
hangar.on({ type: "lists", containers: [web, ...ui.containers.filter((c) => c.Id !== "a1")], images: [], volumes: [], networks: [
  { Id: "n0", Name: "bridge", Driver: "bridge" }, { Id: "n1", Name: "lab", Driver: "bridge" }, { Id: "n2", Name: "dmz", Driver: "bridge" }] });
const labNets = { type: "lab", ok: true, action: "list", networks: [{ name: "lab", kind: "vlan", vlan: "100", parent: "eth0", subnet: "10.10.0.0/24", gateway: "10.10.0.1", dhcp: true, containers: 1 }],
  devices: [{ name: "edge", container: "d1", template: "router", state: "running", status: "Up", networks: ["lab"] }] };
hangar.on(labNets);

t("the overview shows a card for each part of Hangar, and Open goes there", () => {
  show("overview");
  eq(document.querySelectorAll(".ov-card").length >= 7, true, "cards");
  document.querySelector('.ov-card [data-goview="containers"]').click();
  eq(ui.view, "containers", "went to containers");
});
t("a network opens its own page: its containers and devices, with add and remove", () => {
  show("vnets");
  document.querySelector('tr[data-vnet-open="lab"]').click();
  eq([lab.open, !!document.querySelector("#vnet-add-c"), !!document.querySelector("#vnet-add-d")], ["lab", true, true], "page");
  eq(document.querySelector('[data-vnet-disc="a1"]') !== null, true, "web is on lab, so it can be taken off");
});
t("adding a container to the network sends the connect, with its address", () => {
  sent.length = 0;
  hangar.on({ type: "lists", containers: [web, { ...web, Id: "x9", Names: ["/api"], NetworkSettings: { Networks: { bridge: {} } } }], images: [], volumes: [], networks: [{ Id: "n0", Name: "bridge", Driver: "bridge" }, { Id: "n1", Name: "lab", Driver: "bridge" }, { Id: "n2", Name: "dmz", Driver: "bridge" }] });
  document.querySelector("#vnet-add-c").value = "x9";
  document.querySelector("#vnet-add-ip").value = "10.10.0.9";
  document.querySelector("[data-vnet-add]").click();
  eq(sendOf("lab", "connect").map((x) => x.value), [{ net: "lab", container: "x9", ip: "10.10.0.9" }], "sent");
  lab.open = null;
});
t("a container's Networks tab lists its networks, and can add it to another", () => {
  openDetail("a1"); setTab("networks");
  const rows = [...document.querySelectorAll('[data-view="cnets"] tbody tr')].map((r) => r.children[0].textContent.trim());
  eq(rows, ["bridge", "lab"], "its networks");
  eq([...document.querySelectorAll('[data-view="cnets-join"] tbody tr')].map((r) => r.children[0].textContent.trim()), ["dmz"], "networks it can join");
  sent.length = 0;
  const row = document.querySelector('[data-cnet-join="dmz"]').closest("tr");
  row.querySelector(".cnet-ip").value = "10.20.0.5";
  document.querySelector('[data-cnet-join="dmz"]').click();
  eq(sendOf("lab", "connect").map((x) => x.value), [{ net: "dmz", container: "a1", ip: "10.20.0.5" }], "joins dmz with its address");
  sent.length = 0;
  document.querySelector('[data-cnet-rm="lab"]').click();
  eq(sendOf("lab", "disconnect").map((x) => [x.value.net, x.value.container]), [["lab", "a1"]], "removed from lab");
});
t("the Workspace keeps files, opens one, saves it, and runs its action", () => {
  hangar.on({ type: "workspace", action: "list", ok: true, files: [{ name: "compose.yaml" }, { name: "main.tf" }] });
  hangar.on({ type: "workspace", action: "read", ok: true, name: "compose.yaml", text: "services:\n  web:\n    image: nginx\n" });
  show("workspace");
  eq([...document.querySelectorAll(".ws-file span")].map((s) => s.textContent), ["compose.yaml", "main.tf"], "files");
  eq(document.querySelector("#ws-text").value.includes("nginx"), true, "opened");
  sent.length = 0;
  document.querySelector("[data-wssave]").click();
  eq(sendOf("workspace", "write").map((x) => x.value.name), ["compose.yaml"], "saved");
  document.querySelector('[data-wsrun="compose-up"]').click();
  eq(sendOf("workspace", "run").map((x) => [x.value.name, x.value.cmd]), [["compose.yaml", "compose-up"]], "run");
});
t("the theme toggle sits in the top bar, between the search and the terminal", () => {
  const ids = [...document.querySelectorAll("#strip > *")].map((e) => e.id || e.className);
  const at = ids.indexOf("theme-toggle");
  eq([ids[at - 1], ids[at + 1]], ["gfind", "strip-term"], "neighbours");
  eq(document.querySelector("#docker-label #theme-toggle"), null, "no longer in the Docker heading");
});
t("the Linux VM card minimizes to one line, and the choice is saved", () => {
  sent.length = 0;
  document.querySelector("#vm-mini").click();
  eq([document.body.classList.contains("vm-mini"), sendOf("setpref").filter((x) => x.name === "vmMini").map((x) => x.value)], [true, [true]], "minimized and saved");
  document.querySelector("#vm-mini").click();
  eq(document.body.classList.contains("vm-mini"), false, "opened again");
});
t("Compose and USB carry no Beta tag", () => {
  eq([document.querySelector('nav button[data-view="compose"] .beta'), document.querySelector('nav button[data-view="usb"] .beta')], [null, null], "no tags");
});
report(R);
