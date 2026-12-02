//! `hangar network`: virtual networks and the devices on them. A network is a
//! Docker network whose kind is in its labels (nat, bridge, host-only, vlan,
//! vxlan). A VLAN or VXLAN network also has a link in the guest, which the
//! daemon makes with netlink. A device is a container from a template: a
//! router (FRRouting), a switch (Open vSwitch) or a firewall and WAN emulator
//! (nftables and tc netem). Everything goes through the engine's own API.

use std::io;
use std::net::Ipv4Addr;

use serde_json::{Value, json};

use crate::client;
use crate::machine;

pub(crate) const KIND: &str = "dev.hangar.lab.kind";
pub(crate) const VLAN: &str = "dev.hangar.lab.vlan";
pub(crate) const PARENT: &str = "dev.hangar.lab.parent";
pub(crate) const VNI: &str = "dev.hangar.lab.vni";
pub(crate) const REMOTE: &str = "dev.hangar.lab.remote";
pub(crate) const DEVICE: &str = "dev.hangar.lab-device";
pub(crate) const DHCP_FOR: &str = "dev.hangar.lab.dhcp-for";

/// Images the templates and DHCP run. Both are public: FRRouting publishes
/// its release images on Quay, and Alpine is on Docker Hub.
const FRR_IMAGE: &str = "quay.io/frrouting/frr:10.3.0";
const ALPINE_IMAGE: &str = "alpine:3.22";
/// The VXLAN UDP port the IANA assigned.
const VXLAN_PORT: u16 = 4789;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A bridge with NAT out of the VM: the default kind.
    Nat,
    /// A bridge that routes, without NAT.
    Bridge,
    /// A bridge with no way out of the VM at all.
    HostOnly,
    /// An 802.1Q VLAN segment: a bridge joined to a tagged sub-interface of the uplink.
    Vlan,
    /// A VXLAN segment: a bridge joined to a VXLAN device, peered with `remote`.
    Vxlan,
}

impl Kind {
    pub(crate) fn parse(s: &str) -> io::Result<Kind> {
        Ok(match s {
            "nat" => Kind::Nat,
            "bridge" => Kind::Bridge,
            "host-only" => Kind::HostOnly,
            "vlan" => Kind::Vlan,
            "vxlan" => Kind::Vxlan,
            _ => return Err(io::Error::other("--kind is nat, bridge, host-only, vlan or vxlan")),
        })
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Kind::Nat => "nat",
            Kind::Bridge => "bridge",
            Kind::HostOnly => "host-only",
            Kind::Vlan => "vlan",
            Kind::Vxlan => "vxlan",
        }
    }

    /// A segment with a link in the guest, or with no way out of the VM: it is not Internal only when it NATs or routes.
    fn internal(self) -> bool {
        matches!(self, Kind::HostOnly | Kind::Vlan | Kind::Vxlan)
    }
}

/// What the user asked for a network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NetSpec {
    pub name: String,
    pub kind: Kind,
    pub subnet: Option<String>,
    pub gateway: Option<String>,
    /// A DHCP range (first, last) for the segment; needs a subnet.
    pub dhcp: Option<(String, String)>,
    pub vlan: Option<u16>,
    /// The guest interface a VLAN tags (eth0 by default).
    pub parent: String,
    pub vni: Option<u32>,
    pub remote: Option<String>,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !name.starts_with('-')
}

fn cidr(s: &str) -> bool {
    let Some((ip, prefix)) = s.split_once('/') else { return false };
    ip.parse::<Ipv4Addr>().is_ok() && prefix.parse::<u8>().is_ok_and(|p| p <= 32)
}

fn ip(s: &str) -> bool {
    s.parse::<Ipv4Addr>().is_ok()
}

