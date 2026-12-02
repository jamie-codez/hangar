//! The node's Kubernetes objects through kube-rs: a client from the kubeconfig
//! hangar writes, one watcher and store per kind across all namespaces, and the
//! few actions the window takes on objects. What a row says is `summary`'s.
//!
//! The watchers run on one tokio runtime of their own. Each change marks its
//! kind dirty; the window asks which kinds changed, and reads their rows from
//! the store, so nothing here calls the page.

pub mod summary;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock};

use futures::{StreamExt, pin_mut};
use kube::api::{Api, DeleteParams, DynamicObject, ListParams, Patch, PatchParams};
use kube::config::{KubeConfigOptions, Kubeconfig};
use kube::discovery::{ApiResource, Discovery, Scope};
use kube::runtime::reflector::Store;
use kube::runtime::{WatchStreamExt, reflector, watcher};
use kube::{Client, Config, api::GroupVersionKind};
use serde_json::{Value, json};

/// A kind the window lists, and where the API keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// The window's key for it: a view names it (`deployments`).
    pub key: &'static str,
    pub group: &'static str,
    pub version: &'static str,
    pub kind: &'static str,
    pub plural: &'static str,
    pub namespaced: bool,
}

/// The kinds with a list in the window. Pods and Services are read by the
/// window's own kubectl path (ui/k8s.rs), with their logs and actions.
pub const KINDS: &[Kind] = &[
    Kind { key: "namespaces", group: "", version: "v1", kind: "Namespace", plural: "namespaces", namespaced: false },
    Kind { key: "nodes", group: "", version: "v1", kind: "Node", plural: "nodes", namespaced: false },
    Kind { key: "deployments", group: "apps", version: "v1", kind: "Deployment", plural: "deployments", namespaced: true },
    Kind { key: "statefulsets", group: "apps", version: "v1", kind: "StatefulSet", plural: "statefulsets", namespaced: true },
    Kind { key: "daemonsets", group: "apps", version: "v1", kind: "DaemonSet", plural: "daemonsets", namespaced: true },
    Kind { key: "jobs", group: "batch", version: "v1", kind: "Job", plural: "jobs", namespaced: true },
    Kind { key: "cronjobs", group: "batch", version: "v1", kind: "CronJob", plural: "cronjobs", namespaced: true },
    Kind { key: "ingresses", group: "networking.k8s.io", version: "v1", kind: "Ingress", plural: "ingresses", namespaced: true },
    Kind { key: "ingressroutes", group: "traefik.io", version: "v1alpha1", kind: "IngressRoute", plural: "ingressroutes", namespaced: true },
    Kind { key: "networkpolicies", group: "networking.k8s.io", version: "v1", kind: "NetworkPolicy", plural: "networkpolicies", namespaced: true },
    Kind { key: "configmaps", group: "", version: "v1", kind: "ConfigMap", plural: "configmaps", namespaced: true },
    Kind { key: "secrets", group: "", version: "v1", kind: "Secret", plural: "secrets", namespaced: true },
    Kind { key: "pvcs", group: "", version: "v1", kind: "PersistentVolumeClaim", plural: "persistentvolumeclaims", namespaced: true },
];

pub fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.key == key)
}

fn resource(k: &Kind) -> ApiResource {
    let api_version = if k.group.is_empty() { k.version.to_owned() } else { format!("{}/{}", k.group, k.version) };
    ApiResource { group: k.group.into(), version: k.version.into(), api_version, kind: k.kind.into(), plural: k.plural.into() }
}

/// The runtime the watchers and actions run on.
fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("the Kubernetes runtime"))
}

/// Runs a future to its end on the Kubernetes runtime, from a thread that may block.
pub fn run<F: Future>(f: F) -> F::Output {
    rt().block_on(f)
}

/// The client for the node: the context hangar writes into kubectl's config.
pub async fn client() -> Result<Client, String> {
    static CLIENT: tokio::sync::OnceCell<Client> = tokio::sync::OnceCell::const_new();
    CLIENT
        .get_or_try_init(|| async {
            let path = crate::kubeconfig::path().ok_or("no kubeconfig file")?;
            let kc = Kubeconfig::read_from(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let opts = KubeConfigOptions { context: Some(crate::flavor::CONTEXT.get().to_owned()), ..Default::default() };
            let config = Config::from_custom_kubeconfig(kc, &opts).await.map_err(|e| e.to_string())?;
            Client::try_from(config).map_err(|e| e.to_string())
        })
        .await
        .cloned()
}

#[derive(Default)]
struct Watch {
    store: Option<Store<DynamicObject>>,
    /// The last error the watch hit (empty while it is answering).
    error: String,
    /// Whether it has listed the kind at least once.
    synced: bool,
    /// The cluster answers, but does not serve this kind at all (a 404).
    missing: bool,
}

static WATCHES: Mutex<Option<HashMap<&'static str, Arc<Mutex<Watch>>>>> = Mutex::new(None);
static DIRTY: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);

