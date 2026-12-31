//! What the garbage collector and the namespace controller walk: every
//! resource the apiserver serves, with the ones an aggregated backend serves
//! kept apart.
//!
//! Both controllers fail closed: a kind that could not be read is no
//! permission to delete anything. That is right for what this apiserver
//! stores, and it used to be applied to aggregated APIs too, so a single
//! backend that was down (`image.openshift.io` answering 503) stopped every
//! garbage collection, every namespace deletion and every `default`
//! ServiceAccount in the cluster (#400, #401, #407). An aggregated group is
//! somebody else's server: it is named here and never read, and each
//! controller decides what its absence means.

use crate::runner::ApiClient;
use apimachinery::informers::Subscription;
use apimachinery::workqueue::WorkQueue;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::Arc;

const APISERVICES_PATH: &str = "/apis/apiregistration.k8s.io/v1/apiservices";
const CRDS_PATH: &str = "/apis/apiextensions.k8s.io/v1/customresourcedefinitions";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Discovered {
    /// `(groupVersion, APIResourceList)` of each group's preferred version
    /// this apiserver serves itself: built-ins and custom resources.
    pub local: Vec<(String, Value)>,
    /// The preferred `groupVersion`s an APIService's backend serves.
    pub aggregated: Vec<String>,
}

/// `/api/v1` or `/apis/<group>/<version>`.
pub fn root(group_version: &str) -> String {
    if group_version == "v1" {
        "/api/v1".into()
    } else {
        format!("/apis/{group_version}")
    }
}