impl NetSpec {
    /// The spec as the window or the command line gave it, checked before anything is made.
    pub(crate) fn check(&self) -> io::Result<()> {
        if !valid_name(&self.name) {
            return Err(io::Error::other("a network name is letters, digits and dashes"));
        }
        if let Some(s) = &self.subnet {
            if !cidr(s) {
                return Err(io::Error::other(format!("{s} is not a subnet like 10.10.0.0/24")));
            }
        }
        if let Some(g) = &self.gateway {
            if !ip(g) {
                return Err(io::Error::other(format!("{g} is not an address")));
            }
        }
        if let Some((a, b)) = &self.dhcp {
            if self.subnet.is_none() || !ip(a) || !ip(b) {
                return Err(io::Error::other("--dhcp is a range of addresses in the subnet, like 10.10.0.20-10.10.0.99"));
            }
        }
        match self.kind {
            Kind::Vlan => {
                let id = self.vlan.ok_or_else(|| io::Error::other("a VLAN network needs --vlan ID (1 to 4094)"))?;
                if !(1..=4094).contains(&id) || self.parent.is_empty() || !self.parent.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    return Err(io::Error::other("--vlan is 1 to 4094, and --parent a guest interface such as eth0"));
                }
            }
            Kind::Vxlan => {
                let vni = self.vni.ok_or_else(|| io::Error::other("a VXLAN network needs --vni (1 to 16777215)"))?;
                if !(1..=16_777_215).contains(&vni) {
                    return Err(io::Error::other("--vni is 1 to 16777215"));
                }
                if let Some(r) = &self.remote {
                    if !ip(r) {
                        return Err(io::Error::other("--remote is the peer's address"));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// `response.ok()` or its error text, as the engine words it.
fn ok(r: io::Result<client::Response>) -> io::Result<client::Response> {
    let r = r?;
    if r.ok() { Ok(r) } else { Err(io::Error::other(r.error())) }
}

fn urlish(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The guest link a VLAN or VXLAN network needs: its name, what it carries.
fn link_body(spec: &NetSpec, bridge: &str) -> Value {
    match spec.kind {
        Kind::Vlan => {
            let id = spec.vlan.unwrap_or(0);
            json!({"name": format!("{}.{id}", spec.parent), "master": bridge, "parent": spec.parent, "kind": "vlan", "id": id})
        }
        _ => {
            let vni = spec.vni.unwrap_or(0);
            json!({"name": format!("kvx{vni}"), "master": bridge, "kind": "vxlan", "vni": vni, "local": "0.0.0.0",
                "remote": spec.remote.clone().unwrap_or_else(|| "0.0.0.0".into()), "port": VXLAN_PORT})
        }
    }
}

/// The guest link's name for a network that has one, as `remove` deletes it.
fn link_name(kind: &str, labels: &Value) -> Option<String> {
    match kind {
        "vlan" => Some(format!("{}.{}", labels[PARENT].as_str().unwrap_or("eth0"), labels[VLAN].as_str().unwrap_or("0"))),
        "vxlan" => Some(format!("kvx{}", labels[VNI].as_str().unwrap_or("0"))),
        _ => None,
    }
}

/// Makes a virtual network: the Docker network, its guest link if it has one,
/// and its DHCP server if it has a range. A failure takes back what it made.
pub(crate) fn create(spec: &NetSpec) -> io::Result<String> {
    spec.check()?;
    let mut options = json!({});
    if spec.kind == Kind::Bridge {
        options["com.docker.network.bridge.enable_ip_masquerade"] = "false".into();
    }
    let mut labels = json!({(KIND): spec.kind.label()});
    if let Some(v) = spec.vlan {
        labels[VLAN] = v.to_string().into();
        labels[PARENT] = spec.parent.clone().into();
    }
    if let Some(v) = spec.vni {
        labels[VNI] = v.to_string().into();
    }
    if let Some(r) = &spec.remote {
        labels[REMOTE] = r.clone().into();
    }
    let mut ipam = json!({"Driver": "default"});
    if let Some(subnet) = &spec.subnet {
        let mut config = json!({"Subnet": subnet});
        if let Some(g) = &spec.gateway {
            config["Gateway"] = g.clone().into();
        }
        ipam["Config"] = json!([config]);
    }
    let body = json!({"Name": spec.name, "Driver": "bridge", "Internal": spec.kind.internal(), "IPAM": ipam, "Options": options, "Labels": labels});
    let created = ok(client::request("POST", "/networks/create", Some(&body)))?;
    let id = serde_json::from_slice::<Value>(&created.body).ok().and_then(|v| v["Id"].as_str().map(str::to_owned)).unwrap_or_default();
    let rollback = |e: io::Error| {
        let _ = client::request("DELETE", &format!("/networks/{}", urlish(&spec.name)), None);
        e
    };
    if matches!(spec.kind, Kind::Vlan | Kind::Vxlan) {
        let bridge = bridge_of(&spec.name).map_err(rollback)?;
        let link = link_body(spec, &bridge);
        if let Err(e) = ok(client::request("POST", "/hangar/lab/links", Some(&link))) {
            return Err(rollback(e));
        }
    }
    if let Some((first, last)) = &spec.dhcp {
        let gateway = spec.gateway.clone().unwrap_or_else(|| first_host(spec.subnet.as_deref().unwrap_or("")));
        if let Err(e) = start_dhcp(&spec.name, first, last, &gateway) {
            let _ = remove(&spec.name);
            return Err(e);
        }
    }
    Ok(id)
}

/// The first host address of a subnet, which the bridge takes when none was given.
fn first_host(subnet: &str) -> String {
    let net = subnet.split('/').next().unwrap_or("").parse::<Ipv4Addr>().map(u32::from).unwrap_or(0);
    Ipv4Addr::from(net + 1).to_string()
}

/// The bridge a Docker network runs on, from its options.
fn bridge_of(name: &str) -> io::Result<String> {
    let v = client::get(&format!("/networks/{}", urlish(name)))?;
    v["Options"]["com.docker.network.bridge.name"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other(format!("the engine did not say which bridge {name} uses")))
}

/// The DHCP server of a network: dnsmasq in a small container on it, which
/// hands out addresses from the range and names the gateway.
fn start_dhcp(net: &str, first: &str, last: &str, gateway: &str) -> io::Result<()> {
    machine::ensure_machine_image_with(&machine::parse_machine_image(ALPINE_IMAGE), client::request, |_| {}).ok();
    let cmd = format!(
        "apk add -q dnsmasq && exec dnsmasq -k --interface=eth0 --bind-interfaces --dhcp-range={first},{last},12h --dhcp-option=3,{gateway}"
    );
    let name = format!("kiri-dhcp-{net}");
    let body = json!({"Image": ALPINE_IMAGE, "Cmd": ["sh", "-c", cmd], "Labels": {(DHCP_FOR): net},
        "HostConfig": {"NetworkMode": net, "CapAdd": ["NET_ADMIN", "NET_RAW"], "RestartPolicy": {"Name": "unless-stopped"}}});
    ok(client::request("POST", &format!("/containers/create?name={name}"), Some(&body)))?;
    ok(client::request("POST", &format!("/containers/{name}/start"), None))?;
    Ok(())
}

/// Takes a virtual network away: its guest link first (the bridge is still
/// there for it), its DHCP server, then the network.
pub(crate) fn remove(name: &str) -> io::Result<()> {
    let net = client::get(&format!("/networks/{}", urlish(name)))?;
    let labels = &net["Labels"];
    let kind = labels[KIND].as_str().unwrap_or("");
    if let Some(link) = link_name(kind, labels) {
        ok(client::request("DELETE", &format!("/hangar/lab/links/{link}"), None))?;
    }
    let _ = client::request("DELETE", &format!("/containers/kiri-dhcp-{name}?force=1&v=1"), None);
    ok(client::request("DELETE", &format!("/networks/{}", urlish(name)), None))?;
    Ok(())
}

/// The virtual networks and the plain Docker ones, with their kind and what is on them.
pub(crate) fn networks() -> io::Result<Value> {
    let nets = client::get("/networks")?;
    let rows: Vec<Value> = nets
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| !matches!(n["Name"].as_str(), Some("host" | "none")))
        .map(|n| {
            let labels = &n["Labels"];
            let kind = labels[KIND].as_str().unwrap_or(if n["Internal"].as_bool() == Some(true) { "host-only" } else { "nat" });
            json!({
                "name": n["Name"], "id": n["Id"], "kind": kind,
                "subnet": n["IPAM"]["Config"][0]["Subnet"], "gateway": n["IPAM"]["Config"][0]["Gateway"],
                "vlan": labels[VLAN], "parent": labels[PARENT], "vni": labels[VNI], "remote": labels[REMOTE],
                "dhcp": labels.get(DHCP_FOR).is_some() || client::get(&format!("/containers/kiri-dhcp-{}/json", n["Name"].as_str().unwrap_or(""))).is_ok(),
                "containers": n["Containers"].as_object().map_or(0, |c| c.len()),
            })
        })
        .collect();
    Ok(json!(rows))
}

/// Connects a container to a network, at `ip` when one is given.
pub(crate) fn connect(net: &str, container: &str, addr: Option<&str>) -> io::Result<()> {
    let mut body = json!({"Container": container});
    if let Some(a) = addr {
        if !ip(a) {
            return Err(io::Error::other(format!("{a} is not an address")));
        }
        body["EndpointConfig"] = json!({"IPAMConfig": {"IPv4Address": a}});
    }
    ok(client::request("POST", &format!("/networks/{}/connect", urlish(net)), Some(&body)))?;
    Ok(())
}

pub(crate) fn disconnect(net: &str, container: &str) -> io::Result<()> {
    ok(client::request("POST", &format!("/networks/{}/disconnect", urlish(net)), Some(&json!({"Container": container, "Force": false}))))?;
    Ok(())
}

/// A device template: its image, what it runs, and what it needs to do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Template {
    Router,
    Switch,
    Firewall,
}

impl Template {
    pub(crate) fn parse(s: &str) -> io::Result<Template> {
        Ok(match s {
            "router" => Template::Router,
            "switch" => Template::Switch,
            "firewall" => Template::Firewall,
            _ => return Err(io::Error::other("the device is router, switch or firewall")),
        })
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Template::Router => "router",
            Template::Switch => "switch",
            Template::Firewall => "firewall",
        }
    }

    fn image(self) -> &'static str {
        match self {
            Template::Router => FRR_IMAGE,
            Template::Switch | Template::Firewall => ALPINE_IMAGE,
        }
    }

    /// What the device runs. A router turns on the routing daemons it needs
    /// (vtysh is its CLI); a switch is a layer-2 Open vSwitch whose ports
    /// are the device's interfaces (they carry no addresses); a firewall
    /// forwards between its interfaces, with nftables and tc netem to shape it.
    fn cmd(self) -> String {
        match self {
            Template::Router => "printf 'zebra=yes\\nbgpd=yes\\nospfd=yes\\nripd=yes\\nstaticd=yes\\n' > /etc/frr/daemons && exec /sbin/tini -- /usr/lib/frr/docker-start".into(),
            Template::Switch => "apk add -q openvswitch && mkdir -p /etc/openvswitch /var/run/openvswitch && ovsdb-tool create /etc/openvswitch/conf.db /usr/share/openvswitch/vswitch.ovsschema && ovsdb-server --remote=punix:/var/run/openvswitch/db.sock --pidfile --detach && ovs-vsctl --no-wait init && ovs-vswitchd --pidfile --detach && ovs-vsctl --may-exist add-br br0 && while :; do for i in $(ls /sys/class/net | grep '^eth'); do ovs-vsctl --may-exist add-port br0 $i; done; sleep 2; done".into(),
            Template::Firewall => "apk add -q nftables iproute2 && nft add table ip hangar && nft add chain ip hangar forward '{ type filter hook forward priority 0 ; policy accept ; }' && exec sleep infinity".into(),
        }
    }
}

/// Makes a device from a template on the networks given, the first as its
/// own network and the rest connected after it starts.
pub(crate) fn create_device(name: &str, template: Template, networks: &[String]) -> io::Result<String> {
    if !valid_name(name) {
        return Err(io::Error::other("a device name is letters, digits and dashes"));
    }
    let first = networks.first().ok_or_else(|| io::Error::other("a device needs at least one --net"))?;
    let image = machine::parse_machine_image(template.image());
    machine::ensure_machine_image_with(&image, client::request, |_| {})?;
    let container = format!("hangar-dev-{name}");
    let body = json!({"Image": image.full, "Cmd": ["sh", "-c", template.cmd()], "Labels": {(DEVICE): template.label()},
        "HostConfig": {"NetworkMode": first, "CapAdd": ["NET_ADMIN", "NET_RAW", "SYS_ADMIN"], "RestartPolicy": {"Name": "unless-stopped"},
            // A firewall forwards between its interfaces; the engine sets this, as /proc/sys is read-only inside.
            "Sysctls": if template == Template::Firewall { json!({"net.ipv4.ip_forward": "1"}) } else { json!({}) }}});
    ok(client::request("POST", &format!("/containers/create?name={container}"), Some(&body)))?;
    for net in &networks[1..] {
        connect(net, &container, None)?;
    }
    ok(client::request("POST", &format!("/containers/{container}/start"), None))?;
    Ok(container)
}

/// The devices: containers made from a template, with the networks they are on.
pub(crate) fn devices() -> io::Result<Value> {
    let filter = format!("{{\"label\":[\"{DEVICE}\"]}}");
    let rows = client::get(&format!("/containers/json?all=1&filters={}", urlish(&filter)))?;
    Ok(rows
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let name = c["Names"][0].as_str().unwrap_or("").trim_start_matches('/').trim_start_matches("hangar-dev-").to_owned();
            json!({"name": name, "container": c["Id"], "template": c["Labels"][DEVICE], "state": c["State"], "status": c["Status"],
                "networks": c["NetworkSettings"]["Networks"].as_object().map_or_else(Vec::new, |n| n.keys().cloned().collect::<Vec<_>>())})
        })
        .collect::<Vec<_>>()
        .into())
}

