//! The page's virtual networks and devices (`hangar network`'s functions, from
//! the window): an action runs, then the lists are sent again, so the page
//! shows the result. A failure goes as a notice the page can say.

use serde_json::{Value, json};

use crate::lab::{self, Kind, NetSpec, Template};

/// Runs the action the page asked for and returns the event to send: the
/// lists (`{type, ok, networks, devices}`), or the error that stopped it.
pub fn event(action: &str, value: &Value) -> String {
    let text = |k: &str| value[k].as_str().unwrap_or("").trim().to_owned();
    let opt = |k: &str| Some(text(k)).filter(|s| !s.is_empty());
    let result: std::io::Result<()> = match action {
        "create_network" => {
            let spec = NetSpec {
                name: text("name"),
                kind: Kind::parse(&text("kind")).unwrap_or(Kind::Nat),
                subnet: opt("subnet"),
                gateway: opt("gateway"),
                dhcp: opt("dhcp").and_then(|r| r.split_once('-').map(|(a, b)| (a.trim().to_owned(), b.trim().to_owned()))),
                vlan: opt("vlan").and_then(|v| v.parse().ok()),
                parent: opt("parent").unwrap_or_else(|| "eth0".into()),
                vni: opt("vni").and_then(|v| v.parse().ok()),
                remote: opt("remote"),
            };
            lab::create(&spec).map(|_| ())
        }
        "remove_network" => lab::remove(&text("name")),
        "create_device" => {
            let nets: Vec<String> = value["networks"].as_array().map_or_else(Vec::new, |a| a.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect());
            Template::parse(&text("template")).and_then(|t| lab::create_device(&text("name"), t, &nets)).map(|_| ())
        }
        "remove_device" => lab::remove_device(&text("name")),
        "connect" => lab::connect(&text("net"), &text("container"), opt("ip").as_deref()),
        "disconnect" => lab::disconnect(&text("net"), &text("container")),
        "shape" => {
            let num = |k: &str| value[k].as_f64().or_else(|| text(k).parse().ok()).unwrap_or(0.0);
            lab::shape(&text("device"), &text("iface"), num("delay") as u32, num("jitter") as u32, num("loss"), num("rate") as u32, value["clear"].as_bool() == Some(true))
        }
        "firewall" => lab::firewall(&text("device"), text("verdict") == "allow", &opt("src").unwrap_or_else(|| "any".into()), &opt("dst").unwrap_or_else(|| "any".into())),
        "list" => Ok(()),
        _ => Ok(()),
    };
    let mut event = json!({"type": "lab", "action": action});
    match result {
        Ok(()) => {
            event["ok"] = json!(true);
            match (lab::networks(), lab::devices()) {
                (Ok(n), Ok(d)) => {
                    event["networks"] = n;
                    event["devices"] = d;
                }
                (Err(e), _) | (_, Err(e)) => {
                    event["ok"] = json!(false);
                    event["error"] = json!(e.to_string());
                }
            }
        }
        Err(e) => {
            event["ok"] = json!(false);
            event["error"] = json!(e.to_string());
        }
    }
    event.to_string()
}
