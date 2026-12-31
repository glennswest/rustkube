//! Namespace controller.
//!
//! Ensures default ServiceAccount exists in each namespace.
//! Handles namespace deletion by cleaning up resources.
//!
//! The two do not wait on each other: provisioning needs no discovery (#401).
//! Termination empties what this apiserver stores whatever the aggregated
//! APIs' backends are doing, then reads and empties the aggregated APIs, and
//! finalizes only when every one of them answered and held nothing: with a
//! backend down the namespace is emptied and stays `Terminating`, as
//! upstream's does (#400).

use crate::apidiscovery::{self, Changes, Discovered};
use crate::owned::{self, Controller, Dependency, Deps};
use crate::runner::ApiClient;
use apimachinery::informer::Index;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, info, warn};

/// Aggregated objects are not watched, so nothing announces that they went.
const AGGREGATED_RECHECK: Duration = Duration::from_secs(5);

pub struct NamespaceController {
    api: Arc<ApiClient>,
}

impl NamespaceController {
    pub fn new(api: Arc<ApiClient>) -> Self {
        Self { api }
    }

    /// Default SA provisioning has its own pool, independent of discovery and
    /// of slow namespace teardown.
    pub async fn run(&self) {
        let provision = Provision(self);
        tokio::join!(owned::run(&self.api, &provision), self.terminate());
    }

    /// Discovery changes replace the bounded worker scope.
    async fn terminate(&self) {
        let changes = Changes::follow(&self.api);
        loop {
            let discovered = match apidiscovery::discover(&self.api).await {
                Ok(d) => d,
                Err(error) => {
                    warn!(%error, "namespace discovery failed; no cleanup authorized");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    continue;
                }
            };
            let terminate = Terminate {
                controller: self,
                resources: namespaced(&discovered),
                aggregated: discovered.aggregated.clone(),
            };
            tokio::select! {
                _ = owned::run(&self.api, &terminate) => {},
                _ = changes.differs(&self.api, &discovered) => {},
            }
        }
    }
}

/// Every namespaced (non-subresource) resource this apiserver serves itself,
/// so termination purges CRDs and built-ins alike. `(api_root, resource)`
/// pairs, e.g. `("/apis/apps/v1", "deployments")`.
fn namespaced(discovered: &Discovered) -> Vec<(String, String)> {
    discovered.local.iter().flat_map(|(gv, doc)| namespaced_in(gv, doc)).collect()
}

