//! What a list row says about a Kubernetes object, from its JSON alone: the
//! name and namespace, a state (and how it reads: ok, warn or bad), and the
//! kind's own columns. Pure functions over `serde_json::Value`, so the tests
//! run on fixtures; nothing here talks to a cluster.
//!
//! A Secret's values are never read: its row shows the keys and the type.

use serde_json::{Value, json};

/// One column of a kind's list: the key its row value is under, and its heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
}

/// How a row's state reads: `ok` (green), `warn` (amber), `bad` (red), or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Bad,
    None,
}

impl Tone {
    fn word(self) -> &'static str {
        match self {
            Tone::Ok => "ok",
            Tone::Warn => "warn",
            Tone::Bad => "bad",
            Tone::None => "",
        }
    }
}

/// A row: where it is, its state, its own columns, and its labels (the
/// annotations are sent with the detail, not the list).
pub struct Row {
    pub ns: String,
    pub name: String,
    pub state: String,
    pub tone: Tone,
    pub created: Option<String>,
    pub values: Value,
    pub labels: Value,
}

impl Row {
    pub fn to_json(&self) -> Value {
        json!({
            "ns": self.ns, "name": self.name, "state": self.state, "tone": self.tone.word(),
            "created": self.created, "values": self.values, "labels": self.labels,
        })
    }
}

fn s<'a>(v: &'a Value, path: &[&str]) -> &'a str {
    path.iter().try_fold(v, |cur, k| cur.get(*k)).and_then(Value::as_str).unwrap_or("")
}

fn n(v: &Value, path: &[&str]) -> i64 {
    path.iter().try_fold(v, |cur, k| cur.get(*k)).and_then(Value::as_i64).unwrap_or(0)
}

fn list<'a>(v: &'a Value, path: &[&str]) -> &'a [Value] {
    path.iter().try_fold(v, |cur, k| cur.get(*k)).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// The condition `kind` with status "True", if the object has one.
fn condition(v: &Value, kind: &str) -> Option<String> {
    list(v, &["status", "conditions"]).iter().find(|c| s(c, &["type"]) == kind && s(c, &["status"]) == "True").map(|c| s(c, &["reason"]).to_owned())
}

/// Container images of a pod template, joined: `nginx, redis`.
fn images(v: &Value) -> String {
    list(v, &["spec", "template", "spec", "containers"]).iter().map(|c| s(c, &["image"])).collect::<Vec<_>>().join(", ")
}

fn labels_of(v: &Value) -> Value {
    v.pointer("/metadata/labels").cloned().unwrap_or_else(|| json!({}))
}

