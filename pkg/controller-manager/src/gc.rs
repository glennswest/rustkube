//! Garbage collector — owner references, in all three propagation policies.
//!
//! Deleting a Deployment deletes its ReplicaSets, which delete their Pods.
//! *How* that happens is the `propagationPolicy` on the delete, and until now
//! only one of the three worked:
//!
//! - **Background** (the default): the owner goes immediately and the children
//!   are collected afterwards, when a pass notices their owner's UID is gone.
//!   This is what was here.
//! - **Foreground**: the children go *first*, and the owner is held by a
//!   `foregroundDeletion` finalizer until they have. `kubectl delete
//!   --cascade=foreground` and every `--wait` that means "gone means gone"
//!   depend on it.
//! - **Orphan**: the children survive, with the reference to their dead owner
//!   stripped, held by an `orphan` finalizer until it has been.
//!
//! The apiserver has set those finalizers since v0.7.30 and nothing ever
//! removed them, so a foreground or orphan delete stuck in `Terminating`
//! forever — the object never went, and neither did anything waiting on it.
//!
//! The kinds are discovered rather than listed, which is the other half of the
//! fix. The hardcoded table could not see custom resources, and a child whose
//! owner is a kind the collector cannot see looks exactly like a child whose
//! owner is gone: a KubeVirt `VirtualMachineInstance` owns its launcher pod,
//! and a collector that has never heard of a VMI would delete that pod every
//! pass. Ownership is now only acted on for kinds actually observed, so an
//! owner we cannot see is a reason to leave its children alone.
//!
//! Aggregated APIs (an APIService with a backend) are not walked: whether
//! their server answers must not decide whether anything here is collected
//! (#407), and their objects need not carry the uid a watch is keyed by. An
//! object one of their kinds owns is left alone, as with any unseen owner.