/// Removes a device, its container and all.
pub(crate) fn remove_device(name: &str) -> io::Result<()> {
    if !valid_name(name) {
        return Err(io::Error::other("a device name is letters, digits and dashes"));
    }
    ok(client::request("DELETE", &format!("/containers/hangar-dev-{name}?force=1&v=1"), None))?;
    Ok(())
}

fn device_container(name: &str) -> String {
    format!("hangar-dev-{name}")
}

fn iface_ok(iface: &str) -> bool {
    iface.strip_prefix("eth").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Shapes a device's interface: delay and jitter (ms), loss (percent) and a
/// rate cap (kbit/s), as tc netem does. `clear` removes the shaping.
pub(crate) fn shape(device: &str, iface: &str, delay_ms: u32, jitter_ms: u32, loss: f64, rate_kbit: u32, clear: bool) -> io::Result<()> {
    if !iface_ok(iface) {
        return Err(io::Error::other("the interface is eth0, eth1 and so on"));
    }
    let c = device_container(device);
    let cmd = if clear {
        format!("tc qdisc del dev {iface} root 2>/dev/null; true")
    } else {
        let mut netem = String::new();
        if delay_ms > 0 {
            netem.push_str(&format!(" delay {delay_ms}ms"));
            if jitter_ms > 0 {
                netem.push_str(&format!(" {jitter_ms}ms"));
            }
        }
        if loss > 0.0 {
            netem.push_str(&format!(" loss {loss}%"));
        }
        if rate_kbit > 0 {
            netem.push_str(&format!(" rate {rate_kbit}kbit"));
        }
        if netem.is_empty() {
            return Err(io::Error::other("give --delay, --jitter, --loss or --rate (or --clear)"));
        }
        format!("tc qdisc replace dev {iface} root netem{netem}")
    };
    let (code, out) = client::exec(&c, &["sh", "-c", &cmd])?;
    if code != 0 {
        return Err(io::Error::other(out.trim().to_owned()));
    }
    Ok(())
}

/// A forwarding rule on a firewall device: traffic from `src` to `dst`
/// (CIDRs, `any` for none) is accepted or dropped, in the order added.
pub(crate) fn firewall(device: &str, allow: bool, src: &str, dst: &str) -> io::Result<()> {
    let term = |what: &str, v: &str| -> io::Result<String> {
        if v == "any" {
            Ok(String::new())
        } else if cidr(v) {
            Ok(format!(" ip {what} {v}"))
        } else {
            Err(io::Error::other(format!("{v} is not a subnet like 10.0.0.0/24, or any")))
        }
    };
    let rule = format!("nft add rule ip hangar forward{}{} {}", term("saddr", src)?, term("daddr", dst)?, if allow { "accept" } else { "drop" });
    let (code, out) = client::exec(&device_container(device), &["sh", "-c", &rule])?;
    if code != 0 {
        return Err(io::Error::other(out.trim().to_owned()));
    }
    Ok(())
}

/// `hangar network …`, from the command line. The window uses the same functions.
pub(crate) fn run(args: &[String]) -> io::Result<()> {
    let flag = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let all = |f: &str| args.windows(2).filter(|w| w[0] == f).map(|w| w[1].clone()).collect::<Vec<_>>();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("create") => {
            let spec = NetSpec {
                name: arg(1),
                kind: Kind::parse(&flag("--kind").unwrap_or_else(|| "nat".into()))?,
                subnet: flag("--subnet"),
                gateway: flag("--gateway"),
                dhcp: flag("--dhcp").and_then(|r| r.split_once('-').map(|(a, b)| (a.to_owned(), b.to_owned()))),
                vlan: flag("--vlan").and_then(|v| v.parse().ok()),
                parent: flag("--parent").unwrap_or_else(|| "eth0".into()),
                vni: flag("--vni").and_then(|v| v.parse().ok()),
                remote: flag("--remote"),
            };
            create(&spec)?;
            println!("network {} ({}) is made", spec.name, spec.kind.label());
            Ok(())
        }
        Some("ls" | "list") => {
            for n in networks()?.as_array().into_iter().flatten() {
                println!("{:<18} {:<10} {}", n["name"].as_str().unwrap_or(""), n["kind"].as_str().unwrap_or(""), n["subnet"].as_str().unwrap_or("-"));
            }
            Ok(())
        }
        Some("rm" | "remove") => remove(&arg(1)).map(|()| println!("removed network {}", arg(1))),
        Some("connect") => connect(&arg(1), &arg(2), flag("--ip").as_deref()),
        Some("disconnect") => disconnect(&arg(1), &arg(2)),
        Some("device") => match args.get(1).map(String::as_str) {
            Some("add") => {
                let t = Template::parse(&arg(2))?;
                create_device(&arg(3), t, &all("--net")).map(|c| println!("device {c} is running"))
            }
            Some("ls" | "list") => {
                for d in devices()?.as_array().into_iter().flatten() {
                    println!("{:<18} {:<10} {}", d["name"].as_str().unwrap_or(""), d["template"].as_str().unwrap_or(""), d["state"].as_str().unwrap_or(""));
                }
                Ok(())
            }
            Some("rm") => remove_device(&arg(2)),
            _ => Err(io::Error::other(USAGE)),
        },
        Some("shape") => {
            let clear = args.iter().any(|a| a == "--clear");
            let num = |f: &str| flag(f).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            shape(&arg(1), &arg(2), num("--delay") as u32, num("--jitter") as u32, num("--loss"), num("--rate") as u32, clear)
        }
        Some("firewall") => {
            let allow = match arg(2).as_str() {
                "allow" => true,
                "deny" => false,
                _ => return Err(io::Error::other("firewall DEVICE allow|deny --src CIDR|any --dst CIDR|any")),
            };
            firewall(&arg(1), allow, &flag("--src").unwrap_or_else(|| "any".into()), &flag("--dst").unwrap_or_else(|| "any".into()))
        }
        _ => Err(io::Error::other(USAGE)),
    }
}