fn mark(key: &'static str) {
    DIRTY.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(key);
}

/// The kinds that changed since the last call, each once.
pub fn take_dirty() -> Vec<&'static str> {
    DIRTY.lock().unwrap_or_else(|e| e.into_inner()).take().map_or_else(Vec::new, |s| s.into_iter().collect())
}

/// Starts a watch of every kind in `KINDS` that hasn't one yet. The lists
/// begin filling in at once; each change marks its kind dirty.
pub fn ensure_watches() -> Result<(), String> {
    let client = run(client())?;
    let mut all = WATCHES.lock().unwrap_or_else(|e| e.into_inner());
    let watches = all.get_or_insert_with(HashMap::new);
    for k in KINDS {
        if watches.contains_key(k.key) {
            continue;
        }
        let state = Arc::new(Mutex::new(Watch::default()));
        watches.insert(k.key, state.clone());
        let api: Api<DynamicObject> = Api::all_with(client.clone(), &resource(k));
        // The writer carries the kind's resource: an untyped object has no default one.
        let writer = reflector::store::Writer::<DynamicObject>::new(resource(k));
        let reader = writer.as_reader();
        state.lock().unwrap_or_else(|e| e.into_inner()).store = Some(reader);
        rt().spawn(async move {
            let stream = reflector(writer, watcher(api, watcher::Config::default()).default_backoff());
            pin_mut!(stream);
            while let Some(event) = stream.next().await {
                {
                    let mut w = state.lock().unwrap_or_else(|e| e.into_inner());
                    match event {
                        Ok(watcher::Event::Init | watcher::Event::InitDone) => {
                            w.synced = true;
                            w.error.clear();
                            w.missing = false;
                        }
                        Ok(_) => {
                            w.error.clear();
                            w.missing = false;
                        }
                        Err(e) => {
                            w.missing = not_served(&e);
                            w.error = e.to_string();
                        }
                    }
                }
                mark(k.key);
            }
        });
    }
    Ok(())
}

/// Whether a watch failed because the cluster has no such kind: the API
/// answers 404 for a resource it doesn't serve (an IngressRoute on a cluster
/// without Traefik's CRDs, say), which is not the same as being unable to reach it.
fn not_served(e: &watcher::Error) -> bool {
    match e {
        watcher::Error::InitialListFailed(err) | watcher::Error::WatchStartFailed(err) | watcher::Error::WatchFailed(err) => answers_not_found(err),
        watcher::Error::WatchError(status) => status.code == 404,
        _ => false,
    }
}

/// Whether the API server answered 404 to a request (the kind is not served).
fn answers_not_found(err: &kube::Error) -> bool {
    matches!(err, kube::Error::Api(status) if status.code == 404)
}

/// The list of a kind as the window shows it: its rows, its columns, and what
/// the watch says (an error, or that it is still listing).
pub fn list(key: &str) -> Value {
    let Some(k) = kind(key) else { return json!({"items": [], "error": "unknown kind", "status": ""}) };
    let watch = WATCHES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(k.key).cloned());
    let Some(watch) = watch else {
        return json!({"items": [], "columns": cols(k), "error": "", "synced": false, "status": ""});
    };
    let w = watch.lock().unwrap_or_else(|e| e.into_inner());
    let items: Vec<Value> = w
        .store
        .as_ref()
        .map(|s| s.state().iter().filter_map(|o| serde_json::to_value(o.as_ref()).ok()).map(|v| summary::row(k.key, &v).to_json()).collect())
        .unwrap_or_default();
    let status = if w.missing { "missing" } else if w.error.is_empty() { "" } else { "unreachable" };
    json!({"items": items, "columns": cols(k), "error": w.error, "synced": w.synced, "status": status})
}

fn cols(k: &Kind) -> Vec<Value> {
    summary::columns(k.key).iter().map(|c| json!({"key": c.key, "label": c.label})).collect()
}