use crate::apidiscovery::{self, Changes, Discovered};
use crate::owned::{self, Controller, Dependency, Deps};
use crate::runner::ApiClient;
use apimachinery::informer::{Index, Key};
use futures::{stream::FuturesUnordered, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Events older than this are reaped (upstream default ~1h).
const EVENT_TTL: chrono::Duration = chrono::Duration::hours(1);

const FOREGROUND_FINALIZER: &str = "foregroundDeletion";
const ORPHAN_FINALIZER: &str = "orphan";

/// Resources never walked: Events have their own TTL pass below and there are
/// thousands of them, and a Node or a Namespace is not a dependent of
/// anything.
const SKIP_RESOURCES: &[&str] = &["events", "componentstatuses", "bindings", "tokenreviews"];

/// One resource type the collector can see.
#[derive(Clone, Debug)]
struct Resource {
    /// e.g. `v1` or `apps/v1`.
    group_version: String,
    /// Plural name, e.g. `replicasets`.
    name: String,
    /// e.g. `ReplicaSet`.
    kind: String,
    namespaced: bool,
}

impl Resource {
    fn list_path(&self) -> String {
        if self.group_version == "v1" {
            format!("/api/v1/{}", self.name)
        } else {
            format!("/apis/{}/{}", self.group_version, self.name)
        }
    }

    fn object_path(&self, namespace: &str, name: &str) -> String {
        let root = if self.group_version == "v1" {
            "/api/v1".to_string()
        } else {
            format!("/apis/{}", self.group_version)
        };
        if self.namespaced {
            format!("{root}/namespaces/{namespace}/{}/{name}", self.name)
        } else {
            format!("{root}/{}/{name}", self.name)
        }
    }
}

/// An object, with enough context to find it again.
struct Object {
    resource: Resource,
    value: Value,
}

impl Object {
    fn uid(&self) -> &str {
        self.value["metadata"]["uid"].as_str().unwrap_or("")
    }
    fn name(&self) -> &str {
        self.value["metadata"]["name"].as_str().unwrap_or("")
    }
    fn namespace(&self) -> &str {
        self.value["metadata"]["namespace"].as_str().unwrap_or("")
    }
    fn path(&self) -> String {
        self.resource.object_path(self.namespace(), self.name())
    }
    fn deleting(&self) -> bool {
        !self.value["metadata"]["deletionTimestamp"].is_null()
    }
    fn finalizers(&self) -> Vec<&str> {
        self.value["metadata"]["finalizers"]
            .as_array()
            .map(|fs| fs.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }
    fn owner_refs(&self) -> Vec<&Value> {
        self.value["metadata"]["ownerReferences"]
            .as_array()
            .map(|os| os.iter().collect())
            .unwrap_or_default()
    }
}

pub struct GarbageCollector {
    api: Arc<ApiClient>,
}

impl GarbageCollector {
    pub fn new(api: Arc<ApiClient>) -> Self {
        Self { api }
    }

    pub async fn run(&self) {
        let changes = Changes::follow(&self.api);
        let events = Events(self);
        let run = async {
            loop {
                let discovered = match apidiscovery::discover(&self.api).await {
                    Ok(d) => d,
                    Err(error) => {
                        warn!(%error, "gc: discovery failed; nothing is collected until it answers");
                        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        continue;
                    }
                };
                let resources = Arc::new(walked(&discovered));
                let workers: Vec<_> = resources
                    .iter()
                    .map(|resource| Collection {
                        gc: self,
                        path: resource.list_path(),
                        resource: resource.clone(),
                        resources: resources.clone(),
                    })
                    .collect();
                let mut active: FuturesUnordered<_> = workers
                    .iter()
                    .map(|worker| owned::run(&self.api, worker))
                    .collect();
                tokio::select! {
                    _ = active.next() => {},
                    _ = changes.differs(&self.api, &discovered) => {},
                }
            }
        };
        tokio::join!(run, owned::run(&self.api, &events));
    }

    /// Foreground and orphan deletion: the two policies that hold an object
    /// with a finalizer until the collector has done something about its
    /// dependents.
    ///
    /// `Err` when an orphaning could not cut every dependent's reference
    /// (a lost resourceVersion race, a refused patch): the finalizer stays
    /// and the caller fails the pass, so it is retried with backoff instead
    /// of waiting for some later event to wake it (#159).
    async fn process_finalizers(
        &self,
        objects: &[Object],
        dependents: &HashMap<String, Vec<usize>>,
    ) -> anyhow::Result<bool> {
        let mut changed = false;
        let mut incomplete = 0usize;
        for owner in objects.iter().take(1).filter(|o| o.deleting()) {
            let finalizers = owner.finalizers();
            let foreground = finalizers.contains(&FOREGROUND_FINALIZER);
            let orphan = finalizers.contains(&ORPHAN_FINALIZER);
            debug!(
                "gc: {} {}/{} is terminating with finalizers {:?}",
                owner.resource.kind,
                owner.namespace(),
                owner.name(),
                finalizers
            );
            if !foreground && !orphan {
                continue;
            }
            let children: Vec<&Object> = dependents
                .get(owner.uid())
                .map(|idx| idx.iter().map(|i| &objects[*i]).collect())
                .unwrap_or_default();

            if orphan {
                // Cut the reference, then let the owner go. Cutting first
                // matters: a child left pointing at a UID that no longer
                // exists is collected by the background pass, which is the
                // opposite of what orphaning means.
                let mut all_cut = true;
                for child in &children {
                    if !self.strip_owner(child, owner.uid()).await {
                        all_cut = false;
                    }
                }
                if all_cut {
                    self.remove_finalizer(owner, ORPHAN_FINALIZER).await;
                    info!(
                        "gc: orphaned {} dependents of {}/{}",
                        children.len(),
                        owner.resource.kind,
                        owner.name()
                    );
                } else {
                    incomplete += 1;
                }
                changed = true;
                continue;
            }

            // Foreground: the dependents go first, and the owner is held until
            // the ones that said they block it are gone.
            let mut blocking = 0usize;
            for child in &children {
                let blocks = child.owner_refs().iter().any(|r| {
                    r["uid"].as_str() == Some(owner.uid())
                        && r["blockOwnerDeletion"].as_bool() == Some(true)
                });
                if blocks {
                    blocking += 1;
                }
                if child.deleting() {
                    continue; // already on its way
                }
                let path = child.path();
                // The policy propagates: a foreground delete two levels deep
                // that turns into a background delete one level down is not a
                // foreground delete.
                let opts = json!({
                    "apiVersion": "meta.k8s.io/v1",
                    "kind": "DeleteOptions",
                    "propagationPolicy": "Foreground",
                    "preconditions": {"uid":child.value["metadata"]["uid"],"resourceVersion":child.value["metadata"]["resourceVersion"]}
                });
                match self.api.delete_with_options(&path, &opts).await {
                    Ok(r) if r.status().is_success() || r.status().as_u16() == 404 => {
                        changed = true;
                        info!(
                            "gc: foreground delete of {} {}/{} (owner {} is going)",
                            child.resource.kind,
                            child.namespace(),
                            child.name(),
                            owner.name()
                        );
                    }
                    Ok(r) => warn!("gc: delete {path} returned {}", r.status()),
                    Err(e) => warn!("gc: delete {path} failed: {e}"),
                }
            }
            if blocking == 0 {
                self.remove_finalizer(owner, FOREGROUND_FINALIZER).await;
                changed = true;
                debug!(
                    "gc: {}/{} has no blocking dependents left",
                    owner.resource.kind,
                    owner.name()
                );
            }
        }
        anyhow::ensure!(
            incomplete == 0,
            "orphaning left {incomplete} owner(s) with dependents still referencing them; retrying"
        );
        Ok(changed)
    }

    /// Background propagation: a child whose controlling owner no longer
    /// exists is garbage.
    async fn background_cascade(
        &self,
        objects: &[Object],
        live: &HashSet<String>,
        seen_kinds: &HashSet<String>,
    ) -> bool {
        let mut changed = false;
        for obj in objects {
            if obj.deleting() {
                continue;
            }
            let owners = obj.owner_refs();
            if owners.is_empty() {
                continue;
            }
            // Upstream rule: an object is garbage when *every* owner is gone.
            // One live owner keeps it, whichever one is the controller.
            let mut any_live = false;
            let mut all_known = true;
            for owner in &owners {
                let kind = format!(
                    "{}/{}",
                    owner["apiVersion"].as_str().unwrap_or(""),
                    owner["kind"].as_str().unwrap_or("")
                );
                if !seen_kinds.contains(&kind) {
                    all_known = false;
                    break;
                }
                if live.contains(owner["uid"].as_str().unwrap_or("")) {
                    any_live = true;
                    break;
                }
            }
            if any_live || !all_known {
                continue;
            }

            let path = obj.path();
            match self.api.delete_observed(&path, &obj.value).await {
                Ok(r) if r.status().is_success() || r.status().as_u16() == 404 => {
                    changed = true;
                    info!(
                        "gc: deleted {} {}/{} — its owner is gone",
                        obj.resource.kind,
                        obj.namespace(),
                        obj.name()
                    );
                }
                Ok(r) => debug!("gc: delete {path} returned {}", r.status()),
                Err(e) => warn!("gc: failed to delete {path}: {e}"),
            }
        }
        changed
    }

    /// Remove one owner reference from a dependent. Returns whether the
    /// dependent is now free of that owner.
    async fn strip_owner(&self, child: &Object, owner_uid: &str) -> bool {
        let remaining: Vec<Value> = child
            .owner_refs()
            .into_iter()
            .filter(|r| r["uid"].as_str() != Some(owner_uid))
            .cloned()
            .collect();
        if remaining.len() == child.owner_refs().len() {
            return true; // nothing to do
        }
        // A *merge* patch, not a strategic one: strategic merge keys
        // ownerReferences by uid, so a shortened list removes nothing and the
        // dependent stays owned by an object that is about to disappear —
        // which the background pass then collects, the exact opposite of
        // orphaning.
        let patch = json!({"metadata": {"uid":child.value["metadata"]["uid"],"resourceVersion":child.value["metadata"]["resourceVersion"],"ownerReferences": remaining}});
        match self.api.patch_merge(&child.path(), &patch).await {
            Ok(_) => true,
            Err(e) => {
                warn!("gc: could not orphan {}: {e}", child.path());
                false
            }
        }
    }

    async fn remove_finalizer(&self, obj: &Object, finalizer: &str) {
        let remaining: Vec<Value> = obj
            .finalizers()
            .into_iter()
            .filter(|f| *f != finalizer)
            .map(|f| json!(f))
            .collect();
        let patch = json!({"metadata": {"uid":obj.value["metadata"]["uid"],"resourceVersion":obj.value["metadata"]["resourceVersion"],"finalizers": remaining}});
        if let Err(e) = self.api.patch_merge(&obj.path(), &patch).await {
            warn!("gc: could not clear {finalizer} on {}: {e}", obj.path());
        }
    }

    /// Delete Events whose lastTimestamp is older than `EVENT_TTL`.
    async fn expire_event(&self, ev: &Value) {
        let now = chrono::Utc::now();
        let ts = ev["lastTimestamp"]
            .as_str()
            .or_else(|| ev["eventTime"].as_str())
            .or_else(|| ev["metadata"]["creationTimestamp"].as_str());
        let stale = ts
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|t| {
                let expiry = t.with_timezone(&chrono::Utc) + EVENT_TTL;
                apimachinery::reactor::requeue_at_time(expiry);
                now >= expiry
            })
            .unwrap_or(false);
        if !stale {
            return;
        }
        let ns = ev["metadata"]["namespace"].as_str().unwrap_or("default");
        let name = ev["metadata"]["name"].as_str().unwrap_or("");
        if name.is_empty() {
            return;
        }
        let _ = self
            .api
            .delete_observed(&format!("/api/v1/namespaces/{ns}/events/{name}"), ev)
            .await;
    }
}

/// Every listable, deletable resource the apiserver serves itself —
/// built-ins and custom resources alike.
fn walked(discovered: &Discovered) -> Vec<Resource> {
    discovered.local.iter().flat_map(|(gv, list)| parse_resource_list(gv, list)).collect()
}

/// Pull the walkable resources out of an `APIResourceList`.
///
/// Subresources (`pods/status`) are not objects, and a resource the server
/// will not let us list or delete is one we can do nothing about.
fn parse_resource_list(group_version: &str, list: &Value) -> Vec<Resource> {
    list["resources"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .filter_map(|r| {
                    let name = r["name"].as_str()?;
                    if name.contains('/') || SKIP_RESOURCES.contains(&name) {
                        return None;
                    }
                    let verbs: Vec<&str> = r["verbs"]
                        .as_array()
                        .map(|v| v.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    if !verbs.contains(&"list") || !verbs.contains(&"delete") {
                        return None;
                    }
                    Some(Resource {
                        group_version: group_version.to_string(),
                        name: name.to_string(),
                        kind: r["kind"].as_str().unwrap_or("").to_string(),
                        namespaced: r["namespaced"].as_bool().unwrap_or(true),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn resource(gv: &str, name: &str, kind: &str, namespaced: bool) -> Resource {
        Resource {
            group_version: gv.into(),
            name: name.into(),
            kind: kind.into(),
            namespaced,
        }
    }

    #[test]
    fn paths_are_built_for_core_and_grouped_resources() {
        let pods = resource("v1", "pods", "Pod", true);
        assert_eq!(pods.list_path(), "/api/v1/pods");
        assert_eq!(
            pods.object_path("kube-system", "p1"),
            "/api/v1/namespaces/kube-system/pods/p1"
        );

        let rs = resource("apps/v1", "replicasets", "ReplicaSet", true);
        assert_eq!(rs.list_path(), "/apis/apps/v1/replicasets");
        assert_eq!(
            rs.object_path("default", "web-abc"),
            "/apis/apps/v1/namespaces/default/replicasets/web-abc"
        );

        let pv = resource("v1", "persistentvolumes", "PersistentVolume", false);
        assert_eq!(pv.object_path("", "pv1"), "/api/v1/persistentvolumes/pv1");
    }

    #[test]
    fn discovery_skips_subresources_and_read_only_kinds() {
        let list = json!({"resources": [
            {"name": "pods", "kind": "Pod", "namespaced": true,
             "verbs": ["create", "delete", "get", "list"]},
            {"name": "pods/status", "kind": "Pod", "namespaced": true,
             "verbs": ["get", "patch", "update"]},
            {"name": "componentstatuses", "kind": "ComponentStatus", "namespaced": false,
             "verbs": ["get", "list", "delete"]},
            {"name": "bindings", "kind": "Binding", "namespaced": true,
             "verbs": ["create"]},
            {"name": "events", "kind": "Event", "namespaced": true,
             "verbs": ["list", "delete"]},
        ]});
        let got = parse_resource_list("v1", &list);
        let names: Vec<&str> = got.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["pods"]);
    }

    #[test]
    fn custom_resources_are_discovered_like_any_other() {
        let list = json!({"resources": [
            {"name": "ciliumnetworkpolicies", "kind": "CiliumNetworkPolicy",
             "namespaced": true, "verbs": ["create", "delete", "get", "list", "watch"]}
        ]});
        let got = parse_resource_list("cilium.io/v2", &list);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].kind, "CiliumNetworkPolicy");
        assert_eq!(
            got[0].list_path(),
            "/apis/cilium.io/v2/ciliumnetworkpolicies"
        );
    }

    /// #407: `image.openshift.io` answered 503 and nothing in the cluster
    /// was collected. An orphan delete completes with a backend down.
    #[tokio::test]
    async fn an_orphan_delete_completes_while_an_aggregated_api_is_down() {
        use crate::apidiscovery::tests::{cluster, start, until};
        let fake = cluster();
        let deployment = "/apis/apps/v1/namespaces/a/deployments/web";
        let replicaset = "/apis/apps/v1/namespaces/a/replicasets/web-1";
        {
            let mut f = fake.lock().unwrap();
            f.down.push("/apis/stub.example.com".into());
            f.objects.insert(deployment.into(), json!({"apiVersion": "apps/v1", "kind": "Deployment", "metadata": {
                "name": "web", "namespace": "a", "uid": "d", "resourceVersion": "1",
                "deletionTimestamp": "2026-12-01T00:00:00Z", "finalizers": ["orphan"]}}));
            f.objects.insert(replicaset.into(), json!({"apiVersion": "apps/v1", "kind": "ReplicaSet", "metadata": {
                "name": "web-1", "namespace": "a", "uid": "r", "resourceVersion": "1",
                "ownerReferences": [{"apiVersion": "apps/v1", "kind": "Deployment", "name": "web", "uid": "d", "controller": true}]}}));
        }
        let (api, server) = start(&fake).await;
        let gc = tokio::spawn(async move { GarbageCollector::new(api).run().await });
        until(&fake, "the orphan finalizer cleared", |f| f.objects[deployment]["metadata"]["finalizers"] == json!([])).await;
        assert_eq!(fake.lock().unwrap().objects[replicaset]["metadata"]["ownerReferences"], json!([]));
        gc.abort();
        server.abort();
    }
}

struct Collection<'a> {
    gc: &'a GarbageCollector,
    resource: Resource,
    path: String,
    resources: Arc<Vec<Resource>>,
}
#[async_trait::async_trait]
impl Controller for Collection<'_> {
    fn name(&self) -> &'static str {
        "garbage-collector"
    }
    fn primary(&self) -> &str {
        &self.path
    }
    fn workers(&self) -> usize {
        2
    }
    fn dependencies(&self) -> Vec<Dependency> {
        self.resources
            .iter()
            .map(|r| Dependency {
                path: r.list_path(),
                route: Arc::new(|delta, primary| {
                    let mut keys = Vec::new();
                    for object in delta.old.iter().chain(delta.new.iter()) {
                        if let Some(uid) = object["metadata"]["uid"].as_str() {
                            keys.extend(owned::keys_at(primary, Index::Owner(uid.into())));
                        }
                    }
                    for index in &delta.affected {
                        if let Index::Owner(uid) = index {
                            if let Some(key) = primary.key_for_uid(uid) {
                                keys.push(key);
                            }
                        }
                    }
                    keys
                }),
            })
            .collect()
    }
    async fn reconcile(&self, value: &Value, _: &[Value], deps: &Deps) -> anyhow::Result<()> {
        let object = Object {
            resource: self.resource.clone(),
            value: value.clone(),
        };
        let uid = Key::of(value)?.uid;
        let mut objects = vec![object];
        let mut seen = HashSet::from([uid.clone()]);
        let mut children = Vec::new();
        for (i, resource) in self.resources.iter().enumerate() {
            for child in deps.feed(i).select(&Index::Owner(uid.clone()))? {
                if seen.insert(Key::of(&child)?.uid) {
                    children.push(objects.len());
                    objects.push(Object {
                        resource: resource.clone(),
                        value: child,
                    });
                }
            }
        }
        if objects[0].deleting()
            && objects[0]
                .finalizers()
                .iter()
                .any(|f| *f == FOREGROUND_FINALIZER || *f == ORPHAN_FINALIZER)
        {
            // The indexed view narrows normal work. Before releasing an owner
            // finalizer, confirm dependent membership authoritatively: a watch
            // can be connected yet still trail an externally created child.
            objects.truncate(1);
            children.clear();
            seen.clear();
            seen.insert(objects[0].uid().to_string());
            for resource in self.resources.iter() {
                let list = self.gc.api.list(&resource.list_path()).await?;
                let items = list["items"]
                    .as_array()
                    .ok_or_else(|| anyhow::anyhow!("invalid GC collection"))?;
                for child in items {
                    if child["metadata"]["ownerReferences"]
                        .as_array()
                        .is_some_and(|refs| {
                            refs.iter()
                                .any(|r| r["uid"].as_str() == Some(objects[0].uid()))
                        })
                        && seen.insert(Key::of(child)?.uid)
                    {
                        children.push(objects.len());
                        objects.push(Object {
                            resource: resource.clone(),
                            value: child.clone(),
                        });
                    }
                }
            }
        }
        self.gc
            .process_finalizers(&objects, &HashMap::from([(uid, children)]))
            .await?;
        let mut live = HashSet::new();
        let mut known = HashSet::new();
        // Cache absence is never authority for destructive background GC.
        for owner in objects[0].owner_refs() {
            let Some(resource) = self
                .resources
                .iter()
                .find(|r| owner["apiVersion"] == r.group_version && owner["kind"] == r.kind)
            else {
                return Ok(());
            };
            anyhow::ensure!(
                owner["uid"].as_str().is_some_and(|uid| !uid.is_empty()),
                "owner has no UID"
            );
            let name = owner["name"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("owner has no name"))?;
            let response = self
                .gc
                .api
                .get(&resource.object_path(objects[0].namespace(), name))
                .await?;
            if response.status().as_u16() != 404 {
                let current: Value = apimachinery::api_status::check(response).await?.json().await?;
                if current["metadata"]["uid"] == owner["uid"] {
                    live.insert(owner["uid"].as_str().unwrap_or("").into());
                }
            }
            known.insert(format!("{}/{}", resource.group_version, resource.kind));
        }
        self.gc
            .background_cascade(&objects[..1], &live, &known)
            .await;
        Ok(())
    }
}
struct Events<'a>(&'a GarbageCollector);
#[async_trait::async_trait]
impl Controller for Events<'_> {
    fn name(&self) -> &'static str {
        "event-retention"
    }
    fn primary(&self) -> &'static str {
        "/api/v1/events"
    }
    async fn reconcile(&self, ev: &Value, _: &[Value], _: &Deps) -> anyhow::Result<()> {
        self.0.expire_event(ev).await;
        Ok(())
    }
}