/// The group-versions proxied to a backend: APIServices with a service. One
/// that claims a built-in group is served locally whatever it says, and the
/// apiserver reports it `Local`.
fn proxied(apiservices: &Value) -> HashSet<String> {
    apiservices["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["spec"]["service"].is_object())
        .filter(|a| {
            !a["status"]["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|c| c["type"] == "Available" && c["reason"] == "Local")
        })
        .filter_map(|a| Some(format!("{}/{}", a["spec"]["group"].as_str()?, a["spec"]["version"].as_str()?)))
        .collect()
}

/// Read discovery. `Err` when anything this apiserver serves itself could
/// not be read; an aggregated backend is never asked.
pub async fn discover(api: &ApiClient) -> anyhow::Result<Discovered> {
    let proxied = proxied(&api.list(APISERVICES_PATH).await?);
    let mut out = Discovered { local: vec![("v1".into(), resource_list(api, "v1").await?)], aggregated: Vec::new() };
    let groups = api.list("/apis").await?;
    let groups = groups["groups"].as_array().ok_or_else(|| anyhow::anyhow!("invalid discovery groups"))?;
    for group in groups {
        // The preferred version is the one clients use, so it is the one
        // whose objects exist.
        let Some(gv) = group["preferredVersion"]["groupVersion"]
            .as_str()
            .or_else(|| group["versions"][0]["groupVersion"].as_str())
        else {
            continue;
        };
        if proxied.contains(gv) {
            out.aggregated.push(gv.to_string());
        } else {
            out.local.push((gv.to_string(), resource_list(api, gv).await?));
        }
    }
    Ok(out)
}

/// One group-version's `APIResourceList`.
pub async fn resource_list(api: &ApiClient, group_version: &str) -> anyhow::Result<Value> {
    let doc = api.list(&root(group_version)).await?;
    anyhow::ensure!(doc["resources"].is_array(), "invalid discovery resources for {group_version}");
    Ok(doc)
}

/// Follows what discovery is made of: CRDs and APIServices.
pub struct Changes {
    queue: Arc<WorkQueue<()>>,
    _subscriptions: [Subscription; 2],
}

impl Changes {
    pub fn follow(api: &ApiClient) -> Self {
        let queue = WorkQueue::new();
        let subscribe = |path: &str| {
            let wake = queue.clone();
            api.informers.subscribe(&api.client, format!("{}{path}", api.base_url), move |_, _| wake.add(()))
        };
        let subscriptions = [subscribe(CRDS_PATH), subscribe(APISERVICES_PATH)];
        Self { queue, _subscriptions: subscriptions }
    }

    /// Returns once discovery no longer answers `current`, or fails: then
    /// what is walked is no longer known. A status write (a backend going
    /// up or down) changes nothing here and restarts nobody.
    pub async fn differs(&self, api: &ApiClient, current: &Discovered) {
        loop {
            let work = self.queue.next().await;
            let now = discover(api).await;
            drop(work);
            if !now.is_ok_and(|now| now == *current) {
                return;
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::body::{Body, Bytes};
    use axum::extract::{Request, State};
    use axum::http::{Method, StatusCode};
    use axum::response::{IntoResponse, Response};
    use axum::{Json, Router};
    use futures::StreamExt;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// An apiserver small enough to reason about: objects by path, a
    /// collection LIST by prefix, discovery documents as given, and a log of
    /// the writes. Watches stay open and silent.
    #[derive(Default)]
    pub(crate) struct Fake {
        pub docs: BTreeMap<String, Value>,
        pub objects: BTreeMap<String, Value>,
        /// Paths under these answer 503, as an unavailable aggregated API's.
        pub down: Vec<String>,
        pub writes: Vec<String>,
    }
    pub(crate) type Shared = Arc<Mutex<Fake>>;

    /// Whether the object at `path` is in the collection at `list`: directly
    /// in it, or in a namespace of it when `list` spans them all.
    fn in_collection(path: &str, list: &str) -> bool {
        let Some((parent, _)) = path.rsplit_once('/') else { return false };
        if parent == list {
            return true;
        }
        let (Some((root, resource)), Some((before, object_resource))) = (list.rsplit_once('/'), parent.rsplit_once('/')) else {
            return false;
        };
        resource == object_resource
            && before.strip_prefix(root).and_then(|r| r.strip_prefix("/namespaces/")).is_some_and(|ns| !ns.contains('/'))
    }

    async fn serve(State(fake): State<Shared>, req: Request) -> Response {
        let (parts, body) = req.into_parts();
        let path = parts.uri.path().to_string();
        let body = axum::body::to_bytes(body, 1 << 20).await.unwrap();
        let mut f = fake.lock().unwrap();
        if f.down.iter().any(|d| path.starts_with(d.as_str())) {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        if parts.method == Method::GET {
            if parts.uri.query().is_some_and(|q| q.contains("watch=true")) {
                let line = Bytes::from_static(b"{\"type\":\"BOOKMARK\",\"object\":{\"metadata\":{\"resourceVersion\":\"1\"}}}\n");
                let first = futures::stream::once(async move { Ok::<_, std::convert::Infallible>(line) });
                return Response::new(Body::from_stream(first.chain(futures::stream::pending())));
            }
            if let Some(v) = f.docs.get(&path).or_else(|| f.objects.get(&path)) {
                return Json(v.clone()).into_response();
            }
            // `/…/<resource>` is a LIST; `/…/<resource>/<name>` that is not
            // stored is a 404.
            let known = f.docs.iter().any(|(root, doc)| {
                path.strip_prefix(root.as_str()).is_some_and(|rest| {
                    let last = rest.rsplit('/').next().unwrap_or("");
                    let segments = rest.trim_start_matches('/').split('/').count();
                    (segments == 1 || (segments == 3 && rest.starts_with("/namespaces/")))
                        && doc["resources"].as_array().into_iter().flatten().any(|r| r["name"] == last)
                })
            });
            if !known {
                return StatusCode::NOT_FOUND.into_response();
            }
            let items: Vec<&Value> = f.objects.iter().filter(|(p, _)| in_collection(p, &path)).map(|(_, v)| v).collect();
            return Json(json!({"metadata": {"resourceVersion": "1"}, "items": items})).into_response();
        }
        f.writes.push(format!("{} {path}", parts.method));
        if parts.method == Method::DELETE {
            return match f.objects.remove(&path) {
                Some(v) => Json(v).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            };
        }
        let sent: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if parts.method == Method::PATCH {
            let Some(stored) = f.objects.get_mut(&path) else { return StatusCode::NOT_FOUND.into_response() };
            for (k, v) in sent["metadata"].as_object().into_iter().flatten() {
                stored["metadata"][k] = v.clone();
            }
            return Json(stored.clone()).into_response();
        }
        if parts.method == Method::POST {
            f.objects.insert(format!("{path}/{}", sent["metadata"]["name"].as_str().unwrap_or("")), sent.clone());
        }
        Json(sent).into_response()
    }

    fn res(name: &str, kind: &str, namespaced: bool) -> Value {
        json!({"name": name, "kind": kind, "namespaced": namespaced, "verbs": ["create", "delete", "get", "list", "watch"]})
    }

    fn apiservice(group: &str, reason: Option<&str>) -> Value {
        let mut a = json!({"metadata": {"name": format!("v1.{group}"), "uid": format!("as-{group}"), "resourceVersion": "1"},
                           "spec": {"group": group, "version": "v1", "service": {"namespace": "x", "name": "y"}}});
        if let Some(r) = reason {
            a["status"] = json!({"conditions": [{"type": "Available", "status": "False", "reason": r}]});
        }
        a
    }

    /// Core and apps served locally, `stub.example.com/v1` by a backend.
    pub(crate) fn cluster() -> Shared {
        let group = |g: &str| json!({"name": g, "preferredVersion": {"groupVersion": format!("{g}/v1"), "version": "v1"}});
        let mut f = Fake::default();
        f.docs.insert("/api/v1".into(), json!({"resources": [
            res("pods", "Pod", true), res("configmaps", "ConfigMap", true), res("serviceaccounts", "ServiceAccount", true),
            res("namespaces", "Namespace", false), res("events", "Event", true)]}));
        f.docs.insert("/apis".into(), json!({"groups": [group("apps"), group("apiregistration.k8s.io"),
            group("apiextensions.k8s.io"), group("stub.example.com")]}));
        f.docs.insert("/apis/apps/v1".into(), json!({"resources": [
            res("deployments", "Deployment", true), res("replicasets", "ReplicaSet", true)]}));
        f.docs.insert("/apis/apiregistration.k8s.io/v1".into(), json!({"resources": [res("apiservices", "APIService", false)]}));
        f.docs.insert("/apis/apiextensions.k8s.io/v1".into(),
            json!({"resources": [res("customresourcedefinitions", "CustomResourceDefinition", false)]}));
        f.docs.insert("/apis/stub.example.com/v1".into(), json!({"resources": [res("widgets", "Widget", true)]}));
        for a in [apiservice("stub.example.com", Some("FailedDiscoveryCheck")), apiservice("apps", Some("Local"))] {
            f.objects.insert(format!("{APISERVICES_PATH}/{}", a["metadata"]["name"].as_str().unwrap()), a);
        }
        Arc::new(Mutex::new(f))
    }

    pub(crate) async fn start(fake: &Shared) -> (Arc<ApiClient>, tokio::task::JoinHandle<()>) {
        let app = Router::new().fallback(serve).with_state(fake.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = Arc::new(ApiClient::new(&format!("http://{}", listener.local_addr().unwrap())));
        (api, tokio::spawn(async move { axum::serve(listener, app).await.unwrap() }))
    }

    /// Poll the fake until `done`, or fail with its writes.
    pub(crate) async fn until(fake: &Shared, what: &str, done: impl Fn(&Fake) -> bool) {
        for _ in 0..1000 {
            if done(&fake.lock().unwrap()) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("{what}: not within 10 s; writes {:?}", fake.lock().unwrap().writes);
    }

    #[tokio::test]
    async fn a_backend_that_is_down_hides_only_its_own_group() {
        let fake = cluster();
        fake.lock().unwrap().down.push("/apis/stub.example.com".into());
        let (api, server) = start(&fake).await;
        let d = discover(&api).await.unwrap();
        assert_eq!(d.aggregated, ["stub.example.com/v1"]);
        let local: Vec<&str> = d.local.iter().map(|(gv, _)| gv.as_str()).collect();
        // apps is claimed by an APIService the apiserver ignores (`Local`).
        assert_eq!(local, ["v1", "apps/v1", "apiregistration.k8s.io/v1", "apiextensions.k8s.io/v1"]);
        // What this apiserver serves itself still fails closed.
        fake.lock().unwrap().down.push("/apis/apps".into());
        assert!(discover(&api).await.is_err());
        server.abort();
    }
}