fn api_for(client: Client, k: &Kind, ns: &str) -> Api<DynamicObject> {
    let ar = resource(k);
    if k.namespaced { Api::namespaced_with(client, ns, &ar) } else { Api::all_with(client, &ar) }
}

/// The object as YAML (managed fields left out: they are the server's bookkeeping) and its recent events.
pub async fn detail(key: &str, ns: &str, name: &str) -> Result<Value, String> {
    let k = kind(key).ok_or("unknown kind")?;
    let client = client().await?;
    let mut object = serde_json::to_value(api_for(client.clone(), k, ns).get(name).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if let Some(meta) = object.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("managedFields");
    }
    let yaml = serde_yaml_ng::to_string(&object).map_err(|e| e.to_string())?;
    // Events name their object by its kind and name; the namespace is theirs too.
    let events_api: Api<DynamicObject> = Api::namespaced_with(client, if k.namespaced { ns } else { "default" }, &ApiResource {
        group: String::new(), version: "v1".into(), api_version: "v1".into(), kind: "Event".into(), plural: "events".into(),
    });
    let events = events_api
        .list(&ListParams::default().fields(&format!("involvedObject.name={name},involvedObject.kind={}", k.kind)))
        .await
        .map(|l| l.items.iter().filter_map(|e| serde_json::to_value(e).ok()).map(|e| json!({
            "type": e["type"], "reason": e["reason"], "message": e["message"], "count": e["count"],
            "last": e.pointer("/lastTimestamp").or_else(|| e.pointer("/eventTime")).or_else(|| e.pointer("/metadata/creationTimestamp")).cloned().unwrap_or(Value::Null),
        })).collect::<Vec<_>>())
        .unwrap_or_default();
    Ok(json!({"object": object, "yaml": yaml, "events": events}))
}

