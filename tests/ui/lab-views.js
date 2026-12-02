// Virtual networks, simulated devices and the topology: the lists the host sends are drawn, the topology's
// nodes are the containers and devices on the networks, and the forms send what was typed.
const R = [];
const t = (name, fn) => { try { fn(); R.push("PASS " + name); } catch (e) { R.push("FAIL " + name + ": " + e.message); } };
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(m + ": got " + JSON.stringify(a) + " want " + JSON.stringify(b)); };
const lists = { type: "lab", ok: true, action: "list",
  networks: [{ name: "bridge", kind: "nat", subnet: "172.17.0.0/16", gateway: "172.17.0.1", dhcp: false, containers: 2 },
    { name: "lab", kind: "vlan", subnet: "10.10.0.0/24", gateway: "10.10.0.1", vlan: "100", parent: "eth0", dhcp: true, containers: 3 }],
  devices: [{ name: "edge", container: "d1", template: "router", state: "running", status: "Up 1 hour", networks: ["lab"] },
    { name: "wan", container: "d2", template: "firewall", state: "exited", status: "Exited (0)", networks: ["lab"] }] };
hangar.on(lists);
const rows = (view) => [...document.querySelectorAll(`#content table[data-view="${view}"] tbody tr`)].map((r) => r.children[0].textContent.trim());

t("virtual networks list their kind, subnet and DHCP", () => {
  show("vnets");
  eq(rows("vnets"), ["bridge", "lab"], "networks");
  eq([...document.querySelectorAll('#content table[data-view="vnets"] tbody tr')][1].children[1].textContent.trim(), "VLAN", "kind");
});
t("the bridge network has no remove button; a user network does", () => {
  const [bridge, lab] = [...document.querySelectorAll('#content table[data-view="vnets"] tbody tr')];
  eq([bridge.querySelector("[data-lab-rm-net]"), !!lab.querySelector("[data-lab-rm-net]")], [null, true], "remove");
});
t("the new network form sends the kind and the fields typed", () => {
  show("vnets");
  document.querySelector('[data-lab-new="net"]').click();
  const f = document.querySelector(".labwiz form");
  f.elements.name.value = "dmz"; f.elements.kind.value = "vxlan"; f.elements.vni.value = "42"; f.elements.remote.value = "10.0.0.9";
  sent.length = 0;
  f.requestSubmit();
  const sentLab = sent.filter((x) => x.type === "lab");
  eq([sentLab[0].action, sentLab[0].value.name, sentLab[0].value.kind, sentLab[0].value.vni, sentLab[0].value.remote], ["create_network", "dmz", "vxlan", "42", "10.0.0.9"], "sent");
  eq(document.querySelector(".labwiz"), null, "closed");
});
t("simulated devices list their template and networks", () => {
  show("devices");
  eq(rows("devices"), ["edge", "wan"], "devices");
  eq(document.querySelector('[data-lab-shape="edge"]'), null, "a router has no shape");
  eq(!!document.querySelector('[data-lab-fw="wan"]'), true, "a firewall has firewall rules");
});
t("the topology draws each network, and what is on it", () => {
  show("topology");
  eq([...document.querySelectorAll(".topo-net text:first-of-type")].map((x) => x.textContent), ["bridge", "lab"], "networks");
  eq(document.querySelectorAll(".topo-node").length >= 2, true, "nodes");
  eq(document.querySelectorAll(".topo-svg line").length >= 2, true, "links");
});
report(R);