/// The row for `obj` of `kind`: the one this module knows the columns of.
pub fn row(kind: &str, obj: &Value) -> Row {
    let ns = s(obj, &["metadata", "namespace"]).to_owned();
    let name = s(obj, &["metadata", "name"]).to_owned();
    let created = obj.pointer("/metadata/creationTimestamp").and_then(Value::as_str).map(str::to_owned);
    let (state, tone, values) = match kind {
        "deployments" | "statefulsets" => {
            let want = n(obj, &["spec", "replicas"]);
            let ready = n(obj, &["status", "readyReplicas"]);
            let tone = if want == 0 { Tone::None } else if ready >= want { Tone::Ok } else if ready == 0 { Tone::Bad } else { Tone::Warn };
            let state = if want == 0 { "Scaled to 0".to_owned() } else if ready >= want { "Ready".to_owned() } else { format!("{ready}/{want} ready") };
            (state, tone, json!({"ready": format!("{ready}/{want}"), "images": images(obj)}))
        }
        "daemonsets" => {
            let want = n(obj, &["status", "desiredNumberScheduled"]);
            let ready = n(obj, &["status", "numberReady"]);
            let tone = if want == 0 { Tone::None } else if ready >= want { Tone::Ok } else if ready == 0 { Tone::Bad } else { Tone::Warn };
            let state = if want > 0 && ready >= want { "Ready".to_owned() } else { format!("{ready}/{want} ready") };
            (state, tone, json!({"ready": format!("{ready}/{want}"), "images": images(obj)}))
        }
        "jobs" => {
            let (state, tone) = if condition(obj, "Complete").is_some() {
                ("Complete".to_owned(), Tone::Ok)
            } else if condition(obj, "Failed").is_some() {
                ("Failed".to_owned(), Tone::Bad)
            } else {
                ("Running".to_owned(), Tone::Warn)
            };
            let want = n(obj, &["spec", "completions"]);
            let done = n(obj, &["status", "succeeded"]);
            let failed = n(obj, &["status", "failed"]);
            let completions = if want > 0 { format!("{done}/{want}") } else { done.to_string() };
            (state, tone, json!({"completions": completions, "failed": failed, "images": images(obj)}))
        }
        "cronjobs" => {
            // A CronJob runs on its schedule: suspended, running a job now, scheduled once it has run, or never run yet.
            let suspended = obj.pointer("/spec/suspend").and_then(Value::as_bool).unwrap_or(false);
            let active = list(obj, &["status", "active"]).len();
            let last = s(obj, &["status", "lastScheduleTime"]).to_owned();
            let (state, tone) = if suspended {
                ("Suspended", Tone::None)
            } else if active > 0 {
                ("Running", Tone::Warn)
            } else if last.is_empty() {
                ("Never run", Tone::None)
            } else {
                ("Scheduled", Tone::Ok)
            };
            let images = list(obj, &["spec", "jobTemplate", "spec", "template", "spec", "containers"]).iter().map(|c| s(c, &["image"])).collect::<Vec<_>>().join(", ");
            (state.to_owned(), tone, json!({"schedule": s(obj, &["spec", "schedule"]), "last": last, "active": active, "images": images}))
        }
        "ingresses" => {
            let hosts: Vec<&str> = list(obj, &["spec", "rules"]).iter().map(|r| s(r, &["host"])).filter(|h| !h.is_empty()).collect();
            let address = list(obj, &["status", "loadBalancer", "ingress"]).iter().map(|a| if s(a, &["hostname"]).is_empty() { s(a, &["ip"]) } else { s(a, &["hostname"]) }).collect::<Vec<_>>().join(", ");
            let tls = list(obj, &["spec", "tls"]).len();
            let tone = if address.is_empty() { Tone::Warn } else { Tone::Ok };
            (if address.is_empty() { "No address".to_owned() } else { "Routed".to_owned() }, tone,
                json!({"class": s(obj, &["spec", "ingressClassName"]), "hosts": hosts.join(", "), "address": address, "tls": tls}))
        }
        "ingressroutes" => {
            let routes = list(obj, &["spec", "routes"]);
            let matches = routes.iter().map(|r| s(r, &["match"])).collect::<Vec<_>>().join(" · ");
            let services: Vec<&str> = routes.iter().flat_map(|r| list(r, &["services"])).map(|x| s(x, &["name"])).collect();
            let entry = list(obj, &["spec", "entryPoints"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            (format!("{} route{}", routes.len(), if routes.len() == 1 { "" } else { "s" }), Tone::None,
                json!({"entrypoints": entry, "match": matches, "services": services.join(", "), "tls": obj.pointer("/spec/tls").is_some()}))
        }
        "networkpolicies" => {
            let selector = obj.pointer("/spec/podSelector/matchLabels").and_then(Value::as_object).map_or(String::from("all pods"), |m| {
                m.iter().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or(""))).collect::<Vec<_>>().join(",")
            });
            let types = list(obj, &["spec", "policyTypes"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            ("Active".to_owned(), Tone::None, json!({"selector": selector, "types": types}))
        }
        "configmaps" => {
            let keys = obj.get("data").and_then(Value::as_object).map_or(0, |m| m.len());
            (format!("{keys} key{}", if keys == 1 { "" } else { "s" }), Tone::None, json!({"keys": keys}))
        }
        "secrets" => {
            // The keys only: a value is never read into the list.
            let keys = obj.get("data").and_then(Value::as_object).map_or(0, |m| m.len());
            (s(obj, &["type"]).to_owned(), Tone::None, json!({"type": s(obj, &["type"]), "keys": keys}))
        }
        "pvcs" => {
            let phase = s(obj, &["status", "phase"]).to_owned();
            let tone = match phase.as_str() { "Bound" => Tone::Ok, "Pending" => Tone::Warn, "Lost" => Tone::Bad, _ => Tone::None };
            let modes = list(obj, &["spec", "accessModes"]).iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            (phase, tone, json!({"capacity": s(obj, &["status", "capacity", "storage"]), "storageclass": s(obj, &["spec", "storageClassName"]), "access": modes}))
        }
        "namespaces" => {
            let phase = s(obj, &["status", "phase"]).to_owned();
            let tone = if phase == "Active" { Tone::Ok } else { Tone::Warn };
            (phase.clone(), tone, json!({"phase": phase}))
        }
        "nodes" => {
            let ready = list(obj, &["status", "conditions"]).iter().find(|c| s(c, &["type"]) == "Ready").map(|c| s(c, &["status"]) == "True");
            let (state, tone) = match ready { Some(true) => ("Ready", Tone::Ok), Some(false) => ("Not ready", Tone::Bad), None => ("Unknown", Tone::Warn) };
            let roles: Vec<&str> = obj.pointer("/metadata/labels").and_then(Value::as_object).map_or(vec![], |m| {
                m.keys().filter_map(|k| k.strip_prefix("node-role.kubernetes.io/")).collect()
            });
            let ip = list(obj, &["status", "addresses"]).iter().find(|a| s(a, &["type"]) == "InternalIP").map_or("", |a| s(a, &["address"]));
            (state.to_owned(), tone, json!({"roles": roles.join(", "), "version": s(obj, &["status", "nodeInfo", "kubeletVersion"]),
                "cpu": s(obj, &["status", "capacity", "cpu"]), "memory": s(obj, &["status", "capacity", "memory"]), "ip": ip}))
        }
        _ => (String::new(), Tone::None, json!({})),
    };
    Row { ns, name, state, tone, created, values, labels: labels_of(obj) }
}

/// The columns of a kind's list, in order.
pub fn columns(kind: &str) -> &'static [Column] {
    match kind {
        "deployments" | "statefulsets" => &[Column { key: "ready", label: "Ready" }, Column { key: "images", label: "Images" }],
        "daemonsets" => &[Column { key: "ready", label: "Ready" }, Column { key: "images", label: "Images" }],
        "jobs" => &[Column { key: "completions", label: "Completions" }, Column { key: "failed", label: "Failed" }, Column { key: "images", label: "Images" }],
        "cronjobs" => &[Column { key: "schedule", label: "Schedule" }, Column { key: "last", label: "Last run" }, Column { key: "active", label: "Active" }, Column { key: "images", label: "Images" }],
        "ingresses" => &[Column { key: "class", label: "Class" }, Column { key: "hosts", label: "Hosts" }, Column { key: "address", label: "Address" }, Column { key: "tls", label: "TLS" }],
        "ingressroutes" => &[Column { key: "entrypoints", label: "Entry points" }, Column { key: "match", label: "Match" }, Column { key: "services", label: "Services" }],
        "networkpolicies" => &[Column { key: "selector", label: "Pod selector" }, Column { key: "types", label: "Policy types" }],
        "configmaps" => &[Column { key: "keys", label: "Keys" }],
        "secrets" => &[Column { key: "type", label: "Type" }, Column { key: "keys", label: "Keys" }],
        "pvcs" => &[Column { key: "capacity", label: "Capacity" }, Column { key: "storageclass", label: "Storage class" }, Column { key: "access", label: "Access" }],
        "namespaces" => &[Column { key: "phase", label: "Phase" }],
        "nodes" => &[Column { key: "roles", label: "Roles" }, Column { key: "version", label: "Version" }, Column { key: "cpu", label: "CPU" }, Column { key: "memory", label: "Memory" }, Column { key: "ip", label: "Internal IP" }],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deployment(ready: i64, want: i64) -> Value {
        json!({"metadata": {"name": "web", "namespace": "shop", "creationTimestamp": "2026-11-20T10:00:00Z", "labels": {"app": "web"}},
            "spec": {"replicas": want, "template": {"spec": {"containers": [{"image": "nginx:1.27"}, {"image": "redis:7"}]}}},
            "status": {"readyReplicas": ready}})
    }

    #[test]
    fn a_deployment_reads_its_replicas_and_images() {
        let r = row("deployments", &deployment(2, 3));
        assert_eq!((r.ns.as_str(), r.name.as_str(), r.state.as_str(), r.tone), ("shop", "web", "2/3 ready", Tone::Warn));
        assert_eq!(r.values["ready"], "2/3");
        assert_eq!(r.values["images"], "nginx:1.27, redis:7");
        assert_eq!(r.labels["app"], "web");
    }

    #[test]
    fn a_deployment_with_no_ready_replica_is_bad_and_a_scaled_down_one_is_neither() {
        assert_eq!(row("deployments", &deployment(0, 2)).tone, Tone::Bad);
        assert_eq!(row("deployments", &deployment(0, 0)).state, "Scaled to 0");
        assert_eq!(row("deployments", &deployment(0, 0)).tone, Tone::None);
        assert_eq!(row("deployments", &deployment(3, 3)).tone, Tone::Ok);
    }

    #[test]
    fn a_job_reads_complete_failed_or_running_from_its_conditions() {
        let done = json!({"metadata": {"name": "migrate"}, "spec": {"completions": 1}, "status": {"succeeded": 1, "conditions": [{"type": "Complete", "status": "True"}]}});
        assert_eq!((row("jobs", &done).state.as_str(), row("jobs", &done).tone), ("Complete", Tone::Ok));
        let failed = json!({"metadata": {"name": "bad"}, "status": {"failed": 3, "conditions": [{"type": "Failed", "status": "True", "reason": "BackoffLimitExceeded"}]}});
        assert_eq!(row("jobs", &failed).state, "Failed");
        assert_eq!(row("jobs", &failed).values["failed"], 3);
        let running = json!({"metadata": {"name": "tick"}, "spec": {"completions": 5}, "status": {"succeeded": 2}});
        assert_eq!((row("jobs", &running).state.as_str(), row("jobs", &running).values["completions"].as_str()), ("Running", Some("2/5")));
    }

    #[test]
    fn a_traefik_route_lists_its_matches_and_services() {
        let r = json!({"metadata": {"name": "api", "namespace": "shop"}, "spec": {"entryPoints": ["web", "websecure"], "routes": [
            {"match": "Host(`shop.test`) && PathPrefix(`/api`)", "services": [{"name": "api", "port": 80}]},
            {"match": "Host(`shop.test`)", "services": [{"name": "web", "port": 80}]}], "tls": {"certResolver": "le"}}});
        let row = row("ingressroutes", &r);
        assert_eq!(row.state, "2 routes");
        assert_eq!(row.values["entrypoints"], "web, websecure");
        assert_eq!(row.values["services"], "api, web");
        assert_eq!(row.values["tls"], true);
    }

    #[test]
    fn a_secret_shows_its_keys_never_their_values() {
        let s = json!({"metadata": {"name": "db", "namespace": "shop"}, "type": "Opaque", "data": {"password": "aHVudGVyMg==", "user": "YWRtaW4="}});
        let r = row("secrets", &s);
        assert_eq!((r.state.as_str(), r.values["keys"].as_u64()), ("Opaque", Some(2)));
        assert!(!r.to_json().to_string().contains("aHVudGVyMg"), "no value leaves the row");
    }

    #[test]
    fn a_claim_reads_its_phase_capacity_and_class() {
        let p = json!({"metadata": {"name": "data"}, "spec": {"storageClassName": "local-path", "accessModes": ["ReadWriteOnce"]},
            "status": {"phase": "Bound", "capacity": {"storage": "10Gi"}}});
        let r = row("pvcs", &p);
        assert_eq!((r.state.as_str(), r.tone, r.values["capacity"].as_str()), ("Bound", Tone::Ok, Some("10Gi")));
        assert_eq!(r.values["access"], "ReadWriteOnce");
    }

    #[test]
    fn a_cronjob_reads_suspended_running_scheduled_or_never_run() {
        let base = |spec_extra: Value, status: Value| {
            let mut spec = json!({"schedule": "0 2 * * *", "jobTemplate": {"spec": {"template": {"spec": {"containers": [{"image": "backup:1"}]}}}}});
            for (k, v) in spec_extra.as_object().into_iter().flatten() {
                spec[k] = v.clone();
            }
            json!({"metadata": {"name": "nightly", "namespace": "ops"}, "spec": spec, "status": status})
        };
        let never = row("cronjobs", &base(json!({}), json!({})));
        assert_eq!((never.state.as_str(), never.tone), ("Never run", Tone::None));
        let paused = row("cronjobs", &base(json!({"suspend": true}), json!({})));
        assert_eq!(paused.state, "Suspended");
        let running = row("cronjobs", &base(json!({}), json!({"active": [{"name": "nightly-1"}], "lastScheduleTime": "2026-11-28T02:00:00Z"})));
        assert_eq!((running.state.as_str(), running.tone), ("Running", Tone::Warn));
        let done = row("cronjobs", &base(json!({}), json!({"lastScheduleTime": "2026-11-28T02:00:00Z"})));
        assert_eq!((done.state.as_str(), done.values["schedule"].as_str(), done.values["images"].as_str()), ("Scheduled", Some("0 2 * * *"), Some("backup:1")));
        assert_eq!(done.values["active"], 0);
    }

    #[test]
    fn a_node_reads_its_ready_condition_and_roles() {
        let n = json!({"metadata": {"name": "k3s", "labels": {"node-role.kubernetes.io/control-plane": "true", "kubernetes.io/os": "linux"}},
            "status": {"conditions": [{"type": "Ready", "status": "True"}], "nodeInfo": {"kubeletVersion": "v1.37.1+k3s1"},
                "capacity": {"cpu": "4", "memory": "8Gi"}, "addresses": [{"type": "InternalIP", "address": "10.0.0.5"}]}});
        let r = row("nodes", &n);
        assert_eq!((r.state.as_str(), r.tone), ("Ready", Tone::Ok));
        assert_eq!((r.values["roles"].as_str(), r.values["ip"].as_str()), (Some("control-plane"), Some("10.0.0.5")));
    }

    #[test]
    fn every_column_a_kind_names_is_a_value_its_rows_carry() {
        let kinds = ["deployments", "daemonsets", "jobs", "cronjobs", "ingresses", "ingressroutes", "networkpolicies", "configmaps", "secrets", "pvcs", "nodes"];
        for kind in kinds {
            let r = row(kind, &json!({"metadata": {"name": "x"}}));
            for c in columns(kind) {
                assert!(r.values.get(c.key).is_some(), "{kind} has no value for column {}", c.key);
            }
        }
    }
}