/// Applies a manifest (server-side apply, as `kubectl apply --server-side`
/// with the field manager `hangar`). Its kind is found from the cluster's own
/// discovery, so any kind the node serves can be applied.
pub async fn apply(yaml: &str) -> Result<String, String> {
    let doc: Value = serde_yaml_ng::from_str(yaml).map_err(|e| format!("not YAML: {e}"))?;
    let (group, version) = match doc["apiVersion"].as_str().unwrap_or("").rsplit_once('/') {
        Some((g, v)) => (g.to_owned(), v.to_owned()),
        None => (String::new(), doc["apiVersion"].as_str().unwrap_or("").to_owned()),
    };
    let kind = doc["kind"].as_str().filter(|k| !k.is_empty()).ok_or("the manifest has no kind")?;
    let name = doc.pointer("/metadata/name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or("the manifest has no metadata.name")?;
    let client = client().await?;
    let discovery = Discovery::new(client.clone()).run().await.map_err(|e| e.to_string())?;
    let (ar, caps) = discovery.resolve_gvk(&GroupVersionKind::gvk(&group, &version, kind)).ok_or_else(|| format!("the node has no {kind} in {doc_api}", doc_api = doc["apiVersion"].as_str().unwrap_or("")))?;
    let api: Api<DynamicObject> = if caps.scope == Scope::Namespaced {
        let ns = doc.pointer("/metadata/namespace").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("default");
        Api::namespaced_with(client, ns, &ar)
    } else {
        Api::all_with(client, &ar)
    };
    api.patch(name, &PatchParams::apply("hangar").force(), &Patch::Apply(&doc)).await.map_err(|e| e.to_string())?;
    Ok(format!("{kind}/{name} applied"))
}

/// Sets a Deployment's or StatefulSet's replicas.
pub async fn scale(key: &str, ns: &str, name: &str, replicas: u32) -> Result<(), String> {
    if !matches!(key, "deployments" | "statefulsets") {
        return Err("only Deployments and StatefulSets scale".into());
    }
    let k = kind(key).ok_or("unknown kind")?;
    let api = api_for(client().await?, k, ns);
    api.patch(name, &PatchParams::default(), &Patch::Merge(json!({"spec": {"replicas": replicas}}))).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Restarts a workload the way `kubectl rollout restart` does: a new
/// `restartedAt` annotation on its pod template, so its pods are replaced.
pub async fn restart(key: &str, ns: &str, name: &str) -> Result<(), String> {
    if !matches!(key, "deployments" | "statefulsets" | "daemonsets") {
        return Err("only Deployments, StatefulSets and DaemonSets restart".into());
    }
    let k = kind(key).ok_or("unknown kind")?;
    let api = api_for(client().await?, k, ns);
    let at = time_now_rfc3339();
    let patch = json!({"spec": {"template": {"metadata": {"annotations": {"kubectl.kubernetes.io/restartedAt": at}}}}});
    api.patch(name, &PatchParams::default(), &Patch::Merge(patch)).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Deletes an object; a workload's pods are then recreated by its controller.
pub async fn delete(key: &str, ns: &str, name: &str) -> Result<(), String> {
    let k = kind(key).ok_or("unknown kind")?;
    let api = api_for(client().await?, k, ns);
    api.delete(name, &DeleteParams::default()).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Now, as `2026-11-27T14:02:03Z`, for the restart annotation.
fn time_now_rfc3339() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_unique_key_and_a_column_list() {
        let mut keys: Vec<&str> = KINDS.iter().map(|k| k.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), KINDS.len());
        for k in KINDS {
            assert!(!summary::columns(k.key).is_empty(), "{} has no columns", k.key);
        }
    }

    #[test]
    fn a_core_kind_has_no_group_in_its_api_version() {
        assert_eq!(resource(kind("secrets").unwrap()).api_version, "v1");
        assert_eq!(resource(kind("deployments").unwrap()).api_version, "apps/v1");
    }

    #[test]
    fn a_404_from_the_api_is_a_kind_the_cluster_does_not_serve() {
        let api = |code: u16| kube::Error::Api(kube::core::Status::failure("404 page not found", "NotFound").with_code(code).boxed());
        assert!(not_served(&watcher::Error::InitialListFailed(api(404))));
        assert!(not_served(&watcher::Error::WatchFailed(api(404))));
        assert!(not_served(&watcher::Error::WatchError(kube::core::Status::failure("gone", "NotFound").with_code(404).boxed())));
        // Anything else is a cluster that is there but failing: not a missing kind.
        assert!(!not_served(&watcher::Error::InitialListFailed(api(403))));
        assert!(!not_served(&watcher::Error::WatchFailed(api(500))));
    }

    #[test]
    fn restart_stamps_a_utc_time() {
        let t = time_now_rfc3339();
        assert_eq!(t.len(), 20);
        assert!(t.ends_with('Z') && t.as_bytes()[4] == b'-' && t.as_bytes()[10] == b'T', "{t}");
    }
}

/// Against a live node: lists each kind as the watchers do (all namespaces, as
/// DynamicObjects), and runs the summary parsers on what the API server sends.
/// Needs a running node and HANGAR_LIVE_CONTEXT naming its kubeconfig context;
/// run with `cargo test -p kiri live_cluster -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore]
    fn live_cluster_lists_and_summarizes() {
        let ctx = std::env::var("HANGAR_LIVE_CONTEXT").expect("HANGAR_LIVE_CONTEXT");
        let path = crate::kubeconfig::path().expect("kubeconfig");
        let kc = Kubeconfig::read_from(&path).expect("read kubeconfig");
        let opts = KubeConfigOptions { context: Some(ctx.clone()), ..Default::default() };
        let client = run(async {
            let config = Config::from_custom_kubeconfig(kc, &opts).await.expect("config");
            Client::try_from(config).expect("client")
        });
        let mut report = Vec::new();
        for k in KINDS {
            let api: Api<DynamicObject> = Api::all_with(client.clone(), &resource(k));
            match run(api.list(&ListParams::default())) {
                Ok(list) => {
                    let rows: Vec<Value> = list
                        .items
                        .iter()
                        .map(|o| summary::row(k.key, &serde_json::to_value(o).unwrap()).to_json())
                        .collect();
                    report.push(format!("{:<16} {:>3} objects", k.key, rows.len()));
                    if k.key == "deployments" {
                        for r in rows.iter().filter(|r| r["name"] == "web") {
                            eprintln!("  deployment shop/web -> state {:?} tone {:?} values {}", r["state"], r["tone"], r["values"]);
                            assert_eq!(r["ns"], "shop");
                        }
                    }
                }
                Err(e) => {
                    // The kind the cluster doesn't serve must be the 404 the watch reads as "missing".
                    if k.key == "ingressroutes" {
                        assert!(answers_not_found(&e), "{e:?}");
                    }
                    report.push(format!("{:<16} error: {e}", k.key));
                }
            }
        }
        for line in &report {
            eprintln!("{line}");
        }
        // The node and the namespaces must answer; the Traefik kind is absent by design (Hangar disables Traefik).
        assert!(report.iter().any(|l| l.starts_with("nodes") && !l.contains("error")), "{report:?}");
    }
}