pub(crate) const USAGE: &str = "usage: hangar network create NAME [--kind nat|bridge|host-only|vlan|vxlan] [--subnet CIDR] [--gateway IP] [--dhcp A-B]\n                     [--vlan ID --parent eth0] [--vni N --remote IP]\n       hangar network ls | rm NAME | connect NET CONTAINER [--ip IP] | disconnect NET CONTAINER\n       hangar network device add router|switch|firewall NAME --net NET [--net NET]… | device ls | device rm NAME\n       hangar network shape DEVICE eth1 [--delay MS] [--jitter MS] [--loss PCT] [--rate KBIT] | --clear\n       hangar network firewall DEVICE allow|deny [--src CIDR|any] [--dst CIDR|any]";

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: Kind) -> NetSpec {
        NetSpec { name: "lab".into(), kind, subnet: Some("10.10.0.0/24".into()), gateway: None, dhcp: None, vlan: None, parent: "eth0".into(), vni: None, remote: None }
    }

    #[test]
    fn a_network_is_checked_before_anything_is_made() {
        assert!(spec(Kind::Nat).check().is_ok());
        assert!(NetSpec { name: "bad name".into(), ..spec(Kind::Nat) }.check().unwrap_err().to_string().contains("letters"));
        assert!(NetSpec { subnet: Some("10.10.0.0".into()), ..spec(Kind::Nat) }.check().is_err());
        assert!(NetSpec { dhcp: Some(("10.10.0.20".into(), "10.10.0.99".into())), subnet: None, ..spec(Kind::Nat) }.check().is_err(), "a DHCP range needs a subnet");
    }

    #[test]
    fn a_vlan_needs_an_id_in_range_and_a_vxlan_a_vni() {
        assert!(NetSpec { vlan: Some(100), ..spec(Kind::Vlan) }.check().is_ok());
        assert!(NetSpec { vlan: None, ..spec(Kind::Vlan) }.check().is_err());
        assert!(NetSpec { vlan: Some(5000), ..spec(Kind::Vlan) }.check().is_err());
        assert!(NetSpec { vni: Some(42), remote: Some("10.0.0.9".into()), ..spec(Kind::Vxlan) }.check().is_ok());
        assert!(NetSpec { vni: Some(0), ..spec(Kind::Vxlan) }.check().is_err());
        assert!(NetSpec { vni: Some(42), remote: Some("nope".into()), ..spec(Kind::Vxlan) }.check().is_err());
    }

    #[test]
    fn only_host_only_vlan_and_vxlan_segments_are_internal() {
        assert!(Kind::HostOnly.internal() && Kind::Vlan.internal() && Kind::Vxlan.internal());
        assert!(!Kind::Nat.internal() && !Kind::Bridge.internal());
    }

    #[test]
    fn a_vlan_link_is_named_after_its_parent_and_tag_and_a_vxlan_after_its_vni() {
        let vlan = link_body(&NetSpec { vlan: Some(100), ..spec(Kind::Vlan) }, "br-1");
        assert_eq!((vlan["name"].as_str(), vlan["master"].as_str(), vlan["kind"].as_str()), (Some("eth0.100"), Some("br-1"), Some("vlan")));
        let labels = json!({VLAN: "100", PARENT: "eth0"});
        assert_eq!(link_name("vlan", &labels).as_deref(), Some("eth0.100"));
        let vx = link_body(&NetSpec { vni: Some(42), remote: Some("10.0.0.9".into()), ..spec(Kind::Vxlan) }, "br-2");
        assert_eq!((vx["name"].as_str(), vx["remote"].as_str(), vx["port"].as_u64()), (Some("kvx42"), Some("10.0.0.9"), Some(4789)));
        assert_eq!(link_name("nat", &labels), None, "a NAT network has no link to remove");
    }

    #[test]
    fn a_dhcp_server_names_the_first_host_when_no_gateway_is_given() {
        assert_eq!(first_host("10.10.0.0/24"), "10.10.0.1");
        assert_eq!(first_host("192.168.7.0/24"), "192.168.7.1");
    }

    #[test]
    fn a_device_template_names_its_image_and_what_it_runs() {
        assert_eq!(Template::Router.image(), FRR_IMAGE);
        assert_eq!(Template::Switch.image(), ALPINE_IMAGE);
        assert!(Template::Router.cmd().contains("bgpd=yes"));
        assert!(Template::Switch.cmd().contains("ovs-vsctl"));
        assert!(Template::Firewall.cmd().contains("nft add table"));
        assert!(Template::parse("toaster").is_err());
    }

    #[test]
    fn shaping_and_rules_refuse_bad_input_before_reaching_the_device() {
        assert!(shape("r1", "lo", 10, 0, 0.0, 0, false).unwrap_err().to_string().contains("eth0"));
        assert!(shape("r1", "eth1", 0, 0, 0.0, 0, false).unwrap_err().to_string().contains("--delay"));
        assert!(firewall("fw", true, "10.0.0.0/8", "not-a-net").unwrap_err().to_string().contains("subnet"));
        assert!(Kind::parse("ring").is_err());
    }
}
