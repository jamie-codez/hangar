//! The page's Kubernetes lists, objects and actions, over `kube_api`. A view
//! names its kind; that kind's rows are sent as they change, and the
//! namespaces always (for the filter). Detail, apply and the workload actions
//! answer once: an event for the drawer, or a notice for the rest.

use std::sync::{Mutex, Once};
use std::time::Duration;

use serde_json::{Value, json};

use crate::kube_api;

/// The kind the page is showing; its rows follow every change.
static VIEW: Mutex<Option<&'static str>> = Mutex::new(None);
static TICKER: Once = Once::new();

/// The page's `kres` commands: `{action, value}`.
pub fn handle(action: &str, value: &Value) {
    let text = |k: &str| value[k].as_str().unwrap_or("").to_owned();
    let (key, ns, name) = (text("kind"), text("ns"), text("name"));
    match action {
        "view" => view(&key),
        "detail" => spawn("kiri-kube-detail", move || {
            let event = match kube_api::run(kube_api::detail(&key, &ns, &name)) {
                Ok(v) => json!({"type": "kdetail", "ok": true, "kind": key, "ns": ns, "name": name, "object": v["object"], "yaml": v["yaml"], "events": v["events"]}),
                Err(e) => json!({"type": "kdetail", "ok": false, "kind": key, "ns": ns, "name": name, "error": e}),
            };
            super::emit(event.to_string());
        }),
        "apply" => {
            let yaml = text("yaml");
            spawn("kiri-kube-apply", move || {
                let event = match kube_api::run(kube_api::apply(&yaml)) {
                    Ok(message) => json!({"type": "kapply", "ok": true, "message": message}),
                    Err(e) => json!({"type": "kapply", "ok": false, "error": e}),
                };
                super::emit(event.to_string());
            });
        }
        "scale" => {
            let replicas = value["replicas"].as_u64().unwrap_or(0).min(u64::from(u32::MAX)) as u32;
            let what = format!("{name} scaled to {replicas}");
            act(what, move || kube_api::run(kube_api::scale(&key, &ns, &name, replicas)));
        }
        "restart" => {
            let what = format!("{name} restarting");
            act(what, move || kube_api::run(kube_api::restart(&key, &ns, &name)));
        }
        "delete" => {
            let what = format!("{key} {name} deleted");
            act(what, move || kube_api::run(kube_api::delete(&key, &ns, &name)));
        }
        _ => {}
    }
}

fn spawn(name: &'static str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(f) {
        super::emit(super::notice("error", &e.to_string()));
    }
}

/// An action that answers with a notice: its words when it worked, the error when not.
fn act(ok: String, f: impl FnOnce() -> Result<(), String> + Send + 'static) {
    spawn("kiri-kube-act", move || match f() {
        Ok(()) => super::emit(super::notice("ok", &ok)),
        Err(e) => super::emit(super::notice("error", &e)),
    });
}

/// Starts watching (if the node is up), sends the view's rows now, and
/// remembers the view so its later changes follow.
fn view(key: &str) {
    let Some(kind) = kube_api::kind(key).map(|k| k.key) else { return };
    *VIEW.lock().unwrap_or_else(|e| e.into_inner()) = Some(kind);
    TICKER.call_once(|| {
        std::thread::Builder::new().name("kiri-kube-ticker".into()).spawn(ticker).ok();
    });
    if super::k8s::read_state()["state"].as_str() != Some("running") {
        super::emit(json!({"type": "kres", "kind": kind, "items": [], "columns": [], "error": super::tr("Kubernetes isn't running"), "synced": false, "status": "stopped"}).to_string());
        return;
    }
    if let Err(e) = kube_api::ensure_watches() {
        super::emit(json!({"type": "kres", "kind": kind, "items": [], "columns": [], "error": e, "synced": false, "status": "unreachable"}).to_string());
        return;
    }
    emit_list(kind);
    // The namespace filter wants their names whatever the view.
    if kind != "namespaces" {
        emit_list("namespaces");
    }
}

fn emit_list(key: &str) {
    let mut v = kube_api::list(key);
    v["type"] = json!("kres");
    v["kind"] = json!(key);
    super::emit(v.to_string());
}

/// Every 300 ms: the rows of the kinds that changed, the view's and the namespaces'.
fn ticker() {
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let view = *VIEW.lock().unwrap_or_else(|e| e.into_inner());
        for key in kube_api::take_dirty() {
            if key == "namespaces" || Some(key) == view {
                emit_list(key);
            }
        }
    }
}