fn namespaced_in(group_version: &str, doc: &Value) -> Vec<(String, String)> {
    let can = |r: &Value, verb: &str| r["verbs"].as_array().is_some_and(|v| v.iter().any(|s| s == verb));
    doc["resources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["namespaced"] == true && can(r, "list") && can(r, "delete"))
        .filter_map(|r| r["name"].as_str())
        .filter(|name| !name.is_empty() && !name.contains('/'))
        .map(|name| (apidiscovery::root(group_version), name.to_string()))
        .collect()
}

/// Delete what the aggregated APIs hold in `namespace`; how many objects were
/// there. An API that does not answer is an error: unknown membership, never
/// permission to finalize.
async fn purge_aggregated(api: &ApiClient, namespace: &str, aggregated: &[String]) -> anyhow::Result<usize> {
    let mut found = 0;
    for gv in aggregated {
        let doc = apidiscovery::resource_list(api, gv).await?;
        for (root, resource) in namespaced_in(gv, &doc) {
            let collection = format!("{root}/namespaces/{namespace}/{resource}");
            let list = api.list(&collection).await?;
            let items = list["items"].as_array().ok_or_else(|| anyhow::anyhow!("invalid collection {collection}"))?;
            found += items.len();
            for item in items.iter().filter(|i| i["metadata"]["deletionTimestamp"].is_null()) {
                let path = format!("{collection}/{}", item["metadata"]["name"].as_str().unwrap_or(""));
                // A backend may show objects without a uid (the registry's
                // push-only ImageStreams): nothing to make a precondition of.
                if item["metadata"]["uid"].as_str().is_some_and(|u| !u.is_empty()) {
                    api.delete_observed(&path, item).await?;
                } else {
                    let response = api.delete(&path).await?;
                    if response.status().as_u16() != 404 {
                        apimachinery::api_status::check(response).await?;
                    }
                }
            }
        }
    }
    Ok(found)
}

/// Drive a Terminating namespace to deletion: purge every namespaced
/// resource in it, and once nothing remains, clear the `kubernetes`
/// finalizer via /finalize so the apiserver removes the namespace object.
async fn terminate_namespace(
    api: &ApiClient,
    namespace: &str,
    resources: &[(String, String)],
    aggregated: &[String],
    observed: &Value,
) -> anyhow::Result<()> {
    let mut remaining = 0usize;
    for (api_root, resource) in resources {
        let list_path = format!("{api_root}/namespaces/{namespace}/{resource}");
        // Failure is unknown membership, never permission to finalize.
        let list = api.list(&list_path).await?;
        let items = list["items"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("invalid collection {list_path}"))?;
        for item in items {
            if let Some(name) = item["metadata"]["name"].as_str() {
                let _ = api
                    .delete_observed(
                        &format!("{api_root}/namespaces/{namespace}/{resource}/{name}"),
                        item,
                    )
                    .await;
            }
        }
        remaining += items.len();
    }

    if remaining == 0 {
        let held = purge_aggregated(api, namespace, aggregated).await?;
        if held > 0 {
            debug!("Namespace {namespace} terminating: {held} aggregated object(s) deleted, checking again");
            apimachinery::reactor::requeue_after(AGGREGATED_RECHECK);
            return Ok(());
        }
        // Empty — clear the finalizer; the apiserver then deletes the object.
        let body = json!({
            "apiVersion": "v1",
            "kind": "Namespace",
            "metadata": { "name": namespace, "uid": observed["metadata"]["uid"], "resourceVersion": observed["metadata"]["resourceVersion"] },
            "spec": { "finalizers": [] }
        });
        // A refusal (409: the namespace was replaced or changed since it was
        // observed, #366) fails the pass, so it is retried on what is there now.
        api.update(&format!("/api/v1/namespaces/{namespace}/finalize"), &body)
            .await?;
        info!("Namespace {namespace} terminated (finalized)");
    } else {
        debug!("Namespace {namespace} terminating: purged {remaining} resource(s) this pass");
    }
    Ok(())
}

async fn ensure_default_service_account(api: &ApiClient, namespace: &str) -> anyhow::Result<()> {
    // `builder` and `deployer` too: the accounts build pods (#374) and Custom
    // deployer pods (#392) run as, as OpenShift's serviceaccounts controller
    // makes them in every namespace.
    for name in ["default", "builder", "deployer"] {
        ensure_service_account(api, namespace, name).await?;
    }
    Ok(())
}

async fn ensure_service_account(api: &ApiClient, namespace: &str, name: &str) -> anyhow::Result<()> {
    let path = format!("/api/v1/namespaces/{namespace}/serviceaccounts/{name}");
    let resp = api.get(&path).await?;

    if resp.status().is_success() {
        return Ok(()); // Already exists
    }

    anyhow::ensure!(
        resp.status().as_u16() == 404,
        "cannot observe {name} ServiceAccount: {}",
        resp.status()
    );
    let sa = json!({
        "apiVersion": "v1",
        "kind": "ServiceAccount",
        "metadata": {
            "name": name,
            "namespace": namespace
        }
    });

    api.create(
        &format!("/api/v1/namespaces/{namespace}/serviceaccounts"),
        &sa,
    )
    .await?;
    info!("Created {name} ServiceAccount in {namespace}");
    Ok(())
}

fn route_namespace(
    delta: &apimachinery::informer::Delta,
    primary: &apimachinery::informers::Feed,
) -> Vec<apimachinery::informer::Key> {
    delta
        .old
        .iter()
        .chain(delta.new.iter())
        .flat_map(|object| {
            owned::keys_at(
                primary,
                Index::Name(
                    "".into(),
                    object["metadata"]["namespace"]
                        .as_str()
                        .unwrap_or("")
                        .into(),
                ),
            )
        })
        .collect()
}
fn terminating(ns: &Value) -> bool {
    !ns["metadata"]["deletionTimestamp"].is_null() || ns["status"]["phase"] == "Terminating"
}
struct Provision<'a>(&'a NamespaceController);
struct Terminate<'a> {
    controller: &'a NamespaceController,
    resources: Vec<(String, String)>,
    /// Group-versions a backend serves: read when the rest is empty.
    aggregated: Vec<String>,
}
#[async_trait::async_trait]
impl Controller for Provision<'_> {
    fn name(&self) -> &'static str {
        "namespace-provision"
    }
    fn primary(&self) -> &'static str {
        "/api/v1/namespaces"
    }
    fn dependencies(&self) -> Vec<Dependency> {
        vec![Dependency {
            path: "/api/v1/serviceaccounts".into(),
            route: Arc::new(route_namespace),
        }]
    }
    async fn reconcile(&self, ns: &Value, _: &[Value], _: &Deps) -> anyhow::Result<()> {
        if !terminating(ns) {
            ensure_default_service_account(
                &self.0.api,
                ns["metadata"]["name"].as_str().unwrap_or(""),
            )
            .await?;
        }
        Ok(())
    }
}
#[async_trait::async_trait]
impl Controller for Terminate<'_> {
    fn name(&self) -> &'static str {
        "namespace-terminate"
    }
    fn primary(&self) -> &'static str {
        "/api/v1/namespaces"
    }
    fn dependencies(&self) -> Vec<Dependency> {
        self.resources
            .iter()
            .map(|(root, resource)| Dependency {
                path: format!("{root}/{resource}"),
                route: Arc::new(route_namespace),
            })
            .collect()
    }
    async fn reconcile(&self, ns: &Value, _: &[Value], deps: &Deps) -> anyhow::Result<()> {
        if !terminating(ns) {
            return Ok(());
        }
        let name = ns["metadata"]["name"].as_str().unwrap_or("");
        // Ordered deletion (#285, upstream's OrderedNamespaceDeletion, GA in
        // 1.34): the Pods go first, and nothing else is deleted while any is
        // left, so a Pod never outlives the NetworkPolicy, Secret or
        // ServiceAccount it runs under. A Pod's deletion wakes this
        // namespace again (`route_namespace`).
        let is_pods = |r: &(String, String)| r.0 == "/api/v1" && r.1 == "pods";
        let pods = self.resources.iter().position(is_pods);
        let order: Vec<usize> = pods.into_iter().chain((0..self.resources.len()).filter(|i| Some(*i) != pods)).collect();
        let mut remaining = 0;
        for i in order {
            let (root, resource) = &self.resources[i];
            let items = deps.feed(i).select(&Index::Namespace(name.into()))?;
            remaining += items.len();
            let pods_left = (Some(i) == pods).then_some(items.len()).filter(|n| *n > 0);
            for item in items {
                if !item["metadata"]["deletionTimestamp"].is_null() {
                    continue;
                }
                let item_name = item["metadata"]["name"].as_str().unwrap_or("");
                self.controller
                    .api
                    .delete_observed(
                        &format!("{root}/namespaces/{name}/{resource}/{item_name}"),
                        &item,
                    )
                    .await?;
            }
            if let Some(n) = pods_left {
                // Pods still there: the rest waits for the next pass.
                debug!("Namespace {name} terminating: waiting for {n} Pod(s) before the rest");
                return Ok(());
            }
        }
        if remaining == 0 {
            // Confirm absence with authoritative paginated reads before removing
            // the Namespace finalizer; a synced watch may still trail new writes.
            terminate_namespace(&self.controller.api, name, &self.resources, &self.aggregated, ns).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apidiscovery::tests::{cluster, start, until};

    const NS: &str = "/api/v1/namespaces/gone";
    const FINALIZE: &str = "PUT /api/v1/namespaces/gone/finalize";
    const WIDGET: &str = "/apis/stub.example.com/v1/namespaces/gone/widgets/w";

    fn ns(name: &str, deleting: bool) -> Value {
        let mut v = json!({"apiVersion": "v1", "kind": "Namespace", "metadata": {"name": name, "uid": name, "resourceVersion": "1"}});
        if deleting {
            v["metadata"]["deletionTimestamp"] = json!("2026-12-01T00:00:00Z");
        }
        v
    }

    /// #400, #401: with an aggregated API down, a new namespace still gets
    /// its accounts and a deleted one is emptied, but not finalized.
    #[tokio::test]
    async fn a_backend_that_is_down_holds_only_the_finalizer() {
        let fake = cluster();
        let configmap = "/api/v1/namespaces/gone/configmaps/c";
        {
            let mut f = fake.lock().unwrap();
            f.down.push("/apis/stub.example.com".into());
            f.objects.insert(NS.into(), ns("gone", true));
            f.objects.insert("/api/v1/namespaces/new".into(), ns("new", false));
            f.objects.insert(configmap.into(), json!({"metadata": {"name": "c", "namespace": "gone", "uid": "c", "resourceVersion": "1"}}));
        }
        let (api, server) = start(&fake).await;
        let task = tokio::spawn(async move { NamespaceController::new(api).run().await });
        until(&fake, "the default ServiceAccount", |f| f.objects.contains_key("/api/v1/namespaces/new/serviceaccounts/default")).await;
        until(&fake, "the ConfigMap deleted", |f| !f.objects.contains_key(configmap)).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(!fake.lock().unwrap().writes.iter().any(|w| w == FINALIZE), "finalized without reading the aggregated API");
        task.abort();
        server.abort();
    }

    /// An aggregated object with no uid is deleted, and only then is the
    /// namespace finalized.
    #[tokio::test]
    async fn aggregated_objects_go_before_the_finalizer() {
        let fake = cluster();
        {
            let mut f = fake.lock().unwrap();
            f.objects.insert(NS.into(), ns("gone", true));
            f.objects.insert(WIDGET.into(), json!({"metadata": {"name": "w", "namespace": "gone"}}));
        }
        let (api, server) = start(&fake).await;
        let task = tokio::spawn(async move { NamespaceController::new(api).run().await });
        until(&fake, "the namespace finalized", |f| f.writes.iter().any(|w| w == FINALIZE)).await;
        let writes = fake.lock().unwrap().writes.clone();
        let at = |w: &str| writes.iter().position(|x| x == w);
        assert!(at(&format!("DELETE {WIDGET}")).is_some_and(|d| Some(d) < at(FINALIZE)), "{writes:?}");
        task.abort();
        server.abort();
    }
}
