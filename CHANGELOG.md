# Changelog

## Unreleased — turbomode (runtime acceptance pending)

### 2026-12-01
- **docs:** Remove the unmeasured conformance chunk duration estimate; keep the timeout defaults and MANIFEST description verified against the scripts (#406).

### 2026-11-26
- **build:** The control-plane goldens build here (#403, stormcentral#1836: stage mode retired). `deploy/build-golden.sh <rustkube-apiserver|rustkube-controller-manager|rustkube-scheduler> OUT` (stormcentral's `tree` contract, execs `deploy/build-image.sh`) writes each golden's tree from this checkout. Each tree holds `usr/bin/kube-<component>` (static musl, `--locked`, release profile), the stormdbase mount points with `/stormd` linked to the release's stormd at `/.stormd` (stormcentral#1628 phase 3) and stormd's applets, and a default `etc/stormd/config.toml`: only the component's own `[[process]]` and API probe, with the stage's flags. The apiserver's tree also gets an empty `etc/kubernetes/manifests.d`. Per the master's option A, stormcos's 67 cluster manifests, the node's stormcert mints and server config, the static pod specs and stormcert's binaries are not in these images: they move to stormcos's content golden and stormcert's own, and the stage keeps building the goldens nodes run until that half exists. GOLDEN_ARCH x86_64, or aarch64 via cargo-zigbuild. `deploy/check-image.sh [stormcos checkout]` builds and inspects the three trees, checks that two builds of a commit give the same bytes, and runs stormcos's `gen-static-pod.py` on each, comparing the command and args with the stage recipe's

### 2026-11-25
- **feat:** Image triggers (#386, sc#162): `oc set triggers` has real function. A new controller-manager controller, OpenShift's `pkg/image/trigger`, follows every ImageStream through the aggregator while `v1.image.openshift.io` is Available (its own reflector, keyed by namespace/name, since a push-only stream has no uid). When a tag moves: a Deployment, DaemonSet, StatefulSet or CronJob with the `image.openshift.io/triggers` annotation gets the tag's image in the container its `fieldPath` names, and rolls (`paused` triggers left; Jobs not followed, their template is immutable); a DeploymentConfig's automatic ImageChange trigger gets it in its containers and `lastTriggeredImage`, and the DC controller makes a version (`triggerActivated`: cause ImageChange; the first version waits for every image trigger); a BuildConfig's ImageChange trigger starts a build with `triggeredByImage`. **DeploymentConfigs:** ImageChange triggers and `tagImages` hooks are no longer refused: validated as upstream's (a container an image trigger names may have no image yet), `instantiate` runs `processTriggers` and `canTrigger` (a 400 while a trigger is unresolved), a rollback turns image triggers manual, and the deployer tags a `tagImages` hook's images into their ImageStreamTags (`create imagestreamtags` added to the controller-manager's role for a stream with no object yet). **BuildConfigs:** ImageChange (own `from` or the strategy's) and GitHub/Generic/GitLab/Bitbucket webhook triggers are validated as upstream's and run; an ImageStreamTag/ImageStreamImage `from` is resolved from the registry (`Local` reference policy honoured) instead of always failing; `instantiate` records each trigger's image in `lastTriggeredImageID` and `status.imageChangeTriggers` and refuses the same image twice; `POST buildconfigs/<name>/webhooks/<secret>/<type>` starts a build (secret or `secretReference` `WebHookSecretKey`, else 401; GitHub/Gogs push on the config's branch, ping → 200 no build; GitLab, Bitbucket, generic JSON/YAML with `allowEnv`), under `system:webhook` bound to `system:authenticated` (`system:webhooks`). RBAC path parsing takes what follows a subresource as its own (upstream's RequestInfo). Units in `apimachinery::imagestream`, `imagetrigger`, `deploymentconfig`, `deployment_configs`, `builds`; new rig `image-triggers` (suite `rigs`); rigs `builds` and `deploymentconfigs` updated for what is no longer refused
- **feat:** Image policy admission (#385, sc#162): `oc set image-lookup` has real function. On a create or update of a Pod, ReplicationController, DeploymentConfig, Deployment, ReplicaSet, StatefulSet, DaemonSet, Job (create only) or CronJob, a local image name (`<stream>[:<tag>]`, no registry or namespace) is resolved to the ImageStreamTag's `image.dockerImageReference` by digest when the tag's `lookupPolicy.local` is set (`oc set image-lookup <stream>`), or whatever the stream says when the object or its pod template carries `alpha.image.policy.openshift.io/resolve-names: "*"` (`oc set image-lookup deploy/web`). A tag the resolving stream lacks becomes `<dockerImageRepository>:<tag>`. Ported from apiserver-library-go `imagepolicy` under its default config: containers, init containers and image volumes; subresources and controller-owned objects skipped; an unchanged image on update not looked up again unless the annotation changed. ImageStreams are the registry's (option A, stormblock-registry#258): read through the `image.openshift.io/v1` APIService as `system:apiserver`, 2 s per lookup. **Anything that cannot be resolved is left as written; a write is never refused**, and after the first failure to reach the registry the write's remaining images are not looked up. Builds' `from` are not resolved. Runs before the admission webhooks. Units in `image_policy`; new rig `image-policy` (suite `rigs`)
- **fix:** Aggregated discovery lists an aggregated API's resources (#385). Its versions were listed without resources, `freshness: Stale`, and client-go drops a Stale version outright, so `oc` could not map `imagestreams` (or any aggregated resource) once the registry's APIService existed. The availability check now keeps the backend's `APIResourceList` from its discovery GET, and discovery serves it `Current`, as upstream's aggregator does; Stale until a check has passed, and again after one fails. Unit `an_aggregated_version_lists_its_backends_resources_once_checked`
- **fix:** `routes/status` is served (#397, from stormcos#1491). Discovery and RBAC listed it, but no route did, so `PATCH …/routes/<name>/status` was a 404 and stormlb (stormlb#48) could not write a Route's `status.ingress`, leaving `oc` no host for any Route. `/apis/route.openshift.io/v1/namespaces/{ns}/routes/{name}/status` now answers get, put and patch (merge, JSON, strategic), writing only `status`, as the other status subresources. Status belongs to it, as OpenShift's Route strategy: a create drops the body's status, and a PUT, PATCH or apply of the Route keeps the stored one. Unit `routes_status_is_served_and_owns_status` drives the router over HTTP
- **fix:** `minReadySeconds` is honoured (#379, found on #369). Before, a pod counted as available the moment it was Ready. Now it is available once its Ready condition has been True for the workload's `minReadySeconds`, counted from that condition's `lastTransitionTime`, as upstream's `IsPodAvailable`. A controller that finds a Ready pod not yet available runs again when that pod will be. This covers `availableReplicas` (ReplicaSet and ReplicationController, so a DeploymentConfig's acceptance and rolling updater too; StatefulSet now reports it), `numberAvailable`/`numberUnavailable` and the rolling update (DaemonSet), and OrderedReady creation (StatefulSet). A Deployment's new ReplicaSet carries the Deployment's `minReadySeconds`, kept in step as upstream's `getNewReplicaSet`, so its rollout waits too. One helper, `availability`, replaces four copies of `is_pod_ready`. Units per controller; rig `min-ready` (suite `rigs`)
- **feat:** A DeploymentConfig's **Custom** strategy runs (#392, from #375). Before, it was refused. OpenShift's deployer pod `<rc>-deploy` runs `customParams.image` with its `command` and `environment`, plus `OPENSHIFT_DEPLOYMENT_NAME`/`_NAMESPACE`, the strategy's resources, labels and annotations, and the version's scheduling. It runs once as the namespace's `deployer` ServiceAccount and is owned by the version. The image does the rollout through the API. The version's phase follows the pod, and a failed pod's reason becomes the version's. `oc logs dc/…` serves the pod's log, falling back to the copy kept on the version once the pod is gone or its node is unreachable. Every namespace gets the `deployer` ServiceAccount (controller-manager) and the `system:deployers` RoleBinding to OpenShift's `system:deployer` ClusterRole (apiserver). The per-namespace bindings watcher, formerly #374's `system:image-builders` alone, is now `default_rolebindings`. Still refused: a Custom strategy without an image (there is no default deployer image) and `customParams` on Rolling/Recreate, which would swap a deployer image those in-process rollouts don't have. Ported from openshift-controller-manager `makeDeployerPod` and bootstrappolicy. Units in both crates; rig `deploymentconfigs` section 8. Proving a real image's output on a node needs a test machine.

### 2026-11-24
- **merge:** #374 (`build.openshift.io` Builds and BuildConfigs, entry under 2026-11-23) is on main: `main` fast-forwarded to `issue-374-v2` (bde4c1d) with the owner's approval. From here `main` serves Builds and the controller-manager may `use` the `privileged` SCC. Its check, a real Docker build that pushes and is then pruned, still waits on the builder image (stormcos#1558). Rig `builds` waits on stormcluster#128
- **feat:** `quota.openshift.io/v1` ClusterResourceQuotas are served and enforced across the namespaces they select (#391, sc#50): `oc create clusterresourcequota`, `oc get|describe clusterresourcequota|clusterquota` and `oc get|describe appliedclusterresourcequota` work. Ported from openshift-apiserver `pkg/quota` (validation, strategies, `appliedclusterresourcequota`, printer), library-go `clusterquotamapping`, apiserver-library-go's `quota.openshift.io/ClusterResourceQuota` admission and cluster-policy-controller's `clusterquotareconciliation`. `clusterresourcequotas` are cluster-scoped, stored, with `/status` and short name `clusterquota`: a create starts with an empty status, an object write keeps the status, a status write keeps the spec; OpenShift's validation (a selector restricting nothing, label selector operators/values/keys, annotation keys, `hard` names standard or qualified, non-negative, whole for counts, known scopes). A namespace is selected when the label selector (if set) matches its labels and each annotation named is on it with that value. **Enforcement** is ResourceQuota admission's (#124), extended: each ClusterResourceQuota selecting the namespace is checked as the ResourceQuota `{spec.quota, status.total}` (same refusals: `exceeded quota`, `must specify`, `status unknown` before the first pass) and charged by compare-and-swap to `status.total.used` and the namespace's `status.namespaces[]` entry, in one plan with the namespace's ResourceQuotas, every charge given back when one refuses. **Status** is the controller-manager's new `clusterresourcequota` controller's: each selected namespace's usage by the ResourceQuota controller's rules (now shared, `usage_in`) and their total; woken by the counted kinds and Namespaces, every 5 minutes otherwise, a lower total held back 5 s after a charge. **AppliedClusterResourceQuotas** (namespaced, get/list): the quotas selecting the namespace; `view`/`edit`/`admin` may read them. `oc get` prints NAME, LABELS SELECTOR, ANNOTATIONS SELECTOR. Units in `cluster_quota`, `quota_admission`, `apimachinery::quota`, `clusterresourcequota`, `table`; new rig `cluster-quota` (suite `rigs`)
- **fix:** A single-object GET answers a Table when the client asks for one (found on #391): `oc get <kind> <name>` printed only NAME and AGE for every kind, since only lists were converted. The generic cluster and namespaced GETs, `users/~` and `useridentitymappings/{name}` now answer with the kind's columns, as upstream's
- **feat:** `user.openshift.io/v1` Users, Identities and UserIdentityMappings are served, with a User's identities mapped (#390, sc#50): `oc create user|identity|useridentitymapping`, `oc get user|identity|useridentitymapping` and `oc whoami` work. Ported from openshift/oauth-apiserver `pkg/user` (validation, the user/identity/mapping strategies, the user registry's `~`, `useridentitymapping/rest.go`, the printers) and apiserver-library-go's `ValidateUserName`. `users` and `identities` are cluster-scoped and stored by the generic handlers (every verb): a User's `groups` is cleared on every write and written `null`, an empty `identities` omitted; an Identity is named `<providerName>:<providerUserName>` by the server, provider and login fixed on update, `user: {}` until mapped; OpenShift's validation messages. `useridentitymappings` (create, get, update, delete — no list) are not stored: create links an Identity and a User (`identity.user` = the User's name and uid, `user.identities` gains the Identity, sorted), get reads the link (both halves agreeing; name, uid and resourceVersion are the Identity's), PUT moves it to another User (the old one lets it go; a PUT of an unmapped Identity creates the mapping), delete undoes it; AlreadyExists for a mapped Identity, 422 `referenced identity|user does not exist`; `?dryRun=All` writes nothing (OpenShift's mapping REST ignores it). `users/~` is the requester, the stored User with the request's groups or one made from the request (a ServiceAccount, or no User object); the `basic-user` ClusterRole grants `get` on `users` named `~`, as OpenShift's. `oc get users|identities|useridentitymapping` print OpenShift's columns. Not here: an identity provider — nothing authenticates through an Identity. Units in `user_identities` (validation, strategies, create/update/delete of mappings incl. a half link and a recreated User, dry run, `~`), `table`, `handlers::project` (basic-user's `~`); new rig `oc-users` (suite `rigs`)

### 2026-11-23
- **feat:** `build.openshift.io/v1` Builds and BuildConfigs with their controllers (#374, sc#151, sc#162): `oc start-build`, `oc cancel-build`, `oc logs build/…|bc/…`, `oc get bc|builds`, `oc set build-hook|build-secret` and `oc adm prune builds` have real function. The API is OpenShift's (`buildconfigs/instantiate`, `builds/clone`, `builds/log`, `builds/details`; defaults and validation; BuildByStrategy with `system:build-strategy-docker|source|custom`; `oc get` columns). The controller-manager's `build` controller runs a build when its run policy lets it (Serial, SerialLatestOnly, Parallel) in OpenShift's build pod, from **OpenShift's builder image** (`--build-image`, default origin-docker-builder 5.0.0 by digest), which clones, builds, runs the post-commit hook and pushes with the mounted secrets; the build's phase, timestamps, duration and log snippet follow the pod; `status.cancelled` deletes it; history limits prune. Its `buildconfig` controller starts a ConfigChange-triggered config's first build. Build pods are privileged (buildah): the controller-manager may now `use` the `privileged` SCC (#374, option A — this SCC only). On a stormcos node the node paths are emptyDirs; `--build-insecure-registries` writes the registries a build may reach over HTTP into its `registries.conf`. Every namespace gets a `builder` ServiceAccount and the `system:image-builders` RoleBinding (to `system:image-builder`). Refused: JenkinsPipeline, Binary sources, webhook and ImageChange triggers, a Custom build's `exposeDockerSocket`. Ported from openshift-apiserver and openshift-controller-manager `pkg/build`. Units in `builds` (both crates); rig `builds` (suite `rigs`). Proving a real Docker build pushes on a node needs the builder image there (stormcos)
- **test:** No secret-looking test values (#393, stormcentral#1679 secret scan at 7e517dc61971: three findings, all test fixtures, none a real secret). The ServiceAccount unit tests' RSA keypair is generated once per test run (`rsa` 0.9, a dev-dependency of `apiserver` only, since ring cannot generate RSA; built at opt-level 3 in dev/test) instead of committed as `pkg/apiserver/testdata/sa-test.key`/`.pub`, which are removed. The bootstrap-token test secret `0123456789abcdef` is now the low-entropy `example000000000` in `bootstrap_token` and the `bootstrap-token` and `cluster-info` rigs. No allowlist was needed; production code is unchanged
- **feat:** `apps.openshift.io/v1` DeploymentConfigs with their controllers (#375, sc#151, sc#162): `oc rollout latest|status|history|undo|cancel|retry`, `oc rollback`, `oc logs dc/…`, `oc scale dc/…`, `oc set deployment-hook` and `oc adm prune deployments` have real function. The API is OpenShift's (`instantiate`, `rollback`, `log`, `scale`, `status`; defaults, validation, the spec/status strategies; `oc get dc` columns); each version is a ReplicationController `<dc>-<version>` with OpenShift's annotations, made by the controller-manager's `deploymentconfig` controller (ConfigChange trigger, an older running rollout cancelled, the last complete version kept at `spec.replicas`, `revisionHistoryLimit`, status and conditions as upstream's). The rollout is the controller-manager's `deployer` — **no deployer pod** (#375, option A): Rolling (kubectl's rolling updater) and Recreate (accept one pod, then scale), lifecycle hooks as pods `<rc>-hook-pre|mid|post` from the named container's image with `failurePolicy` (Abort, Retry: the pod restarts, Ignore), `activeDeadlineSeconds`, cancel and retry; the deployer's log is recorded on the ReplicationController (`deploy.rustkube.io/log`) and served by `deploymentconfigs/log`. Refused, as nothing here can run them: the Custom strategy, `tagImages` hooks, ImageChange triggers. The controller-manager may now create ReplicationControllers; `admin`/`edit`/`view` cover DeploymentConfigs. Ported from openshift-apiserver, openshift-controller-manager and oc's deployer. Units in `deployment_configs`, `deploymentconfig`, `table`; rig `deploymentconfigs` (suite `rigs`)
- **feat:** Zero-touch onboarding (#388, stormcentral#1676). **`kube-public/cluster-info`** is published and signed, as kubeadm plus upstream's `bootstrapsigner`: the controller-manager's new `bootstrapsigner` controller writes `data.kubeconfig` (one cluster: `server` its `--apiserver` URL, `certificate-authority-data` the bundle it publishes as `kube-root-ca.crt`; a changed one is put back) and, for each Secret `kube-system/bootstrap-token-<id>` with `usage-bootstrap-signing: "true"` that is well formed and not expired, `jws-kubeconfig-<id>`: the detached HS256 JWS over `kubeconfig` keyed with the token's secret (`<header>..<signature>`, header `{"alg":"HS256","kid":"<id>"}`), exactly what kubeadm's discovery recomputes. A deleted, non-signing or expired token's signature is removed (requeued at the earliest expiration); other keys are left. It runs when the root CA publisher does (a CA bundle is configured). `system:anonymous` may `get` that ConfigMap and nothing else there (bootstrap Role + RoleBinding `system:bootstrap-signer-clusterinfo` in kube-public, with `--anonymous-auth` on, its default). **stormcentral's client CSR**: a bootstrapper in `system:bootstrappers:stormcentral` may also create a `kubernetes.io/kube-apiserver-client` CSR whose PKCS#10 subject is exactly `CN=stormcentral` (with `O=stormcentral:forge` or no O, no other attribute), with no SANs and `usages` within `client auth`/`digital signature`/`key encipherment`, including `client auth`; it reads only its own, as for forge-node; anything else from a bootstrapper is refused as before. Approval stays the approver's (stormcert). Units in `bootstrapsigner` (HMAC against RFC 4231, the signature against an independent computation, which tokens sign, desired data), `csr_admission` and `rbac_engine`; new rig `cluster-info` (suite `rigs`)

### 2026-11-21
- **feat:** `security.openshift.io/v1` SecurityContextConstraints as objects, and the three PodSecurityPolicy reviews (#373, sc#151): `oc get scc`, `oc describe scc`, `oc adm policy scc-review` and `scc-subject-review` work. SCCs are cluster-scoped (short name `scc`), every verb, with OpenShift's defaulting (`SetDefaults_SCC`) and validation on every write; `oc get scc` prints the SCC CRD's columns as OpenShift does (`["NET_BIND_SERVICE"]`, `<no value>`). `anyuid`, `restricted-v2` and `privileged` are created at boot when missing, with OpenShift's fields, and left as an administrator made them; the ClusterRoleBinding `system:openshift:scc:restricted-v2` grants `restricted-v2` to `system:authenticated` (created once). **Pod admission now runs on the stored SCCs**, ported from apiserver-library-go's `sccadmission`/`sccmatching` and strategy packages: a provider per SCC with the namespace's preallocated UID/group ranges, ordered by priority, restrictiveness points and name; usable by the pod's ServiceAccount (asked first) or the requester through the SCC's `users`/`groups` or RBAC `use`; the first that admits the pod wins, and the pod records `security.openshift.io/validated-scc-subject-type`; `openshift.io/required-scc` restricts it to that SCC; pods are refused while a built-in is missing. So an SCC an administrator creates is taken by admission. Differences from the #321 chooser, all OpenShift's behaviour: `restricted-v2` allows only the first group of the range as `fsGroup`, and refuses unsafe sysctls; pods get the `seccomp.security.alpha.kubernetes.io/pod` annotation with the field; `anyuid` drops `MKNOD` and allows no seccomp profile (a pod setting one goes on to the next SCC); messages and field paths are upstream's (`.spec.hostNetwork`, the doubled `.containers[0].containers[0].hostPort`). The reviews (namespaced, create only, `admin` may create them) answer from the same providers, with OpenShift's quirks. No SELinux MCS levels are assigned, as before: a `MustRunAs` SELinux strategy is enforced only when the SCC names a level. Units in `scc_policy`, `scc`, `handlers::scc_review`, `table`; rigs `scc-restricted` (a custom SCC by priority, an invalid SCC, a subject review) and `oc-adm` (`get scc`, `describe scc`, `scc-subject-review -u/-g/self`, `scc-review -z`)
- **feat:** `user.openshift.io/v1` Groups are served, and a Group's users carry it at authentication (#372, sc#151): `oc adm groups new|add-users|remove-users` and `oc adm prune groups` work against rustkube. Groups are cluster-scoped, stored as written by the generic handlers (CRUD, watch, RBAC; `users: null` when empty, as OpenShift serializes it; `oc get groups` prints NAME and USERS) and validated as OpenShift's `ValidateGroup`: the name a path segment with no `:` and not `~` (so no Group is a `system:` group), each user non-empty and of the same shape, except that a ServiceAccount user name `system:serviceaccount:<ns>:<name>` may be listed, since StormCOS's users are ServiceAccounts in `storm-users`. Every authenticated request (x509, static or bootstrap token, JWT) from a user a Group lists carries the Group's name, read from the watch cache's view of the Groups and rebuilt when one changes (the datastore when there is no cache), so a RoleBinding to the Group grants its members; TokenReview reports the same groups. Impersonation carries only the groups it names. `/apis` lists the group; Users and Identities are not served. Units in `user_groups`, `auth` (`a_group_listing_the_user_is_among_its_groups`) and `table`; rig `oc-adm` runs the verbs and checks the grant by SSAR and SelfSubjectReview
- **fix:** A Route list is a `RouteList` of `route.openshift.io/v1` (found working on #372): `routes` was missing from the list-kind and apiVersion tables, so `GET …/routes` answered kind `routesList`, apiVersion `v1`, and a watch's tombstones said the same, which a typed client cannot decode. The discovery test now checks every generic resource's apiVersion as well as its list kind

### 2026-11-20
- **fix:** The startup manifest applier prunes when the last manifest is removed, and keeps its inventory across a moved `--manifest-dir` (#378). Finding f25b22881436: an existing directory with no manifests returned before reading the inventory, so the objects of a deliberately removed last file stayed forever; now it prunes everything recorded, while an absent or unlistable directory, or one whose every manifest is a dangling link (its pallet not mounted), prunes nothing and keeps the record. Finding 96a66790f5c4: an inventory recorded under another path was replaced by an empty one, so what the move dropped could never be pruned; the inventory no longer depends on the path (the stored `manifest-dir` is informational) and a moved directory prunes as any start. An empty directory with no inventory writes none. Units `a_moved_manifest_dir_keeps_its_inventory`, `removing_the_last_manifest_prunes_its_objects`, `an_empty_directory_with_no_inventory_writes_none`
- **fix(security):** A failed namespace or project create no longer spends an SCC UID block (#377, review finding 5a63ec20536a). Namespace admission took a block from the finite pool (100,000) before the create could fail, so any self-provisioner repeating `oc new-project` of an existing name (or a create an admission webhook refuses) spent a block per 409 while creating nothing, until namespace and project creation failed for everyone. Now a name already taken is refused before a block is taken, and a block taken for a create that then fails with a 4xx is given back: the allocator's `next` steps back when nothing was handed out since, else the block joins a `released` list in the allocation record that is handed out first. A 5xx from the datastore (the namespace may have been written) keeps its block. A block stored on a namespace is still never handed out again. Cluster POST, ProjectRequest, the startup manifests and the lazy range backfill all give back. Units `an_existing_name_takes_no_block`, `a_failed_create_gives_its_block_back`
- **fix(security):** Removing a public key from `--service-account-key-file` revokes its tokens (#371, review finding c6cb83387661). Every reload used to copy the whole previous verification set into a "retired" set that verify accepted, so a compromised key dropped from the file, with the signing key unchanged, kept authenticating until some later file change or a restart, while the reload's log read as if it were gone. Now only a replaced *signing* key is kept, and only when the new signing key is a different one (the old key's tokens verify against none of the new public keys, the #298 pair swap), for 24 h after the reload (`RETIRED_SIGNER_OVERLAP_SECS`, a day of upstream kubelet token refresh); a later reload keeps it to that same deadline. The log names the kept key and its deadline. Units `a_removed_verification_key_is_revoked_at_once`, `a_signing_key_change_keeps_only_the_replaced_signer`, and the overlap's end in `a_replaced_pair_is_used_without_a_restart`; rig `sa-key-reload` removes an added key and gets 401
- **feat:** DaemonSet rolling update (#369, stormcos#811). Pods are labelled `controller-revision-hash` (the pod template's FNV-1a hash, as the Deployment's `pod-template-hash`) and `pod-template-generation`. Under `updateStrategy.type: RollingUpdate` (the default) a pod of an older template — or one made before pods carried the label, so a keep-data install's or an in-place update's pods follow the applied manifest — is replaced as upstream's `rollingUpdate`: at most `maxUnavailable` (default 1, a percentage rounded up) nodes without a Ready pod at once, an old pod not Ready replaced at once; with `maxSurge` the new pod starts beside the old and the old goes once the new is Ready. `OnDelete` keeps old pods. `updatedNumberScheduled` counts nodes with a current-template pod (it counted every pod), and the status counts are per node, as upstream. On the first controller-manager carrying this, every existing DaemonSet pod (no hash label yet) is rolled once, one node at a time. Units on the plan; rig `daemonset-nodes` (one node at a time while the replacement is not Ready, then all; OnDelete keeps its pods)
- **fix:** The startup manifest applier no longer loses a namespace's contents to a transient failure, nor prunes before the replacement exists (#368). Finding de2ea73c2f21: a document in a Namespace queued for retry is held behind it in the retry queue, not attempted — a Namespace whose write failed once, with the store back before its ConfigMap was reached, made the ConfigMap NamespaceLifecycle's NotFound, a refusal dropped from the retries, so the retry created the Namespace and never its contents. Finding 89bec8a64dff: pruning waits until every document applied — at the end of the pass, or when its background retries have all landed; a refused document or a retry given up prunes nothing (the inventory records the old objects beside the new), so a network-flavour switch whose new DaemonSet was malformed or not yet written no longer deletes the working one. Units `a_document_waits_for_its_namespace_to_be_retried`, `nothing_is_pruned_until_the_replacement_applied` (fault injection: `MemStore::fail_next_put`)
- **fix:** Quantity normalization (#292) leaves DRA drivers' data alone (#367, review finding 986d36e631b7): it never enters a `runtime.RawExtension` — `opaque.parameters` in a ResourceClaim's or ResourceClaimTemplate's `devices.config[]` and in a claim's `status.allocation`, and a claim's `status.devices[].data` — where parameters such as `{"limits": {"connections": 10}}` were stored as `"10"`. And an array's items are no longer taken as fields of a map named like the array: a `v1beta1` device request's `count: 2` (in `spec.devices.requests[]`) was stored as `"2"`. Real quantity maps inside arrays (containers' `resources`, LimitRange items, a request's `capacity.requests`) are still converted
- **test:** A CPU quota of `1000` (stored as `"1k"`) is a 1000-CPU budget and a Pod asking for `cpu: 1000` is charged 1000 CPUs (#367, review finding 4de4faf81751; `parse_cpu_millis` takes SI suffixes since #365)
- **fix(security):** Every API create assigns the object's `uid` and `creationTimestamp` itself (#366, review finding fc9c16b6b9e0), as upstream's `FillObjectMetaSystemFields`, and keeps them across admission: a client-supplied uid used to be stored, so recreating a deleted Pod or ServiceAccount under its name *and old uid* revived every token bound to it, and an ownerReference to the deleted object named the new one. POST (cluster and namespaced), server-side apply create, custom-resource create and `events.k8s.io` create. Rig `bound-token` recreates both with the old uid
- **fix(concurrency):** Namespace `/finalize` honours the request's `uid` and `resourceVersion` (#366, review finding f33be8cc42cb): either one not the stored namespace's is a 409 and nothing changes, so a delayed finalize from the namespace controller can no longer clear the finalizers of, or delete, a namespace made since under the same name, or one changed since it was observed. The update and the final delete are conditional on the revision read (the delete was unconditional). The namespace controller now fails the pass on a refused finalize, so it is retried on what is there. Rig `namespace-finalize`
- **fix:** A Job's `spec.managedBy` is checked after the mutating admission webhooks (#366, review finding f8ad6d24b615), on create (valid) and update (unchanged), PUT, PATCH and apply: the check ran only on the body before them, so a webhook could store an invalid manager or move an existing Job to another controller, which the Job controller then stopped reconciling. Rig `admission-webhook`
- **fix:** Scheduler request accounting as upstream's `PodRequests` (#365, review findings 93be2afaffe2, aaa4c9a1bf6c, cc73c69e0514, a5b072e00d6c): each container's and sidecar's status is matched to it by name and it is charged, per resource, the largest of its spec, actuated `resources.requests` and `allocatedResources` (read as the map it is; `allocatedResources.requests` does not exist), then aggregated like the spec — two containers shrinking from 2 CPUs to 500m were charged 2 CPUs, not the 4 they still hold, and an allocation-only reservation nothing. Pod-level requests replace only the resources they name (cpu, memory, hugepages; an explicit zero included): a pod-level cpu used to erase the containers' memory. Quantities are read as strings or JSON numbers everywhere the scheduler reads them (container, pod-level, overhead, node allocatable, scoring): `cpu: 2` was charged 0. `allocatable.pods` is read as a quantity, so the canonical `"1k"` the apiserver stores for `1000` is still a 1000-Pod limit (it disabled the limit), and `parse_cpu_millis` takes SI suffixes (`1k` CPUs was 0)
- **fix:** A failed CronJob Job create no longer consumes the run (#364, review finding f522089c5539): `create_job` logged any API error and answered success, so `lastScheduleTime` was recorded for a run with no Job and a transient apiserver or datastore failure lost that scheduled occurrence. The error now fails the pass (the runner's backoff retries it) and `lastScheduleTime` advances only after the create succeeds, or answers AlreadyExists for a Job this CronJob owns. A run's Job is named after its scheduled minute (`<cronjob>-<unix minutes>`, as upstream; it was the wall-clock second), so a retried run cannot make a second Job, and an existing Job of another owner is an error, not the run. `SuccessfulCreate` is emitted only when the Job was made
- **fix:** A StatefulSet makes its lowest missing ordinal (#363, review finding c1b3be631b68), as upstream's `OrderedReady`: the next Pod was numbered by the count of Pods, so with db-0 and db-2 present and 3 wanted it re-created db-2 on every pass (AlreadyExists) and db-1 never came. Now the lowest ordinal below `replicas` without a Pod is made once every lower Pod is Ready, the highest ordinal at or above `replicas` is removed when none is missing, and a finished (Succeeded/Failed) Pod is deleted to be made again. An ordinal is read only from `<name>-<N>`. Rig `statefulset-ordinals`
- **fix:** A Service's Endpoints and EndpointSlices follow upstream's controllers (#362, review findings 7a974852b70e, 7d20cd929fba, 7ada61477e9f): a named `targetPort` is resolved per Pod against its container ports and protocol (it fell back to the Service port, so `port: 80, targetPort: http` sent traffic to 80 instead of the Pod's 8080), a Pod that cannot resolve a port does not back it, and Pods resolving different ports get their own Endpoints subset and EndpointSlice (stale slices deleted); a Pod is published ready from its `Ready` condition — an unready one is a `notReadyAddresses` entry and `ready: false` unless `publishNotReadyAddresses` — where every Running Pod was ready; Pods with an IP are backends whatever their phase until finished, and a terminating one stays in the slices as `terminating` (`serving` from Ready). Rig `service-endpoints`
- **fix(security):** PodSecurity admission runs on pod updates (#361, review finding 6fcd683fb638), as upstream's: an update it considers significant — a container's or init container's image, their number, an ephemeral container added or changed, a seccomp annotation — is checked against the namespace's current `pod-security.kubernetes.io/enforce` level, so a pod admitted before the namespace was labelled `baseline`/`restricted` cannot take a new image without meeting it. Other updates (tolerations, the bind, deadlines, gates) and subresource writes are not checked, as upstream; every other spec change was already refused by the pod update rule (#350). Rig `scc-restricted`
- **fix(concurrency):** Pod eviction reserves its disruption before deleting (#360, review findings 6d98e18d1259, b8d6824b0231): one compare-and-swap on the PodDisruptionBudget in the datastore checks `status.disruptionsAllowed`, decrements it and records the pod in `status.disruptedPods`, as upstream's `checkAndDecrement`; a lost swap re-reads and decides again, so evictions racing on one or several apiservers cannot spend one disruption twice. A failed delete gives the reservation back. Each eviction used to count the healthy pods itself and delete, so two at once both saw one disruption left and took a workload below `minAvailable`. Also upstream's: a budget not yet processed (`observedGeneration` behind) is a 429; more than one budget over a pod is a 500; a terminating, finished or Pending pod needs no budget; a not-Ready pod goes under `IfHealthyBudget` when the budget is met, or `AlwaysAllow`; `matchExpressions` selectors are honoured. The PDB controller counts a recorded pod as not healthy until it is deleted or two minutes pass, drops stale records, and no longer counts terminating pods as healthy. Rig `pdb-eviction`
- **docs:** Refreshed from the code since 2026-11-13: README states the continue-prefix 400, CSR status emptied on create, apply-create name check and the Rust 1.82 minimum; the other changes of the period were already described
- **fix:** A refused request's error carries the apiserver's reason (#340): the controller-manager's and scheduler's API clients, the reflector's LIST/WATCH and the controllers' own GETs read a non-2xx body and report its `Status` message (`pods "x" is forbidden: unable to validate against any security context constraint: …`) instead of `HTTP status client error (403 Forbidden) for url (…)` (`apimachinery::api_status`; the code stays reachable through `status_of`). A ReplicaSet's `FailedCreate` event reads upstream's `Error creating: <reason>`, and its `ReplicaFailure` condition the reason itself
- **fix:** ReplicaSets and ReplicationControllers adopt and release Pods as upstream's `ClaimPods` (#295): each pass first releases a Pod it controls whose labels no longer match its selector (its ownerReference removed by a merge patch with the Pod's resourceVersion; the Pod kept, a replacement made) and adopts a matching orphan Pod not being deleted (a controller ownerReference with `blockOwnerDeletion`, after an uncached read of the owner), then counts only what it controls. Pod changes wake the ReplicaSets that select them (`pod_selector` indexes ReplicaSets and RCs; an RC's selector defaults to its template's labels); an empty selector claims nothing. Conformance: "ReplicationController should release no longer matching pods", "should adopt matching pods on creation" and the ReplicaSet counterpart. Rig `replication-controller` covers both kinds
- **test:** Rig `scc-restricted`: a pod admitted under restricted-v2 cannot be updated around it — a PUT to privileged UID 0, a merge patch turning on `hostNetwork`, an ephemeral container added by PUT and the `kubernetes.io/config.mirror` annotation are 422 and leave it unchanged; a new image is allowed with its `securityContext` kept (#359, review finding 198fa7c65883, fixed in 3cef5d0 for #350)
- **test:** Rig `compaction`: forged continue keys — before the listed prefix (`/registry/`, revision-pinned and bare) and another namespace's — are a 400 with no items against a live apiserver (#358, review finding e59512281f8c, fixed in 7e729d2 for #350)
- **fix(security):** A server-side apply that creates an object refuses a body naming another object (or namespace) than its URL, 400 as upstream and as PUT already did. Admission matches its object by name, so `PATCH …/certificatesigningrequests/x` with `metadata.name: y` skipped it: the CSR was stored at `x` with the client's `Approved` status and its own `spec.username` — the self-approval #350 closed for POST, through apply. `csr-signers` rig: a forged `Approved` dropped on POST and on apply create, neither signed, the mismatched apply a 400 (#357, review finding 27b84965dcae)
- **build:** `rust-version` 1.75 → 1.82: the code already used `Option::is_none_or` (1.82), so the declared minimum was false and `cargo clippy -D warnings` failed `incompatible_msrv` in `apimachinery` (#354)
- **build:** The `scheduler` crate is clippy clean (`-D warnings`, all targets): `sort_by_key`, `checked_div`, redundant closures, an array for a test's `vec!`; `schedule_pod`'s eight arguments allowed (#354)
- **build:** Clippy clean in `apimachinery` at the raised MSRV: `is_none_or` for `map_or(true, …)`, a redundant closure, `reactor`'s test module last (#354)
- **test:** Rig `extended-resources` (suite `rigs`): extended resources, an unadvertised one and ephemeral-storage refused with their `Insufficient` reasons, and preemption making room for an extended resource (#297)
- **fix:** The scheduler counts every resource a Pod requests, not only cpu, memory and the Pod count: `ephemeral-storage`, `hugepages-*` and extended resources (`nvidia.com/gpu`, `example.com/foo`) are charged to the node from the same rule as cpu (containers, init containers and sidecars, pod-level requests, overhead) and a Pod is refused `Insufficient <name>` where too little is free — an extended resource the node does not advertise is 0, `ephemeral-storage` is checked where the node reports it. A Pod asking for a GPU was placed on a node with none, and conformance's SchedulerPreemption specs (`scheduling.k8s.io/foo`) timed out because the preemptor "fit" beside its victim; preemption now makes room by the same rule (#297)
- **fix(security):** A client's Pod update may change only what upstream's `ValidatePodUpdate` allows — container/init-container `image`, `activeDeadlineSeconds` set or lowered, tolerations added, scheduling gates removed, `nodeName` set once (the scheduler's bind), and `resources`/`resizePolicy` through `pods/resize` only — and never the `kubernetes.io/config.mirror` annotation; checked on the built-in update path and again after mutating webhooks. SCC and PodSecurity admission run on create only, so a PUT or PATCH could replace the security context they admitted and run the pod privileged, as root, on the host network (review finding 198fa7c65883, #350)
- **fix(security):** The `kubernetes.io/config.mirror` annotation exempts a pod from SCC admission only when its node creates it — the requester `system:node:<n>` in `system:nodes` and the pod's `spec.nodeName` `<n>`, as NodeRestriction holds a node to its own mirror pods. Any user could set the annotation and run a privileged, root, host-network pod in a governed namespace (review finding f5ae1c953cf4, #350)
- **fix(security):** The controller-manager auto-approves a `kubernetes.io/kube-apiserver-client-kubelet` CSR only when a node renews its own client certificate: the PKCS#10 subject exactly `CN=system:node:<n>, O=system:nodes`, no subject alternative names, usages within digital signature / key encipherment / client auth, and the requester (`spec.username`) that same node in `system:nodes`. It approved every CSR of that signer, so anyone allowed to create a CSR obtained a client certificate for any identity, `O=system:masters` included. Any other request waits for `kubectl certificate approve` (review finding 77f265e40744, #350)
- **fix(security):** A CertificateSigningRequest's `status` is emptied on create, as upstream's strategy does: a create carrying an `Approved` condition (or a certificate) was stored as sent, so the controller-manager signed a request nobody approved (review finding 27b84965dcae, #350)
- **fix(security):** A list's `continue` key must lie inside the list's own prefix: `?continue=` with a key before it (`1:/registry/`) resumed the etcd range scan there and returned other resources' objects, Secrets included, to anyone who could list one namespace's pods. The apiserver answers 400 `invalid continue token`; the store adapter refuses it too (review finding e59512281f8c, #350)
### 2026-11-19
- **fix:** The protobuf `/openapi/v2` is answered with `Content-Type: application/com.github.proto-openapi.spec.v2.v1.0+protobuf`, as upstream's kube-openapi answers, not the `@v1.0` spelling client-go asks with: `@` is a MIME tspecial, so client-go's `mime.ParseMediaType` failed `mime: unexpected content after media subtype` and `kubectl explain --output=plaintext-openapiv2` printed an InternalError (rigs c04777d587, pvetest1, `crd-openapi` 14/16). Both spellings stay accepted in `Accept`; a unit test checks the served type is a MIME token pair (#343)
- **fix:** `/openapi/v2` honours a protobuf Accept (#343): under `application/com.github.proto-openapi.spec.v2@v1.0+protobuf` (client-go's `OpenAPISchema()`) it answers gnostic's `openapi.v2.Document` — encoded from the same document by `apimachinery::openapi_v2` against the vendored gnostic-models v0.7.0 `OpenAPIv2.proto` — instead of JSON, which client-go failed on (`proto: cannot parse invalid wire-format data`; `oc explain vm -o plaintext-openapiv2`). An Accept offering neither JSON nor that type is 406. Rig `crd-openapi`: the protobuf answer, the 406, and `kubectl explain --output=plaintext-openapiv2` on a CRD
- **test:** #285 on pve: `short` 5/5 on pvetest1 (e13daa5548) and pvetest2 (af0d4ad73e); `rigs` **74/74** on pvetest2 (10e311c1a3, 407da31) — `builtin-generation` 14, `job-managed-by` 10, `namespace-order` 8. The Dell (C2NR0Q2) runs no release (stormcentral#1407)
- **fix(test):** The e2e rigs need no `/dev/fd`, which the test pod on a stormcos node lacks: `lib.sh` tees the rig's output through a FIFO instead of `exec > >(tee …)` (every rig in the `rigs` runs printed `/dev/fd/63: No such file or directory`, kept no `rig.out`, and so reported failures with an empty detail), and `status-put-latency` reads its PUT's code without `< <(…)` — it failed on pvetest1 and pvetest2 (082dfba180, 5e29dd0334) for that alone (#285)
- **test:** #96 live: at d1113e3 `short` 5/5 (af0d4ad73e, pvetest2) and `medium` 18 pass + 1 skip (5f6401cc18, pvetest1) through stormcentral, the first live results of both suites; `long` (f17b3ce04a) waits for the night window
- **fix(test):** The suites' pods leave `runAsUser` to SCC when the run's namespace is governed (the test pod carries `openshift.io/scc`): the pinned 65532 is outside the namespace's UID range, so `restricted-v2` (#321) refused every pod a controller made for them — `replicaset-pod-bound` failed in live `short` run e038b12606 with `ReplicaFailure FailedCreate … 403 Forbidden`. Elsewhere 65532 stays (the image's user is root) (#96)
- **test:** `short`'s `replicaset-pod-bound` says why a ReplicaSet made no pod: whether the controller-manager observed it, its `ReplicaFailure` condition and Warning events. The first live `short` run (034b3dd344, pvetest2, 41af409) passed 4/5 and failed there with no reason to go on (#96)
- **docs:** test/README and changes-since: stormcos_qa's rustkube scripts are removed there (stormcos_qa#25, bb3e03a), no longer "retirement pending"; the checks not ported are #232 (#96)
- **test:** #173 verified: the night suite runs as a pod. `rigs-night` run ef4f9c31e3 (pvetest1, 1538895) ran all 10 night rigs in the test pod in ~1025 s of its 7200 s budget, 8 pass; the multi-master and serving-cert failures are #310 and #328. With the day suite already running there, no e2e rig runs in a build slot
- **test:** #256 verified: `replication-controller` rig 19/19 in `rigs` run 082dfba180 (pvetest1, 06a126f) — an RC's pods and a Deployment's pod (through its ReplicaSet) carry the template's annotation, and a `restartedAt` patch reaches the new pod. Its orphan-delete check flaked once on pvetest2 (5e29dd0334), filed #339
- **fix:** Pods made by the ReplicaSet/ReplicationController, DaemonSet, Job and StatefulSet controllers carry their template's `metadata.annotations` and `metadata.finalizers`, as upstream's `GetPodFromTemplate`; only labels were copied (#256). stormoptions' `options.storm.io/golden-digest` never reached an operator's pod, so no option became Ready (nextnfs-operator#2, stormcos-options#26), and `kubectl rollout restart`'s `restartedAt` was lost

### 2026-11-18
- **test:** #333 verified: `registry-roles` 49/49 in `rigs` run b992b078e1 (pvetest2, 02a9b41), including the `kube-system/registry` SubjectAccessReview for `update` `images/status` in `registry.storm.io` and `oc get images -n shop` with the CRD's printer columns. hpa-metrics and vm-runstrategy failures in that run filed as #336
- **feat:** Registry roles cover the registry's own object, the namespaced CRD `registry.storm.io/v1 Image` the owner chose (#333, stormblock-registry#187): `system:registry` gets `images` get/list/watch/create/update/patch and `images/status` update/patch; `registry-viewer` and `view` read `images`; `registry-editor` (so `edit`/`admin`) also creates, changes and deletes them. Rig `registry-roles`: the CRD with its printer columns, `kube-system/registry` bound to `system:registry` (as stormcos#1043 will), its SubjectAccessReviews, and `oc get images -n shop` listing an Image by its columns
- **test:** #325 verified: `registry-roles` 34/34 in `rigs` run 97a837819d (pvetest1, 860029e). The `namespace-order` failure in that run is a teardown timing flake, filed as #329
- **test:** `registry-roles` rig (#325): `oc describe rolebinding` checked line by line (Kind and Name are separate lines); `oc auth can-i` asks `--subresource=layers` (a `/x` is a resource name) against a CRD standing in for the registry's `image.openshift.io` — without discovery oc sends the resource literally in the core group and the answer is `no`
- **feat:** Registry roles as OpenShift's (#325, stormblock-registry#188): ClusterRoles `registry-viewer` (pull: read image streams/images, `get` `imagestreams/layers`), `registry-editor` (push: everything on them, `update` `imagestreams/layers`), `system:image-puller`, `system:image-pusher` and `system:registry` (a node registry's own identity), over `image.openshift.io` and legacy `""`, reconciled at boot and bound per project (`oc adm policy add-role-to-user registry-editor bob -n demo`). `view` reads image streams; `edit` and `admin` hold every registry role, so a project admin may bind them. TokenReview and SubjectAccessReview were already served (#85, #69). Rig `test/e2e/registry-roles.sh` (day suite): a `storm-users` ServiceAccount user's token through TokenReview, `oc adm policy add-role-to-user` by a project admin, SubjectAccessReview pull/push answers, `oc auth can-i`, cross-project `system:image-puller`, `system:registry`
- **fix:** `test/conformance/fetch.sh` delivers a commit whose stage rebuilt only some images: a binary with no golden at `<sha>` comes from the newest golden of its image at an ancestor, and the MANIFEST names it `at <ancestor>`; a commit with no golden at all is still refused, and a refusal names the missing binary. Verified: `fetch.sh 89bfa0e` delivered the 89bfa0e apiserver with bf51ae7's controller-manager and scheduler (#323)
- **test:** #322 verified: `aggregation.sh` 0 failed in 3 of 3 runs on conform.g8.lo from the 89bfa0e apiserver golden; the bf51ae7 apiserver fails its 3 upgrade checks (501). fetch.sh could not deliver a stage that rebuilt only the apiserver (#323)
- **feat:** A connection upgrade (WebSocket, SPDY) to an aggregated API is proxied: sent to the backend over HTTP/1.1 with its negotiation headers and the caller as X-Remote-User, the backend's `101` handed back and the connections spliced; a backend's refusal passes through. It answered 501 `NotImplemented` (#322)
- **chore:** No stub markers left (#322): test fakes return a `Store` error instead of panicking; docs say where each gap is tracked (#246 watch default deadline, #3 scheduler parity, stormcos_qa#26) or that it was done since (goldens for conformance, #82/#83)
- **test:** #321 verified: `test/e2e/scc-restricted.sh` 15/15 in 3 of 3 runs on conform.g8.lo from golden-rustkube-*-73e5e502d340 (bf51ae7); oc-adm, projects and resource-quota rigs 0 failed on the same goldens; the 34a8ee084049 apiserver fails 11
- **fix:** clippy (1.95) lints in apimachinery: `while let` in `lease::hold`, struct init in `informer::Store::reset`, `map_or` for MSRV 1.75 in `informers` (#263 holds the rest)
- **feat:** OpenShift's `restricted-v2` (#321, stormstorefront#1): every Namespace gets `openshift.io/sa.scc.uid-range` / `sa.scc.supplemental-groups` (OpenShift's 1000000000/10000 blocks, a never-reused cluster-wide counter at `/registry/rangeallocations/scc-uid`; on create, at boot, or lazily at pod admission). Pod admission picks an SCC as OpenShift does — `anyuid`, `restricted-v2`, `privileged`, by RBAC `use` of `security.openshift.io` `securitycontextconstraints` for the requester or the pod's ServiceAccount — and `restricted-v2` sets runAsUser (the range's first UID), runAsNonRoot, fsGroup, allowPrivilegeEscalation false, drop ALL and seccomp RuntimeDefault where the pod leaves them unset, refusing a UID/fsGroup outside the range, privileged, host namespaces/ports, added capabilities and other volume types in OpenShift's words; pods annotated `openshift.io/scc`. Platform namespaces (`kube-*`, `openshift*`, `storm-*`, `*-system`) and `enforce: privileged` ones are not governed. ClusterRoles `system:openshift:scc:{anyuid,privileged,restricted-v2}` bootstrapped. Rig `test/e2e/scc-restricted.sh` (day suite)

### 2026-11-13
- **docs:** Docs refreshed from the code since 2026-11-06: README checked date, audit addendum 2026-11-06 to 2026-11-13 (only #298 changed code, already documented). No flag, port or default added; no docs promise found that the code does not keep.

### 2026-11-06
- **test:** #298 verified: `test/e2e/sa-key-reload.sh` 14/14 in 3 of 3 runs on conform.g8.lo from golden-rustkube-apiserver-34a8ee084049; the ebd156a apiserver fails 8
- **feat:** `--service-account-signing-key-file` and `--service-account-key-file` are followed (30 s) and a changed pair applies without a restart; the previous public keys verify until the next change; a pair caught half written (signing key not among the public keys) is refused; each load logs the `saPin`s (#298, stormcos#176)
- **docs:** Docs refreshed from the code since 2026-10-30: README checked date, audit addendum 2026-10-30 to 2026-11-06 (manifest prune #236, mode from the label #299, YAML hang #307), presentation manifests row. No flag, port or default added; no docs promise found that the code does not keep.
- **test:** #285: released in 12.58 (apiserver 01a3affcd023, CM/scheduler dfb448b7c686); builtin-generation 14/14, job-managed-by 10/10, namespace-order 8/8 on the current goldens; pve/Dell suites wait on stormcentral#512
- **test:** #96: live `short` run eb5b18ef34 (pvetest2) now fetches the test image from forge but fails ImagePullBackOff before sealing (stormcentral#512); proposed after it
- **test:** #83 verified: `test/e2e/aggregation.sh` 21/21 in 3 of 3 runs on conform.g8.lo from golden-rustkube-apiserver-4b47213c228d; the efbea2d apiserver refuses `--proxy-client-cert-file`
- **test:** #173: first `rigs-night` pod run queued (da598f8d8c, pvetest2) now that stormcos#271 is fixed; day run 5e9f2f7a9c reached the node but the image was not sealed before its Job (stormcentral#512)
- **test:** #282 verified: `test/e2e/node-events.sh` 6/6 in 3 of 3 runs on conform.g8.lo from golden-rustkube-apiserver-4b47213c228d; the efbea2d apiserver fails 2 (no `NamespaceTerminating` cause, 403 for a missing namespace)

### 2026-11-04
- **test:** #236/#299 verified: `manifest-prune.sh` 12/12 in 3 runs on conform.g8.lo from golden-rustkube-apiserver-4b47213c228d; the dd354b3a apiserver fails 5 (no inventory, the old flavour's DaemonSet, ServiceAccount and ConfigMap left). #236, #299 closed.
- **fix:** A manifest file with a YAML syntax error no longer hangs the applier: serde_yaml's document iterator yields the same error forever, so parsing stops at the first one (#307, found by #236's unit, which hung its build for an hour).
- **feat:** The `--manifest-dir` applier prunes what left the directory (#236, stormcos#668): it records the `Reconcile` documents it applied in ConfigMap `kube-system/rustkube-manifests` and, at the next start, deletes those no file names any more (a dangling symlink names nothing, so a cilium ↔ flowsdn switch over a kept datastore removes the old flavour's DaemonSets). Only objects it recorded and whose stored copy still says `Reconcile`; never `EnsureExists`. Deletes as a plain DELETE (finalizers, Namespace termination, Service addresses released); each logged. Nothing is pruned when a manifest cannot be read or parsed or the directory is empty. Unit; rig `manifest-prune.sh` (rigs).
- **fix:** The `--manifest-dir` applier reads `addonmanager.kubernetes.io/mode` from the object's **label** first, as upstream's addon-manager does, then the annotation, then `storm.io/manifest-mode` (#299). 22 stormcos manifest files carry it only as a label, so their RBAC rules and CRDs were treated as `EnsureExists` and never updated on a cluster whose datastore survived an install.

### 2026-10-29
- **docs:** Docs refreshed from the code since 2026-10-23: README checked date, audit addendum 2026-10-23 to 2026-10-30, conformance focused-rerun note; CLAUDE.md work plan current. No flag, port or default changed in the window.
- **test:** #191 verified: the `slow write` breakdown names the phase of every slow write — on pvetest2 (12.19) and server1 (12.55) it is the datastore's read or write (fastetcd#135), and on conform.g8.lo the apiserver's own share of each slow status PUT is ≤ 0.5 ms of up to 124 ms. `status-put-latency.sh` parsed the breakdown through the log's colour codes (its webhook check read `''`) and failed its `p99 < 50 ms` on the machine's disk: it now strips them, prints the total as a NOTE and asserts the apiserver's own share; 5/5 in 3 runs. #191 closed.
- **test:** #199 verified: `csr-signers.sh` 6/6 in four test-machine `rigs` runs and on conform.g8.lo from controller-manager golden 3e10ed08dcac; efbea2d's controller-manager signs a `kubernetes.io/kubelet-serving` CSR approved for an external signer. #199 closed.
- **test:** #109 verified: `notfound-message.sh` 5/5 in four test-machine `rigs` runs and on conform.g8.lo from apiserver golden 4fe0997b273e (efbea2d: 0/5, `resource "/registry/…" not found`); a probe of ten more 404s (`/status`, `/scale`, CSR `/approval`, eviction, `pods/log`, `/finalize`, DELETE, PATCH, a namespaced and a grouped cluster-scoped miss) found none naming a storage key. #109 closed.
- **test:** #92 and #201 verified: `stormblock-class.sh` 5/5 in four test-machine `rigs` runs and on conform.g8.lo from controller-manager golden 3e10ed08dcac; efbea2d's controller-manager writes an in-kubelet PV for a `stormblock` class whose provisioner is a CSI driver (#92) and gives a Block claim a PV without `volumeMode: Block` (#201). Both closed.
- **test:** #88 verified: `tls-data-dir.sh` 14/14 in four test-machine `rigs` runs and on conform.g8.lo from apiserver golden 4fe0997b273e; the efbea2d apiserver fails 11 (no pair under `--data-dir`, a new certificate on every start, no cluster-domain SAN). #88 closed.
- **test:** #108 verified: `node-proxy.sh` 8/8 in four test-machine `rigs` runs and on conform.g8.lo from apiserver golden 4fe0997b273e; the efbea2d apiserver refuses `nodes/n1/proxy/…` (7 of 8 fail). The rig reports nothing reaching its stub kubelet as a FAIL rather than a crash (71e6a10). #108 closed.
- **test:** #116 verified: `whoami.sh` (`kubectl auth whoami`) 4/4 in four test-machine `rigs` runs and on conform.g8.lo from apiserver golden 4fe0997b273e; the efbea2d apiserver fails all 4 (`the selfsubjectreviews API is not enabled in the cluster`). #116 closed.
- **test:** #94 verified: `ephemeral-volume.sh` 6/6 in four test-machine `rigs` runs and on conform.g8.lo from the goldens; with efbea2d's controller-manager no `<pod>-<volume>` claim is created. #94 closed.
- **test:** #107 verified: upstream's four `AggregatedDiscovery … [Conformance]` specs passed in the d5f48f5 conformance run from goldens (all failed at efbea2d); `oc adm inspect` exits 0 and `/api`, `/apis` answer `APIGroupDiscoveryList` in `oc-adm.sh` (57/57 on conform.g8.lo). #107 closed.
- **test:** #106 verified: `oc-adm.sh` (oc 4.x) — `oc adm policy who-can` answered from `authorization.openshift.io` LocalResourceAccessReview and listing system:masters, `oc adm new-project --admin` making alice its admin — passed in four test-machine `rigs` runs; the rig's two failures were its own expectations (`top pod` works since #89; `inspect` of a namespace with a Pod on no node), fixed in 12a63ba: 57/57 in 2 runs on conform.g8.lo from the goldens. #106 closed.
- **test:** #84 verified: `scheduler-preemption.sh` 8/8 in four test-machine `rigs` runs and on conform.g8.lo from the goldens (efbea2d fails 5: no Pod evicted, the high-priority Pod never binds). The upstream SchedulerPreemption specs size Pods with an extended resource, which the fit filter does not count: filed #297. #84 closed.
- **test:** #110 verified: `unserved-resource.sh` 22/22 in four test-machine `rigs` runs and on conform.g8.lo from apiserver golden 4fe0997b273e; the efbea2d apiserver fails 16 (an unserved path answers 200 `<plural>List`, and writes to it are stored). #110 closed.
- **test:** #124 verified: all twelve upstream `[sig-api-machinery] ResourceQuota … [Conformance]` specs passed in the d5f48f5 conformance run from goldens (ten failed at efbea2d); `resource-quota.sh` 11/11 in four test-machine `rigs` runs. #124 closed.
- **test:** #135 verified: the five upstream `[sig-node] RuntimeClass … [Conformance]` specs passed in the d5f48f5 conformance run from goldens (all failed at efbea2d); `runtime-class.sh` 18/18 on conform.g8.lo after #277's reader fix. #135 closed.
- **fix:** CRD OpenAPI matches upstream's, so all nine `CustomResourcePublishOpenAPI [Conformance]` specs pass (two did at d5f48f5, #120): boolean `x-kubernetes-*` extensions are published only when true (a CRD created over protobuf carried `false` on every node); v2 drops `x-kubernetes-preserve-unknown-fields`, as upstream's v2 conversion; `metadata` lists ObjectMeta's fields with upstream's descriptions (from the vendored `meta/v1` proto), as `kubectl explain <cr>.metadata` is expected to. `test/conformance/run.sh` gains `RK_E2E_LOG` to keep the whole e2e.log.
- **fix:** Startup manifests of LimitRange, ResourceQuota, ReplicationController, PodTemplate, PodDisruptionBudget, PriorityClass, Route, APIService and PodMigration are applied; the manifest pass refused them as "not served by this apiserver" (its kind table had drifted from discovery), so a manifest's LimitRange never existed and the Pods after it got no defaults (#158). A unit now holds the table to every creatable stored built-in in discovery. `manifest-admission.sh` 12/12 in 3 runs on conform.g8.lo from golden ed8490a03a01 (failed every test-machine run before). #158 closed.
- **test:** #141 verified: `vmi-verbs.sh` 12/12 in four test-machine `rigs` runs and on conform.g8.lo from golden 3e10ed08dcac; the efbea2d apiserver answers every verb 404. #141 closed.
- **test:** #125 verified on conform.g8.lo from golden 3e10ed08dcac: upstream's `ReplicationController should surface a failure condition on a common issue like exceeded quota`, `… get and update a ReplicationController scale`, `Garbage collector should delete pods created by rc when not orphaning` and `ResourceQuota … capture the life of a replication controller` [Conformance] passed in 3 of 3 focused runs. Adoption/release of Pods filed as #295. #125 closed.
- **feat:** ReplicaSets and ReplicationControllers report a refused Pod create or delete as upstream does: status condition `ReplicaFailure` True, reason `FailedCreate`/`FailedDelete`, the API's message (an exceeded quota, say), set once and removed after a pass that is not refused or once the count is reached (#125: the sig-apps spec "ReplicationController should surface a failure condition on a common issue like exceeded quota"). `replicaset.rs` clippy-clean.
- **test:** #132 verified: `service-nodeport.sh` 16/16 in four test-machine `rigs` runs; the four upstream Services type-change/NodePort conformance specs no longer fail on allocation (at efbea2d: `NodePort (0)`, `didn't get ClusterIP`) and now stop where they need running Pods (no kubelet on conform.g8.lo). #132 closed.
- **test:** #165 verified: `watch-timeout.sh` 6/6 on conform.g8.lo from the 01a3affcd023 apiserver golden (its test-machine failures were #277's chunked reader); the efbea2d apiserver keeps every `timeoutSeconds` watch open. #165 closed.
- **fix:** Mirrored EndpointSlices are no longer created and deleted in a loop (#133, #272). A mirrored slice is owned by its Endpoints, which has the Service's name and its own UID; routed as an owner, the slice made a key for a Service with the Endpoints' UID, the runner found no such Service and called the Service controller's `deleted`, which deleted the mirrored slices `mirror` had just written. A slice now wakes only its Service owners (and, mirrored, the Service of its label), and `deleted` removes mirrored slices only when no Service holds the name. On conform.g8.lo from the goldens: `endpointslice-mirroring.sh` 13/13 in 3 runs (failed every run before), `deadlines.sh`'s idle control plane 0 requests in 60 s (15,022–15,564 before).
- **fix:** The apiserver's own `default/kubernetes` Endpoints carry `endpointslice.kubernetes.io/skip-mirror: "true"`, as upstream's endpoint reconciler writes them: the apiserver writes that Service's EndpointSlice itself, and the mirroring controller made a second one and re-created it every few seconds (#272: ~15,000 requests a minute on an idle control plane).
- **feat:** The Service controller logs each mirrored EndpointSlice it deletes, with the reason (not wanted, or owner changed, with both UIDs) (#133).
- **test:** #136 (apiserver half) verified: `pod-resize.sh` 13/13 in four test-machine `rigs` runs. The upstream InPlace Resize conformance specs still fail on conform.g8.lo, before and after, waiting for pods to run (no kubelet there); the node half is rustkube-node#192. #136 closed.
- **test:** #118 verified: upstream's `API priority and fairness should support FlowSchema API operations` and `… PriorityLevelConfiguration API operations [Conformance]` passed in the d5f48f5 conformance run from goldens (failed at efbea2d); `flowcontrol.sh` 29/29 on conform.g8.lo after #277. #118 closed.
- **test:** #126 verified: upstream's `Servers with support for Table transformation should return a 406 for a backend which does not implement metadata [Conformance]` passed in the d5f48f5 conformance run from goldens (failed at efbea2d); `table-review.sh` 7/7 in four test-machine `rigs` runs. #126 closed.
- **test:** #131 verified: upstream's `[sig-scheduling] LimitRange should create a LimitRange with defaults and ensure pod has those defaults applied [Conformance]` passed in the d5f48f5 conformance run from goldens (failed at efbea2d); `limitrange.sh` 9/9 in four test-machine `rigs` runs. #131 closed.
- **test:** Five rigs (hpa-v1, watch-timeout, runtime-class, flowcontrol, gc-orphan-load) read WATCH events with `r.readline()` instead of the raw chunked socket, which returned chunk-size lines (#277); all five pass on conform.g8.lo from the 01a3affcd023 goldens. #123 verified: upstream's `Discovery should locate the groupVersion and a resource within each APIGroup [Conformance]` passed in the d5f48f5 run (failed at efbea2d), hpa-v1 10/10. #123, #277 closed.
- **test:** #119 verified: the four upstream `ValidatingAdmissionPolicy`/`MutatingAdmissionPolicy` `…API operations [Conformance]` specs passed in the d5f48f5 conformance run from goldens (failed at efbea2d); `admission-policy-api.sh` 30/30 in four test-machine `rigs` runs. The four specs that need the policies evaluated still fail (#234). #119 closed.
- **test:** #122 verified: all seven upstream `[sig-api-machinery] FieldValidation … [Conformance]` specs passed in the d5f48f5 conformance run from goldens (five failed at efbea2d, among them the issue's two typed-object specs); `field-validation.sh` 9/9 in four test-machine `rigs` runs. #122 closed.
- **test:** #134 verified: upstream's `[sig-network] ServiceCIDR and IPAddress API should support ServiceCIDR/IPAddress API operations [Conformance]` passed in the d5f48f5 conformance run from goldens (failed at efbea2d); `service-cidr.sh` 12/12 in four test-machine `rigs` runs. #134 closed.
- **test:** #208 verified: `vmi-migration.sh` 36/36, including its addedNodeSelector cases, in four test-machine `rigs` runs and on conform.g8.lo from the dfb448b7c686 goldens. #208 closed.
- **test:** #172 verified: without the KubeVirt CRDs the dfb448b7c686 controller-manager sends no request to `kubevirt.io` in `deadlines.sh` (conform.g8.lo), efbea2d's sent 2,575 (404 VirtualMachine LISTs); the KubeVirt rigs pass in four test-machine `rigs` runs. #172 closed.
- **test:** #260 verified: `client-crl.sh` 13/13 in four test-machine `rigs` runs and on conform.g8.lo from the 01a3affcd023 goldens; the efbea2d apiserver does not know `--client-crl-file`. #260 closed.
- **test:** #86 verified: `scale.sh` (real `kubectl scale`) 14/14 in four test-machine `rigs` runs and on conform.g8.lo from the 01a3affcd023 goldens; the efbea2d goldens fail 12 — discovery lists `deployments/scale`, `kubectl scale` answers NotFound. #86 closed.
- **test:** #87 verified: `scheduling-gates.sh` 7/7 in four test-machine `rigs` runs (C2NR0Q2, pvetest2) and on conform.g8.lo from the dfb448b7c686 goldens; the efbea2d goldens fail 4 (a gated Pod is bound, adding a gate is accepted). #87 closed.
- **test:** #90 verified: `metrics-auth.sh` 23/23 in four test-machine `rigs` runs (C2NR0Q2 fe841f11a1, 3c6585e0ea, 7cb36fe72a; pvetest2 51ef481a0b) and on conform.g8.lo from the dfb448b7c686 goldens; the efbea2d goldens fail 20 of 23. #90 closed.
- **test:** #89 verified on conform.g8.lo: `hpa-metrics.sh` 10/10 in 3 runs on the dfb448b7c686 goldens (NodeMetrics/PodMetrics from cadvisor, scale to max at 200 %, scale down, conditions, no metrics → no change); with efbea2d's placeholder controller-manager its 7 HPA checks fail. The rig's stub cadvisor reported negative CPU counters in its first 10 s (the test-machine failures: NodeMetrics 404, empty PodMetrics); its counters now start at 1000 s of usage. #89 closed.
- **test:** `deadlines.sh` waits for the `node.kubernetes.io/unreachable` taint on a Node whose Lease expired — upstream's, and what the node controller writes since #267 — instead of `not-ready` (#173). The rigs-night list run on conform.g8.lo from the 01a3affcd023 goldens: every rig passes but deadlines' idle check (15,022–15,564 requests in 60 s, #272's EndpointSlice loop).

### 2026-10-28
- **test:** #266 verified on conform.g8.lo: `rollout-unschedulable.sh` 6/6 on the dfb448b7c686 controller-manager golden; control efbea2d fails 4 (old ReplicaSet never scaled down, two pods, rollout stalled). The rig's surge-pod Unschedulable sighting is now a NOTE: with maxUnavailable 1 the old pod may go before the scheduler sees the new one (the 2026-10-13 1c81036901 failure). #266 closed.
- **test:** #264 verified on conform.g8.lo with `bootstrap-token.sh` (rig at 906e6f2): golden-rustkube-apiserver-01a3affcd023 32/32 — bootstrap token creates only `storm.io/forge-node` CSRs stamped as itself, reads only its own, expired/wrong/deleted tokens 401, `system:node:n1` renews, `/approval` and the certificate need `approve`/`sign` on the signer, TokenReview answers; control efbea2d goldens fail 19 (every bootstrap token 401, a body's `spec.username: system:node:victim` stored). #264 closed.
- **fix:** An apiserver boot no longer rewrites every `Reconcile` startup manifest (#290): a manifest whose admitted result equals the stored object is left alone (`already present`). server1's reboots rewrote about 20 of them each boot, 12–40 s of 1–2 s fsyncs on its spinning disk.
- **fix:** An update of a Namespace keeps its stored `spec.finalizers`, which only `/finalize` changes, as upstream's namespace strategy. A reconciled manifest with no spec (`cilium-secrets`) dropped the `kubernetes` finalizer on every boot (#290).
- **feat:** The apiserver logs each boot phase's duration as it ends (connect, datastore_wait, backfill, bootstrap, crd_load, manifests, claims, auth, tls) and a summary when it starts serving (#290).
- **docs:** #290 from server1's boot logs (12.52–12.55): most of the reboot's 385–775 s before the apiserver listens is fastetcd's redb repair after the warm reset (195–376 s of datastore wait; on 12.55 the first start was killed at the 600 s startup probe with the apiserver and redone) — fastetcd#176, fixed in fastetcd v1.37.0. The apiserver's own share after the store answers was 60–80 s.

- **docs:** #205 verified on pvetest1: with the kubelet's `--max-pods 250` (rustkube-node#165, stormcos#329) stormcos_qa turbomode a5c0e611fe's 100-Pod sleep burst found 212 free slots of 250, no Pod waited for a slot, peak running 100, request→scheduled max 0.84 / 0.94 s over two attempts (was p95 60.86 s). The run's failure — 2–6 Running Pods never reaching Succeeded — is rustkube-node#250 / stormcos_qa#74, not scheduling. No rustkube code change; #205 closed.

### 2026-10-22
- **test:** #293 verified on conform.g8.lo with `datastore-late.sh` (store started 150 s after the apiserver): golden-rustkube-apiserver-01a3affcd023 13/13 — waits, then 4 created / 0 failed, 503 + `Retry-After` with the store down; control golden-rustkube-apiserver-dfb448b7c686 fails 9 — `0 created, 0 reconciled, 0 already present, 4 failed` at INFO, every object 404, 403 with the store down. #293 closed.
- **fix:** An apiserver that boots while its datastore is not answering no longer loses the manifest pass or refuses every client (#293, server1 12.49 reboot: `0 created, 114 failed`, then 403 for ~50 s). The boot waits for the datastore without a deadline (ERROR once a minute) instead of giving up after 60 s and bootstrapping into a dead store; a manifest `get` that fails is no longer read as "absent"; manifests the datastore refused, or whose kind is not served yet, are retried in the background in filename order until they apply (an unserved kind given up after 10 min), and the summary names the failures by cause at WARN/ERROR; RBAC answers **503 + `Retry-After: 1`** instead of 403 when a refusal could not be checked against the datastore. Units (manifests, RBAC); the in-memory test store lists and fails writes when unavailable.
- **docs:** #292 verified from the goldens on conform.g8.lo: `quantity-strings.sh` 10/10 on golden-rustkube-*-dfb448b7c686 (5074b54, carries 071e284); the b52da76 goldens fail 8 of 9 (`{'cpu': 1}`). #292 closed.
- **docs:** #286 verified on pvetest1 with 12.49 (install pvetest1-1792669683): boot → apiserver 19.6 s (`boot_phase_apiserver` 3.9 s), reboot → apiserver 19.0 s (`reboot_phase_apiserver` 4.0 s; 12.42 had 91.3 s late boots); the reboot's apiserver start `attempts=1 wait=5.8ms total=308ms`, no `CreateContainerError` in the kubelet ring. pvetest2 12.48-flowsdn: 4.6 / 3.0 s. Closed as a duplicate of rustkube-node#288.
- **docs:** #286 verified on pvetest2 with 12.43-flowsdn (rustkube-node 81dc1bd): reboot → apiserver 38.5 → 20.7 s, every apiserver start 0.3–0.55 s, no refused static-pod root. pvetest1 (unreachable) still to measure before closing.

### 2026-10-21
- **fix:** A resource quantity sent as a JSON number (cilium's `install-cni-binaries` `limits.cpu: 1`, unquoted YAML) is stored and returned as upstream's canonical string (`"1"`, `"500m"`, `"1k"`) instead of the number, which k8s-openapi/kube-rs clients refused for the whole PodList — stormupdate's controller failed every tick (#292, stormupdate#23). `apimachinery::quantity::numbers_to_strings` on the built-ins that carry quantities, in create admission, `builtin_update` and every `ResourceStorage` write; stored objects rewritten at boot. CRDs and custom resources unchanged. Units; rig `quantity-strings.sh` (rigs).
- **docs:** #286: release 12.43 carries the kubelet fix (rustkube-node 81dc1bd ⊇ 08cb1a0) but has no pve install yet (pvetest1's update failed at preflight, host unreachable; pvetest2 not taken). Parked until both pve VMs run 12.43 or later.
- **docs:** #286's refused root is the kubelet's own start-up sweep deleting a static pod's fresh root (rustkube-node#288, master's review); fixed on rustkube-node main with #287's fast retry (08cb1a0). #286 waits for a release carrying it, then closes as a duplicate.
- **docs:** #286 diagnosed from the 12.42 kubelet rings: the late boot's apiserver waits the kubelet's 10 s start back-off after its first create is refused at the root (stormpump `VolumeRegister` errno, or stormblock 404 on the fresh root). No rustkube code in the path; filed stormpump#182, stormblock#489, rustkube-node#287 (retry a refused create quickly).
- **docs:** #68 (ARM64) still waits for the owner's ARM64 host: the aarch64 musl release build passes at b52da76 (tarballs 6.8M/4.5M/3.8M); the measurement (option A) needs the host.
- **fix:** A Deployment's generation no longer moves when the controller-manager records its revision (#285): the `deployment.kubernetes.io/revision` annotation rides on the controller's `/status` write, as upstream's UpdateStatus, instead of a main-resource PUT, and a `/status` write keeps the stored generation whatever annotations it carries. Found by `builtin-generation.sh`'s first run (conform.g8.lo, main's goldens): generation 3 for one spec change; the rig also gained the Node its Pod needs and checks the ReplicaSet's observedGeneration instead of a fixed generation.
- **test:** #159 closed: `gc-orphan-load.sh` on conform.g8.lo from goldens — d5f48f5 (13 runs, 260 orphaning deletes) and main (8 runs, 160): 0 unsafe deletions, slowest 4.4 s of the spec's 120 s; the failing commit efbea2d as a control takes 21–34 s (its 30 s GC sweep), the likely cause of the 2026-09-27 failure under six chunks.
- **fix:** `test/conformance/fetch.sh` refuses a delivery missing any of kube-apiserver, kube-controller-manager, kube-scheduler or fastetcd: `stormcentral component fetch` can answer exit 0 with only some of them (stormcentral#1076).
- **docs:** #285 (1.36 API) audit: no removed-upstream group/version is served; resourceVersions are already decimal (KEP-5504). Filed for the rest: rustkube-node#286 (Pod `status.observedGeneration`), #287 (`--authentication-config`), #288 (external SA token signing), #289 (externalIPs deprecation warning).
- **feat:** Ordered namespace deletion (#285, upstream's OrderedNamespaceDeletion, GA in 1.34): a terminating namespace's Pods are deleted first, and nothing else in it is deleted while one is left, so a Pod never outlives the NetworkPolicy, Secret or ServiceAccount it runs under. Rig `namespace-order.sh`.
- **feat:** Job `spec.managedBy` (#285, GA in 1.35): the Job controller leaves a Job whose `managedBy` names another controller (no Pods, no status); the apiserver refuses a value that is not a domain-prefixed path or is over 63 bytes, and any change on update (422, upstream's wording). Rig `job-managed-by.sh`.
- **fix:** Sidecar containers (init containers with `restartPolicy: Always`, GA in 1.33) count as upstream's PodRequests/PodLimits (#285): they add to the pod's total, and an ordinary init container is sized beside the sidecars started before it. One rule (`apimachinery::pod_resources`) for the scheduler's resource fit, ResourceQuota usage and LimitRanger's Pod aggregate. Before, a sidecar was taken as an ordinary init container (the larger of it and the containers), so a node could be overcommitted by every sidecar; LimitRanger's Pod limits left init containers out.
- **fix:** Built-in objects carry `metadata.generation` as upstream's strategies keep it (#285): `1` on create and +1 on a main-resource change of `spec` for Pods (1.35), Deployments (also annotations), ReplicaSets, StatefulSets, DaemonSets, ReplicationControllers, Jobs, CronJobs, PDBs, NetworkPolicies, Ingresses, CRDs, admission policies/bindings, webhook configurations (`webhooks`), FlowSchemas, PriorityLevelConfigurations, DeviceClasses, ResourceSlices; `/status`, metadata-only writes and the scheduler's bind leave it; a client's value is never taken; the update that starts a deletion moves it on. Before this no built-in had one, so the workload controllers reported `observedGeneration: 1` against nothing and `kubectl rollout status` could not tell a new spec from an old one. Rig `builtin-generation.sh`.
- **chore:** The unused `k8s-openapi` 0.24 (`v1_32`) dependency is removed (#285): nothing imported it — rustkube's objects are JSON and its protobuf comes from the vendored release-1.36 `.proto` — but its feature read as rustkube being on the 1.32 API. `serde-value` and `ordered-float` 2.10.1 went with it.
- **docs:** #284 (cold container start 1.49 s on 12.32-flowsdn, 1.3 s outside the kubelet) did not reproduce: 0.3–0.5 s on pvetest2 in all eight installs since (12.33–12.40), ~0.1 s outside the kubelet as before; closed without a trace.
- **fix:** Two apiserver tests carried `#[test]` twice (`rbac_engine.rs`, `handlers/resource.rs`): rustc's `duplicated attribute` warnings in the test build are gone.
- **test:** Conformance binaries come from the commit's goldens (#140, owner: "Goldens"): `test/conformance/fetch.sh <sha>` reads kube-apiserver/-controller-manager/-scheduler from the rustkube-* stage goldens built at `<sha>` and fastetcd from its golden (`stormcentral component fetch`, stormcentral#557, sha256-checked), writes the MANIFEST and copies it to conform.g8.lo; `vm.sh` takes that directory (no rsync from dev). `stage.sh` and its `/build/assets` write are removed. Goldens are release builds.
- **fix:** `--client-ca-file` is waited for at start (absent, empty or half-written; 250 ms polls, 120 s) like `--client-crl-file`, instead of read once (#286). On stormcos 12.39 the bundle is written by `stormcert-forge-trust`, which starts beside the apiserver (stormcos#572); a missing file failed the start into stormd's restart back-off. Not the cause of #286's 13 s: that was the kubelet's first create of the apiserver container refused by stormpump on its ublk root (stormblock#485).

### 2026-10-14
- **fix:** Creating anything in a Terminating namespace is upstream's 403 with the `NamespaceTerminating` cause on `metadata.namespace` (#282). client-go's event recorder treats that cause as expected and drops the event quietly; without it a kubelet's events for pods of a deleted test namespace read as a node permission problem. Nodes were never refused events by RBAC (`system:nodes` is bound to `cluster-admin`, #228). Rig `node-events.sh`.
- **docs:** #147 shipped: the WFFC binder and scheduler fixes (p99 0.928 / 0.591 / 0.279 s on pvetest1/pvetest2) are in golden-rustkube-*-9184c2d39ee2; the hardware scale/multi-node acceptance moves to #281.
- **docs:** #68 still parked: no ARM64 test machine registered; the item waits behind stormcentral#847 (the wait-owner loop) rather than being re-labelled.

### 2026-10-13
- **test:** `service-create` (#113) prints its timings as `NOTE` lines (kept in the pod log when it passes); #113 verified (8/8 in three rigs runs) and closed.
- **fix:** An aggregated APIService is proxied as soon as this apiserver's own check passes (#83): the proxy's table followed the stored status a second behind, so a client that saw `Available` True was answered 503 for up to that second.
- **fix:** `aggregation.sh` reads its proxied watch through the response decoder.
- **docs:** #101 verified: `secret-stringdata` 5/5 in three rigs runs (pvetest1, pvetest2); closed.
- **docs:** #115 verified: `bad-token` 9/9 in three rigs runs (pvetest1, pvetest2); closed.
- **docs:** #139 verified: `compaction` 10/10 on pvetest2; closed.
- **fix:** A continue token or `Exact` LIST whose revision is compacted is 410 `Expired` against fastetcd before v1.14.0 too (#139): its compacted error reads `required revision N has been compacted (…)`, which rustkube did not recognise, so the answer was 500. A WATCH from a compacted revision gets its ERROR 410 instead of hanging: etcd-client keeps only the id of the create response, and a store that refuses a compacted start in that response (fastetcd before v1.14.0) left a silent stream; the adapter now reads at the start revision once the watch is made.
- **fix:** `compaction.sh` reads its watch through the response decoder.
- **docs:** #121 verified (`cr-schema` 34/34 on pvetest2), closed; SSA keyed-list ownership filed as #275.
- **feat:** Custom resources are validated against their CRD version's structural schema (#240, the flowsdn audit on #121): `type` (with `x-kubernetes-int-or-string`), `required`, `enum`, `pattern`, `min/maxLength`, `minimum`/`maximum` (exclusive), `multipleOf`, `min/maxItems`, `min/maxProperties`, and `x-kubernetes-list-type` `set`/`map` uniqueness, on create, PUT, PATCH and apply: 422 `Kind.group "name" is invalid: spec.x: …` with upstream's field errors, nothing stored. An update keeps a value the stored object already had (upstream's ratcheting). A `null` the schema does not allow is pruned before defaulting, as upstream does. Not checked: `format`, `allOf`/`anyOf`/`oneOf`/`not`, CEL rules, `/status`.
- **test:** `cr-schema.sh` gains the audit's C3/C4/C6 over HTTP, Namespaced and Cluster CRDs, every write path, and ratcheting.
- **docs:** #150 verified: `service-ports-patch` 10/10 on pvetest2; closed.
- **test:** `test/e2e/service-ports-patch.sh` (#150, suite `rigs`): Service ports by strategic merge patch against a real apiserver (in place, add, 53/UDP beside 53/TCP, `$patch: delete`, `$setElementOrder/ports`; container ports by containerPort).
- **docs:** #149: the one-host multi-master failure matrix passes 25/25 on pvetest2 (takeovers 15.8–17.7 s against a 15 s lease); README, test README, event-driven design.
- **test:** `multi-master` (#149) adds a master partition (apiserver C reaches fastetcd through a userspace proxy the rig closes: C refuses writes with a 5xx, the standby controller-manager on B takes over and acts, healed C reads current and the old leader adds nothing) and one member paused (writes go on).
- **fix:** A create in a namespace whose read fails for any reason but absence now gets that failure, e.g. 503 when the datastore has no quorum, not 403 "namespace … not found" (#149, found by the multi-master rig). A missing namespace is upstream's 404 NotFound `namespaces "x" not found`.
- **test:** `multi-master` (#149) requires a 5xx for a write during quorum loss, retries (timed) the first LIST through C after quorum returns, and prints failover diagnostics as `NOTE` lines.
- **test:** Suite `multi-master` (#149): rigs-night's multi-master rig on its own, day-sized (15 min budget), so the failure matrix runs outside the night window.
- **docs:** #176 verified: every `rigs` rig runs the controller-manager and scheduler under their least-privilege roles, 51/63 passing on pvetest1 with no 403 for either; closed (the Node authorizer stays #228).
- **docs:** #138 verified: `pod-limit` 12/12 with its Scheduled/FailedScheduling checks in three `rigs` runs on pvetest1; closed.
- **perf:** The scheduler writes a WaitForFirstConsumer claim's `selected-node` in the background, with the node reserved first, the way binds already are (#147). Inline, 25 such Pods queued behind one another's claim writes, ~60 ms each: create→selected went 0–1.5 s down the queue and their binds waited behind it (`wffc-latency`, run 874df289d5 on pvetest1: create→bound p99 1.95 s). If a claim write fails, the reservation is dropped and the Pod is retried with backoff, as before.
- **perf:** The PV binder binds a provisioner's pre-bound volume in one pass (#147), as upstream's binder does. It writes no PUT on the already pre-bound PV, then the claim's `volumeName`, then the claim's Bound status from that answer. Before, the Bound status waited for the claim's own update to come back round (a queue pass plus a store GET of the PV), ~0.5 s a claim under 25 at once.
- **docs:** #147 results with both changes, `wffc-latency` on pvetest1: create→bound p99 0.928 s (5bdcbdac41) and 0.591 s (756f2f6c20), against 1.95–2.27 s before. pv→claim-bound (p50 0.34 s) is the largest step left. The golden waits for stormcentral#827.
- **fix:** `wffc-latency` (#147) reads its watch streams through the response's decoder. Reading the raw socket returned chunked-encoding size lines, so every watcher died on its first line and the per-step columns were empty (run 7cac9d5177). A watcher that stops now says why.
- **test:** #137 closed: `dra-crud` (resource.k8s.io/v1 CRUD, protobuf, `/status`, deletecollection) passed 41/41 in all four `rigs` runs (C2NR0Q2 ×3, pvetest1). Allocation stays #225.
- **feat:** VirtualMachine template edits reach the running VMI, in KubeVirt's LiveUpdate shape (#269; stormvm#23/#24). The node's hotplug handles these, so they are written into the VMI's spec and the kubelet applies them (rustkube-node#246/#247): `domain.cpu.sockets` up to the VMI's `maxSockets`, `memory.guest` up to `maxGuest`, a `bridge`-bound interface on a non-pod network added or removed with its network, a virtio/SCSI disk added with its volume (cloud-init seeds excepted), and a disk removed if the kubelet reported it `hotplugVolume`. Anything else waits for the next start and sets the VM condition `RestartRequired`, whose message names the fields. That covers another field, a change past the maxima or with no maxima, a boot disk removed, and a live change the kubelet refused (`HotplugSynchronized` False). The condition clears when a new VMI takes the template or the template is put back. Units, plus cases in `vm-runstrategy.sh`.
- **test:** `wffc-latency` (#147) times each step of the WaitForFirstConsumer chain (selected-node, PV written, claim Bound, Pod bound) from watches, with percentiles and a per-Pod line. `rigs.sh` copies every rig's `NOTE  …` measurement lines into the pod log.
- **test:** #180 closed: on C2NR0Q2 (12.14, cilium), `node-logs` run a1e677f99d read 244 pod logs from 2026-10-10 on, including the cilium agent's, and found no watch-stream decode error. The `metadata-watch` rig passed 14/14 in three runs.
- **test:** New suite `/test node-logs` (#180). It reads the node's pod logs (`/var/log/pods`, read-only host path) for client-go's watch-stream decode errors and reports the full text of any match. It asks #180's question of a machine's current release with no ssh.
- **fix:** `/test rigs|rigs-night` runs `/rigs/run.sh` as a child instead of exec'ing it (#173). stormcentral's results reader waits only while a process named `test` runs, so the exec had it archive `/results` before the first rig finished. Run fe841f11a1 kept one 64-byte log out of 63.
- **fix:** `test/rigs.sh`: a failed rig with no `FAIL` line (its Python stopped on an exception) now names the error line in its result instead of an empty detail.
- **test:** `test/rigs.sh` prints a failed rig's last 150 lines to the pod log. stormcentral's results reader archives `/results` at the test's start on every component (stormcentral#804; my exec fix above was not the cause), so the pod log is the only full record. Filed stormpump#153: containers have no `/dev/fd`, so `lib.sh`'s `exec > >(tee …)` fails in the pod.
- **test:** #171's `cache-reads` rig passed 14/14 in all three `rigs` runs on C2NR0Q2: LIST/GET at `RV=0` served by the watch cache, and a 50+50 relist storm adds no datastore Range.
- **test:** First completed `rigs` run on a test machine (fe841f11a1, C2NR0Q2, at 1414947): 63 rigs in 1048 s of the 1800 s budget, 51 passed, 12 failed. The lists need no rebalancing.

### 2026-10-10
- **fix:** The node lifecycle controller follows upstream (#267, server8 12.14). Its answer to a dead node is unchanged; the defects were around it:
  - **New behaviour:** a node whose Lease is stale or missing past 40 s gets every condition `Unknown` ("Kubelet stopped posting node status.") and the `unreachable` NoSchedule/NoExecute taints. A fresh heartbeat with Ready=False gets `not-ready`; Ready=True clears both.
  - **What it did before:** wrote Ready=`False` with `not-ready` taints, and overwrote `lastHeartbeatTime` with the current time. That time is now kept, so a dead node shows when it was last heard from.
  - **No Lease:** judged by the newer of its creation and its Ready heartbeat.
  - **Write errors:** a node write that fails now fails the pass with its reason. The worker retried before, but logged `error=None`, so a node that could not be marked never said why.
  - A unit test drives the controller against a scripted apiserver: nodes dead 9 days before it started, one with a Lease and one without, are marked and their pod evicted, and a live node is untouched. The same test showed the old controller *did* mark such a node, so server8's stall had another cause, not yet known.

### 2026-10-09
- **fix:** A rolling update no longer stalls when its surge pod cannot schedule (#266, stormcos#482). The old ReplicaSets are scaled down by upstream's `reconcileOldReplicaSets` arithmetic:
  - The budget is `allPods - minAvailable - newUnavailable`. Unavailable old replicas go first; then available ones, down to `available - minAvailable`.
  - A pass that scales the new ReplicaSet leaves the old ones until the next pass.
  - Before, the budget started from *available* pods and subtracted the new ReplicaSet's pending pods again. So with cilium-operator's `replicas: 1, maxUnavailable: 100%` and a required hostname anti-affinity on one node, the old pod never went and the new one never scheduled.
  - As upstream, an old pod may now go while a new one is pending, whenever the floor holds without it.
- **test:** rollout units: the issue's case pass by pass, unhealthy-first, the floor (updated to upstream's behaviour), maxUnavailable 0 holding. New `test/e2e/rollout-unschedulable.sh` (suite `rigs`).
- **feat:** Bootstrap-token authentication (#264, stormcert#78), as upstream: a bearer `<id>.<secret>` is checked against the Secret `kube-system/bootstrap-token-<id>` (`type: bootstrap.kubernetes.io/token`, `usage-bootstrap-authentication: "true"`, not past `expiration`). It authenticates as `system:bootstrap:<id>` in `system:bootstrappers`, plus any `auth-extra-groups` under `system:bootstrappers:`. The Secret is read from the watch cache, else the store, so deleting it revokes the token. TokenReview answers it.
- **feat:** CSR admission (#264):
  - On create, `spec.username` and `spec.groups` are the authenticated requester's, over whatever the body says. Before, the body's values were stored, so a client could claim to be `system:node:x`. On update, `spec` is kept as stored.
  - `/approval` needs `approve`, and a `/status` write that changes `status.certificate` needs `sign`, on `signers` named the signerName or `<domain>/*` (upstream's CertificateApproval/Signing).
  - A bootstrapper (in `system:bootstrappers`, not `system:masters`) may create only `storm.io/forge-node` CSRs, and read only its own: GET by name, or a WATCH of exactly its name.
- **feat:** New ClusterRole `system:storm:forge-node-signer` for stormcert, reconciled at boot and not bound (stormcos binds stormcert's identity). It allows reading CSRs, `/approval` and `/status`, `approve`/`sign` on `storm.io/forge-node`, `machines.storm.io`, reading `enrollmentpolicies.storm.io`, and creating those two CRDs.
- **fix:** The controller-manager's role holds `sign` for the four `kubernetes.io/*` signers it signs (#199); it had `sign` only for kubelet-client, which the new check would have refused.
- **test:** Units for bootstrap tokens (shape, valid, refusals including expired), CSR admission (stamp, signer narrowing, update keeps, pinned watch) and both roles. New `test/e2e/bootstrap-token.sh` (suite `rigs`).
- **docs:** ARM64 (#68): MikroTik is not a target (owner); the measurement waits for an ARM64 host the owner is setting up. releasing.md and the rose plan say so.
- **feat:** `kube-apiserver --client-crl-file` (#260, stormcert#61): CRLs, PEM or DER, one per signer, repeatable or comma-separated. A client certificate whose serial a CRL lists is refused at the TLS handshake. It is wired as rustls's `with_crls`: only the end-entity certificate is checked, a CA no CRL covers is not refused for that, and a CRL past its nextUpdate is still applied. Each file is re-read every 30 s with the client CA (#105), so a re-signed CRL applies to new connections with no restart. A missing, unreadable or unparseable file is logged and the last good CRL stays in force. At start each CRL is waited for like a credential (120 s) and must parse, and `--client-crl-file` without `--client-ca-file` is refused. Watched files (serving pair, client pairs, CA, CRLs) now log once when they become unreadable.
- **test:** CRL units (PEM/DER/garbage, revoke without restart, bad CRL kept out, CA reload keeps the CRL, uncovered CA accepted). New `test/e2e/client-crl.sh` (suite `rigs`).
- **feat:** `kube-apiserver --data-dir` and `--cluster-domain` do something (#88, owner's choice B). They were parsed and never read. The `--tls` self-signed certificate is now kept in `<data-dir>/apiserver.crt` and `apiserver.key` (key 0600, written atomically): written on first start and reused after a restart, so a client can trust the file — upstream's `--cert-dir` behaviour under this name. A stored pair is regenerated when it is unusable, its key is not the certificate's, it has 30 days or less left, or it lacks a SAN this start wants. The pair is followed on disk like `--tls-cert-file`. The SAN `kubernetes.default.svc.<cluster-domain>` replaces the hard-coded `…cluster.local`, so a changed `--cluster-domain` regenerates the certificate. A data dir that cannot be written is not fatal: the certificate is served from memory with a warning, as before. No caller changes (stormcos passes neither flag; stormblock-csi's e2e passes `--data-dir`).
- **test:** `self_signed` units (written once then reused, domain change, mismatched/partial pair, unwritable dir), `certs::cert_dns_sans`. New `test/e2e/tls-data-dir.sh` (suite `rigs`).
- **chore:** The legacy Terragrunt/RPM provisioning path is retired (#157, owner's decision). Removed: `deploy/terragrunt/` (masters, tcluster1–4, tnode1, cloud-init templates), `deploy/packaging/` (the `kubernetes-rs` RPM), `deploy/systemd/` (only the RPM installed it), `deploy/new-tcluster.sh`, `replace-master.sh`, `ha-soak-test.sh`, `verify-cluster.sh`. It could not install anything current: cloud-init fetched an RPM no release has carried since v0.7.30, and expected kube-proxy/CRI-O from rustkube-node. docs/terragrunt-deploy.md is now a short note pointing to stormcos and git history. Kept: `gen-pki.sh` (default output now `deploy/pki/`, gitignored), `gen-node-token.sh`, `renew-certs.sh`.
- **docs:** `renew-certs.sh` no longer tells the operator to restart the controller-manager and scheduler after a client-certificate renewal; they follow it on disk (#105).
- **docs:** Refresh from the code since 2026-10-02 (`git log --since=2026-10-02`). README checked at 2026-10-09: *How it ships* re-read from stormcos 73091eac (fastetcd mutual TLS, `--token-auth-file`, HTTPS 10257/10259 with their serving pairs, controller-manager/scheduler bound to their own roles rather than cluster-admin, which flags stormcos does not pass); e2e rigs are the test image's `rigs`/`rigs-night` suites, not build-slot jobs; the build volume; the scheduler does set `nominatedNodeName`; the PV binder's parallel claim workers; #153/#154 closed; write-phase timing, NotFound wording, the stormblock provisioner's class check and `volumeMode`. CLI tables re-checked against `cmd/*/src/main.rs` (unchanged). docs/: storage, certificates (SA key rotation, front-proxy pair, ES256), metrics (cache reads, compaction, reconnects, write phases), inventory, oc-compatibility, presentation (not re-rendered), test/README (every rig and its suite), conformance, releasing (aarch64, no workflow), design, handoff, scale; audit addendum in docs/changes-since-2026-09-18.md. Stale comments fixed in aggregation.rs, hpa.rs, build-release.sh, test/build.sh, test/requires.toml.
- **docs:** Filed from the pass: #257 (stormblock PV reclaim policy read from the claim, so a `Retain` class is ignored), #258 (the HPA scales only apps workloads, not through `/scale`).

### 2026-10-08
- **fix:** The in-kubelet stormblock provisioner copies the claim's `volumeMode` onto the PV it writes (#201). It wrote none, so admission defaulted the PV to `Filesystem`, and the binder never paired a `volumeMode: Block` claim with its own pre-bound PV. The field is immutable on a PV, so the node could not correct it. Unset stays `Filesystem`.
- **test:** PV-shape unit; `test/e2e/stormblock-class.sh` gains a Block claim that must get a Block PV and bind.
- **feat:** Write-phase timing and slow-request logs (#191). Every guaranteed update (PATCH, status PUT/PATCH, apply) records `apiserver_write_phase_duration_seconds{phase}`: `read`, `mutate`, `webhooks`, `write` and `retry_wait`, each summed over the attempts. One over 100 ms logs `slow write` at warn, with the key, the attempts, and the total and each phase in ms. Any request over 100 ms logs `slow request` with method, path, code and ms; watches, logs, exec/attach/port-forward and proxies are left out. A 729 ms pod status PUT on an idle node had no breakdown; the next one says where its time went (docs/metrics.md).
- **test:** long-running-request unit. New `test/e2e/status-put-latency.sh` (suite `rigs`): status PUT p50/p99 on an idle apiserver, and a 300 ms webhook named by the breakdown.
- **feat:** The CSR controller leaves an external signer's CSRs alone (#199, stormcert#51). A new controller-manager flag, `--csr-external-signer-names` (comma-separated or repeated), lists signerNames that stormcert handles; a CSR naming one is neither auto-approved nor signed here, so stormcert's policy approves it and only its CA writes `status.certificate`. Independently, the controller now signs only upstream's own signers (`kubernetes.io/kube-apiserver-client`, `kube-apiserver-client-kubelet`, `kubelet-serving`, `legacy-unknown`); any other signerName (`stormcert.io/…`) was signed with the cluster CA once approved, and no longer is.
- **test:** signer-selection unit. New `test/e2e/csr-signers.sh` (suite `rigs`).
- **fix:** NotFound names the object as the API does (#109). A missing object is `namespaces "x" not found`, `deployments.apps "web" not found`, `widgets.example.com "w" not found`, read from the storage key (`storage::not_found_at`). The Status carries `details` `{name, group, kind}`, as upstream's does; `ApiError` gained an optional `details`. Before, the message was `resource "/registry/namespaces/x" not found`, which leaked the key layout. A custom-resource path whose type no CRD serves is now `the server could not find the requested resource`, as #110's built-in check answers.
- **test:** key-to-message unit. New `test/e2e/notfound-message.sh` (suite `rigs`).
- **fix:** The in-kubelet stormblock provisioner acts only on its own class (#92). It still selects claims of the class named `stormblock`, and now also requires that class's `provisioner` to be this path's: `stormblock.storm.io`, as stormcos's manifest says, or `stormblock.storm.io/in-kubelet`. A `stormblock` class of a CSI driver, or no such class, is left alone; before, it got an in-kubelet PV beside the driver's. The claim worker watches StorageClasses, so a class change wakes its claims. The manifest collision itself was resolved by stormblock-csi@931b085 (its class is `stormblock-csi`).
- **test:** class unit. New `test/e2e/stormblock-class.sh` (suite `rigs`).
- **build:** ARM64 builds (#68). `deploy/build-release.sh` builds `aarch64-unknown-linux-musl` without `cross`: clang (`--target=aarch64-unknown-linux-musl -ffreestanding`) and `llvm-ar` for `ring`'s C, linked by `aarch64-linux-gnu-gcc`, all present on the build VMs. Every aarch64 binary must start under `qemu-aarch64-static`. Verified through sc-build at 8e82cca: kube-apiserver 16M, kube-controller-manager 11M, kube-scheduler 8.7M, static, with arm64 images and tarballs. The first attempt (GNU gcc as the C compiler: no libc headers) failed as #237, closed.
- **feat:** `nodes/{name}/proxy` is served (#108). `/api/v1/nodes/{name}/proxy[/{path}]`, every method, is passed to the node's kubelet at `https://<address>:10250/{path}`, with the query, body, `Content-Type` and `Accept`, and the apiserver's own bearer token (the kubelet's TokenReview, as for `pods/log`). The kubelet's status, content type and body are streamed back.
  - **Authorization:** as `nodes/proxy` (GET `get`, POST `create`, …); the RBAC path parser knew no such path and refused it as unrecognized. It's in `/api/v1` discovery. An unknown node is 404, a node without an address 503.
  - `kubectl get --raw /api/v1/nodes/<n>/proxy/stats/summary` works. `oc adm node-logs` also needs the kubelet's `/logs/`, filed as rustkube-node#198.
- **test:** path and RBAC-parse units. New `test/e2e/node-proxy.sh` (suite `rigs`, stub kubelet).
- **chore:** `.github/workflows/images.yml` removed (#114). GitHub Actions has been disabled on the repository since the owner's 2026-09-27 decision, so the workflow could not run; builds and tests are sc-build's, delivery is the component golden. `.github/secret_scanning.yml` stays: it configures secret scanning, not CI. docs/releasing.md and the audit table no longer call the removal pending.
- **feat:** SelfSubjectReview, "who am I" (#116): `POST /apis/authentication.k8s.io/v1/selfsubjectreviews`, in discovery. It answers `status.userInfo` with the caller's username and groups as the apiserver authenticated them, `system:authenticated` included; `kubectl auth whoami` uses it. `system:basic-user` grants it to every authenticated user, and is now reconciled at boot (not create-only), so existing clusters gain the rule.
- **test:** unit for the response. New `test/e2e/whoami.sh` (suite `rigs`).
- **feat:** The ephemeral-volume controller (#94, `ephemeral.rs`), as upstream's. A Pod's generic ephemeral volume (`volumes[].ephemeral.volumeClaimTemplate`) gets PVC `<pod>-<volume>` in its namespace, with the template's labels, annotations and spec, owned by the Pod (`controller`, `blockOwnerDeletion`), so the garbage collector deletes it with the Pod. A claim of that name the Pod does not own is not adopted: the Pod gets a Warning `FailedCreate` Event ("… pod is not owner"). A Pod being deleted gets no claims. The controller-manager's bootstrap role gains `create persistentvolumeclaims`.
- **test:** template-to-claim unit; RBAC assertion. New `test/e2e/ephemeral-volume.sh` (suite `rigs`).

### 2026-10-07
- **feat:** Aggregated discovery (#107). When `Accept` asks for `application/json;g=apidiscovery.k8s.io;v=v2;as=APIGroupDiscoveryList` (or `v2beta1`), `/api` and `/apis` answer one `APIGroupDiscoveryList`, with the requested media type and `Vary: Accept`. It carries every group (built-in, CRD, aggregated), each version preferred first, and each resource with `responseKind`, `scope`, verbs, short names, categories, and its subresources folded in.
  - **Source:** the same lists the legacy `/api/v1` and `/apis/<g>/<v>` documents serve (`discovery::builtin_lists`, which now includes events.k8s.io and metrics.k8s.io), plus the CRD registry, so the two views cannot disagree.
  - An aggregated API's versions are listed without resources, `freshness: Stale`.
  - The protobuf form is not offered; clients list the JSON one after it. `oc adm inspect` exits 0.
- **test:** negotiation and v2-shape units. `test/e2e/oc-adm.sh`: `inspect` → `works`, plus checks of the `/apis` media type and `/api`'s pods.
- **feat:** `authorization.openshift.io/v1` reviews are served (#106): `subjectaccessreviews`, `namespaces/{ns}/localsubjectaccessreviews`, `resourceaccessreviews` and `namespaces/{ns}/localresourceaccessreviews`, create only, in `/apis` and discovery, governed by ordinary RBAC.
  - **SubjectAccessReview:** the OpenShift body (`verb`, `resource`, `resourceAPIGroup`, `resourceName`, `namespace`, `user`/`groups`, or the caller when neither is set; `isNonResourceURL`/`path`) is answered by `RbacEngine` as `SubjectAccessReviewResponse`.
  - **ResourceAccessReview:** answered as `ResourceAccessReviewResponse` with `users` and `groups` from the new `RbacEngine::who_can`: the subjects of every ClusterRoleBinding, and every RoleBinding in the namespace, whose role permits the request (ServiceAccounts as `system:serviceaccount:…`), plus `system:masters`. `evalutionError` is spelled as OpenShift's API spells it.
  - OpenShift kinds asked about in the legacy empty group (`projects`, `routes`, …) are answered for their own group too, as `oc adm new-project`'s check asks.
  - `oc adm policy who-can` and `oc adm new-project` work.
- **test:** request-mapping unit. `test/e2e/oc-adm.sh` flips `policy who-can` and `new-project` to `works` and checks who-can's output.
- **feat:** The scheduler preempts (#84), as upstream's DefaultPreemption. `preemption.rs` was rewritten on the scheduler's own filters and cluster state, and is called when a Pod fits on no node.
  - **Choice:** a candidate node is one where removing all lower-priority Pods (not already terminating) lets the Pod pass every filter, storage included. Victims are reprieved while the Pod still fits: PodDisruptionBudget-protected first, highest priority first. The node with the fewest budget violations, then the lowest highest-victim priority, priority sum and victim count wins. `preemptionPolicy: Never` preempts nothing.
  - **Action:** the Pod gets `status.nominatedNodeName`, and the victims are evicted through the Eviction API (a budget can still refuse), each with a `Preempted` Event. The Pod binds once they are gone, and the bind clears `nominatedNodeName`.
  - **Waiting:** a nominated Pod holds its node's room against Pods of no higher priority, and does not preempt again while its victims terminate.
  - The scheduler's bootstrap role gains `create pods/eviction`.
- **test:** preemption units (victim choice and node ranking, Never/equal/no-help/terminating cases, the budget-protected reprieve); RBAC unit. New `test/e2e/scheduler-preemption.sh` (suite `rigs`).
- **fix:** A resource no built-in group-version serves is 404 `the server could not find the requested resource`, for every method (#110). The generic handlers sit behind catch-all routes, so `GET /api/v1/replicationcontrollerz` answered 200 with an empty `replicationcontrollerzList`, and a write to it was stored. The check (`served.rs`, inside authorization) reads each built-in group-version's own discovery list (`discovery::advertised`), so it cannot drift from what clients are told. Custom resources, aggregated APIs, events and metrics are left to their handlers. A registered CRD's resource in a built-in group still passes.
- **test:** path parsing unit; a discovery unit that every advertised generic resource has its own list kind and the apply table names nothing unadvertised. New `test/e2e/unserved-resource.sh` (suite `rigs`).
- **fix:** The GC retries an orphan deletion that could not cut every dependent's owner reference (#159). A lost resourceVersion race or a refused patch used to leave the owner's `orphan` finalizer in place until some later event woke it. It now fails the pass, which is retried with backoff.
- **docs:** #159's investigation of the intermittent "orphan RS created by deployment" conformance failure at efbea2d is recorded in docs/conformance.md. The GC at that commit was a 30 s sweep: orphaning could take longer than the spec's 2 minutes under load, and a ReplicaSet whose Deployment appeared mid-sweep could be deleted as ownerless. The #146 GC (d69e618) closed both.
- **test:** New `test/e2e/gc-orphan-load.sh` (suite `rigs`): the spec 20 times concurrently under churn, separating unsafe deletion from latency.
- **feat:** ResourceQuota (#124). Usage and scope rules live in `apimachinery::quota`, shared by both halves so they count alike.
  - **Controller** (`resourcequota.rs`): each quota's `status.hard` and `status.used`, from its namespace's Pods (compute requests/limits plus overhead, counts; finished Pods excluded), Services (node ports, load balancers), Secrets, ConfigMaps, PVCs (storage, per StorageClass), RCs, ResourceQuotas, ReplicaSets and any other `count/<resource>.<group>` (by LIST). Scopes `Terminating`, `NotTerminating`, `BestEffort`, `NotBestEffort` and `PriorityClass` are honoured. It wakes on changes to the watched kinds and resyncs every 5 minutes.
  - **Admission** (`quota_admission.rs`, last stage of create admission): every covering quota is checked. The refusals are 403, in upstream's words: `exceeded quota: …`, `failed quota: …: must specify …`, `status unknown for quota`. The create is then charged to `status.used` by compare-and-swap, with rollback if a later quota refuses, so concurrent creates cannot overrun a quota. The controller waits 5 s after a charge before lowering a usage.
  - Not done: updates (a PVC resize, a Pod resize) are not charged; `CrossNamespacePodAffinity` scope.
- **test:** quota units (Pod compute, counts, Service/PVC extras, scopes, formatting), admission refusal wording, controller units. New `test/e2e/resource-quota.sh` (suite `rigs`).
- **feat:** RuntimeClass (#135). `node.k8s.io/v1` `runtimeclasses` is served: cluster-scoped, generic handlers, `/apis`, discovery, apply table, protobuf (the schema was already vendored).
  - **Admission:** a Pod with `runtimeClassName` is admitted against its class, as upstream's plugin. A missing class is 403 `pod rejected: RuntimeClass "x" not found`. The class's `overhead.podFixed` becomes `spec.overhead`; a different overhead, or overhead without a class that defines one, is 403. The class's `scheduling.nodeSelector` is merged (a conflicting value is 403) and its tolerations added.
  - **Scheduler:** `spec.overhead` is added to a Pod's requests in resource fit and node accounting.
  - Whether the kubelet runs the class's `handler` is rustkube-node's.
- **test:** admission unit (overhead, equal spellings, mismatches, scheduling merge, conflict); scheduler unit (overhead added). New `test/e2e/runtime-class.sh` (suite `rigs`).
- **feat:** CRD schemas are published in `/openapi/v2` and `/openapi/v3` (#120, `openapi_crd.rs`), built from the CRD registry on each request.
  - **Shape:** every served version of every CRD becomes a definition `{reversed group}.{version}.{Kind}`: its `openAPIV3Schema` (or an object keeping unknown fields when it has none), with `apiVersion`, `kind` and `metadata` properties (upstream's descriptions) and `x-kubernetes-group-version-kind`.
  - **v2** drops what Swagger 2.0 cannot express (`nullable`, `oneOf`, `anyOf`, `not`, the `type` of an int-or-string).
  - **v3** lists each CRD group-version in its index; that document carries the schemas and the resource paths, with `fieldValidation`. `kubectl explain` works on custom resources.
- **fix:** Re-registering a changed CRD drops the versions it no longer serves. A renamed version, or one set `served: false`, stayed served alongside the new state until the apiserver restarted.
- **test:** openapi_crd units (the conformance equality, v2/v3 differences, schema-less, v3 paths). New `test/e2e/crd-openapi.sh` (suite `rigs`).
- **fix:** Startup manifests are admitted as the same object would be through the API (#158). A create from `--manifest-dir` runs `builtin_admission::admit_create`, or for a custom resource its CRD's create strategy (schema defaults and pruning, status, `generation: 1`). A `Reconcile` update runs the update checks PUT and PATCH run, now one function (`resource::builtin_update`): Secret stringData, Service defaults and allocations with commit/abort, immutable ConfigMap/Secret/PriorityClass fields, PVC update rules, Pod scheduling gates. Custom resources get their CRD's update strategy.
  - **Effect:** a Pod from a manifest now gets its ServiceAccount, token volume, tolerations, priority, LimitRange defaults, QoS and phase; a Service without a clusterIP gets one, and node ports; an invalid object is refused and logged instead of stored. Before, only the Namespace and Secret defaults and the Service claims were applied, case by case.
  - **Ordering unchanged:** filename order, EnsureExists by default.
  - **Concurrency:** a manifest refused because another apiserver created the object first counts as already present.
  - **Not applied:** RBAC, webhooks and the requester stamp, as for the apiserver's other own writes.
- **fix:** A Service update carries a node port over by port **name**, as upstream's `patchAllocatedValues` does, so a port whose number changed keeps its node port. It was matched by port and protocol (#132). Service port defaults (`protocol`, `targetPort`) and spec defaults now apply on every write, not only on create.
- **test:** node_port unit updated (names, a changed port number). New `test/e2e/manifest-admission.sh` (suite `rigs`, two boots).
- **feat:** The VMI control verbs are served (#141): `PUT /apis/subresources.kubevirt.io/v1/namespaces/{ns}/virtualmachineinstances/{name}/{pause,unpause,softreboot,freeze,unfreeze}`, what `virtctl pause/unpause/softreboot/freeze/unfreeze vmi` sends.
  - **Path:** each is proxied to the kubelet on the VMI's node, `PUT https://<node>:10250/vmVerb/{ns}/{name}/{verb}` (rustkube-node#94), with the apiserver's bearer token and the query and body passed on. The kubelet hands it to stormvm's router. stormvm's answer comes back as is, including its 404 for a VMI it does not run.
  - A `dryRun` options body is answered without calling the node. A VMI on no node is 409, a missing one 404.
  - The verbs are in discovery, and the `edit` role grants them, as KubeVirt's does.
  - Needs the rustkube-node golden carrying `/vmVerb`.
- **test:** dry-run unit; edit-role assertion. New `test/e2e/vmi-verbs.sh` (suite `rigs`, stub kubelet).
- **feat:** ReplicationController controller (#125). The ReplicaSet reconcile, parametrized by kind (`replicaset::Kind`), also runs over `/api/v1/replicationcontrollers`. Its Pods are owned by `v1`/`ReplicationController` (controller), carry the template's labels, and are named `<rc>-<5>`. Status (`replicas`, `fullyLabeledReplicas`, `readyReplicas`, `availableReplicas`, `observedGeneration`) is written to `replicationcontrollers/status`. ReplicaSets now report `fullyLabeledReplicas` too.
  - **Create defaults:** the selector and the object's labels come from the template's labels when left out; `replicas` defaults to 1, as upstream.
  - **Scale:** `replicationcontrollers/scale` (GET/PUT/PATCH, autoscaling/v1 Scale) is served and in discovery; a Scale's `status.selector` renders an RC's plain label map.
- **test:** units for RC Pod ownership, defaults and the Scale selector. New `test/e2e/replication-controller.sh` (suite `rigs`).
- **build:** `deploy/build-release.sh` works inside sc-build's private volume (#156). `OUT` now defaults to `$TMPDIR/rustkube-release/v<version>` (the checkout's `tmp/` without `TMPDIR`), and the target dir is cargo's own or the job's `CARGO_TARGET_DIR`. The old defaults were `/build/rustkube-release/…` and `/build/cargo/rustkube`, and the header said to run it as root on dev with persistent mounts; those instructions are gone. It prints each artifact's sha256. It is a release-build check, `sc-build deploy/build-release.sh`; delivery stays the component golden. docs/releasing.md rewritten to match.
- **feat:** NodePort allocation, and Service allocations that follow a type change (#132). New `node_port.rs`, `--service-node-port-range` (default `30000-32767`).
  - **Create:** `NodePort`, and `LoadBalancer` unless `allocateLoadBalancerNodePorts: false`, get a node port per port: a random free one from the watch cache's view, or the one named. Taken or out of range is 422, in upstream's words. One number may serve TCP and UDP of one Service. A `ClusterIP`/`ExternalName` Service naming one is 422. Each port is an atomic claim key (`/registry/servicenodeportallocations/<port>`), like the ClusterIP claims, so apiservers cannot share one.
  - **Update** (PUT, PATCH, apply): a ClusterIP or node port the body leaves empty keeps the stored one, as upstream's `patchAllocatedValues`. A set ClusterIP is immutable (422). A change to `ClusterIP` drops the carried-over node ports; to `ExternalName` it drops the ClusterIP too; from `ExternalName` it allocates a ClusterIP and, for `NodePort`, node ports. New claims are given back when the write fails, and the old ones freed once it lands.
  - **Delete** frees the node ports with the ClusterIP. A create that fails after claiming (webhook refusal, name taken) gives its claims back; it used to leak the ClusterIP. Startup claims the node ports existing Services hold, as it does their addresses; manifests claim theirs.
  - Not done: `healthCheckNodePort` for `externalTrafficPolicy: Local`.
- **test:** node_port units (range, update patching and type drops, create refusals). New `test/e2e/service-nodeport.sh` (suite `rigs`).
- **docs:** The presentation was rendered and looked at (#160): all 12 slides as PNG (marp-cli 4.5.1, Chrome 155 headless on a build VM), at d521501 and again after the fixes at 48cb177. Nothing was clipped. Fixed: slide 7's stray line breaks, slide 8's empty table header. Claims brought up to main: served groups (DRA, flowcontrol, metrics.k8s.io), mirroring, controller-manager/scheduler HTTPS and authenticated `/metrics`, build VMs instead of dev, 589 unit tests, rigs on test machines, and the missing pieces (#228, #234, APF enforcement). The render command is in the deck's header comment.
- **fix:** A WATCH honours `timeoutSeconds` (#165): the stream ends cleanly at that deadline, after every event already sent, for built-in, custom-resource, events.k8s.io and Project watches alike. It was ignored, so a watch outlived it until the client's own timeout cut it. client-go saw an error and relisted, stormcos_qa logged a timeout every minute, and rustkube's reflector (which asks for 300 s) relied on its own 330 s deadline (#207). Absent or 0 means no deadline (upstream's randomized `--min-request-timeout` default is #246). A negative value has already expired, as upstream; a non-integer is 400.
- **test:** units for the parsing and for the stream ending at its deadline with its events delivered (and staying open without one). New `test/e2e/watch-timeout.sh` (suite `rigs`).
- **feat:** EndpointSliceMirroring (#133). A Service with no selector gets EndpointSlices mirrored from the Endpoints written for it by hand, as upstream's endpointslicemirroring controller makes them. The Service controller does it, waking on the Service, its same-named Endpoints and the slices labelled with its name.
  - **Shape:** one slice per address type and port set (≤ 1000 endpoints each). Labels: the Endpoints' own plus `kubernetes.io/service-name` and `endpointslice.kubernetes.io/managed-by: endpointslicemirroring-controller.k8s.io`. Annotations: the Endpoints' own, but for the trigger-time and last-applied ones. Owner: the Endpoints, as controller. `ready` true for `addresses`, false for `notReadyAddresses`.
  - **Removal:** the slices go when the Endpoints goes or is labelled `endpointslice.kubernetes.io/skip-mirror: "true"`, when the Service gains a selector, and when the Service is deleted.
  - **Names** are stable: the Endpoints name plus a hash of address type and ports, so an update rewrites the same slice.
- **change:** The Endpoints the Service controller writes for a selector Service are labelled `endpointslice.kubernetes.io/skip-mirror: "true"`, as upstream's endpoints controller labels its own. Each existing one is rewritten once.
- **test:** mirroring units (the conformance shape, splitting by address type and ports, what is mirrored). New `test/e2e/endpointslice-mirroring.sh` (suite `rigs`).
- **feat:** In-place pod resize, the apiserver half (#136): `GET/PUT/PATCH /api/v1/namespaces/{ns}/pods/{name}/resize`, in discovery as `pods/resize`. A write takes only each container's (and sidecar init container's) `resources` and `resizePolicy` from the body or patched Pod, as upstream's resize strategy does, and goes through the Pod's guaranteed update and admission.
  - **Validation (upstream's `ValidatePodResize`, 422):** the QoS class may not change; requests and limits may not be removed; only cpu and memory may change; a non-sidecar init container's resources are fixed; a request may not exceed its limit; static and Windows Pods are not resized.
  - **Version-skew guard:** a Pod with a running container whose status reports no `resources` is refused ("Pod running on node without support for resize"). Until the kubelet resizes and reports them (rustkube-node#192, filed), only Pods with no running container can be resized, and a resize is never accepted and then silently ignored.
  - Memory-limit decreases are allowed under any `resizePolicy`, as since upstream 1.34.
- **test:** pod_resize units (fields taken, every refusal). New `test/e2e/pod-resize.sh` (suite `rigs`).
- **feat:** `flowcontrol.apiserver.k8s.io/v1` is served (#118): FlowSchema and PriorityLevelConfiguration (with `/status`) through the generic cluster-scoped handlers, `/apis` and discovery, the apply table, and protobuf (`flowcontrol/v1/generated.proto`, release-1.36, vendored). Upstream's mandatory `exempt` and `catch-all` PriorityLevelConfigurations and FlowSchemas are created at boot when absent (`apf.kubernetes.io/autoupdate-spec: "true"`). That is what the two "API priority and fairness … API operations" conformance specs need. **Nothing enforces them**: requests are not classified or queued, and no `X-Kubernetes-PF-*` headers are sent; a deleted mandatory object comes back only at the next apiserver start.
- **test:** protobuf round-trip unit for both kinds. New `test/e2e/flowcontrol.sh` (suite `rigs`).
- **fix:** A request that accepts only a Table (`Accept: application/json;as=Table;v=v1;g=meta.k8s.io`, no plain media type after it) to TokenReview, SelfSubjectAccessReview, SubjectAccessReview, LocalSubjectAccessReview or SelfSubjectRulesReview is 406 `NotAcceptable` ("the resource selfsubjectaccessreviews.authorization.k8s.io does not support being converted to a Table"), as upstream answers a resource without a table convertor (#126); the review used to be answered as if JSON were asked. An Accept with a JSON (or other plain) fallback, as kubectl sends, is answered as before.
- **test:** `table::only_table` unit. New `test/e2e/table-review.sh` (suite `rigs`).
- **feat:** LimitRanger admission (#131). On a Pod create, a namespace's LimitRanges of type `Container` fill `defaultRequest` into requests and `default` into limits a container leaves out, and the Pod is annotated `kubernetes.io/limit-ranger` ("LimitRanger plugin set: …"). Then the Pod is checked: per container (`Container`) and summed (`Pod`) against `min`, `max` and `maxLimitRequestRatio`; a PersistentVolumeClaim against `type: PersistentVolumeClaim` `min`/`max` of storage. A violation is 403 in upstream's words ("minimum cpu usage per Container is 50m, but request is 10m"). Not done: updates are not checked (upstream checks only creates of Pods too), and the ranges are read from the datastore on each create in a namespace.
- **fix:** A container with a limit and no request gets the limit as its request (upstream's defaulting), before QoS is computed: a Pod with only limits is `Guaranteed`, not `Burstable`.
- **test:** limitranger units (the conformance spec's values, Pod sums and ratios, PVC bounds, requests from limits). New `test/e2e/limitrange.sh` (suite `rigs`).
- **feat:** `autoscaling/v1` is served (#123): HorizontalPodAutoscaler as a view of the stored `autoscaling/v2` object, converted as upstream converts it.
  - **Conversion:** `targetCPUUtilizationPercentage` ⇄ the cpu Utilization metric, `currentCPUUtilizationPercentage` ⇄ its current metric. Other metrics, behavior, current metrics and conditions travel in `autoscaling.alpha.kubernetes.io/{metrics,behavior,current-metrics,conditions}`, so a v1 client's read-and-write-back loses nothing.
  - **Operations:** get, list and watch (converted line by line), create, update, PATCH (applied to the v1 view), delete, deletecollection, and `/status`.
  - **Discovery:** `/apis` lists autoscaling v2 (preferred) and v1, as the conformance Discovery spec checks.
  - **Protobuf:** `autoscaling/v1/generated.proto` (release-1.36) is vendored, which also gives #86's `Scale` its protobuf schema. The apply table gains autoscaling v1/v2.
- **test:** conversion units (round trip with every annotation, a plain v1 object, list/Status). New `test/e2e/hpa-v1.sh` (suite `rigs`).
- **feat:** `admissionregistration.k8s.io/v1` ValidatingAdmissionPolicy (with `/status`), ValidatingAdmissionPolicyBinding, MutatingAdmissionPolicy and MutatingAdmissionPolicyBinding are served (#119): generic cluster-scoped handlers, discovery, the apply table and protobuf (descriptors in the release-1.36 protos). That is what the four "API operations" conformance specs need. **They are not evaluated**; a create says so in a `Warning` header. CEL evaluation, which the three specs that hang to the suite timeout need, is #234.
- **test:** New `test/e2e/admission-policy-api.sh` (suite `rigs`).
- **feat:** YAML request bodies and server-side field validation for built-in objects (#122).
  - **Bodies:** `application/yaml` is converted to JSON in the transcoding middleware, so every handler takes it. A write without a `Content-Type` is read as JSON, as upstream negotiates; the conformance FieldValidation specs send none and got axum's "Expected request with Content-Type: application/json".
  - **Validation:** a built-in create (POST) or replacement (PUT, `/status`) is checked after authorization against its type, from the protobuf descriptors.
    - `fieldValidation=Strict` refuses unknown fields and repeated keys, 400 `strict decoding error: unknown field "spec.unknownField", duplicate field "spec.replicas"`; a repeated YAML key gives `line N: key …`.
    - `Warn` (the default) names them in `Warning` headers; `Ignore` says nothing.
  - **Not done:** fields accepted under Warn/Ignore are stored, not dropped as upstream drops them. PATCH bodies and CRDs are not checked.
- **change:** All vendored `.proto` files are re-fetched from Kubernetes `release-1.36`, the API posture the apiserver reports; they were `release-1.32`. Only messages and fields were added, none removed or renumbered (checked per field). Without this, a 1.33+ field (pod-level `resources`, …) would be refused as unknown under Strict.
- **test:** protobuf unit for unknown-field paths (nested lists, metadata, inline embeds, a 1.34 field, CRDs/custom kinds skipped); field-validation units for upstream's wording and which writes are checked. New `test/e2e/field-validation.sh` (suite `rigs`).
- **feat:** `networking.k8s.io/v1` ServiceCIDR (with `/status`) and IPAddress are served (#134), as the conformance suite's two "ServiceCIDR and IPAddress API" specs need. They go through the generic cluster-scoped handlers, discovery, the manifest/`kubectl apply` table (which lacked networking.k8s.io altogether) and protobuf; `networking/v1/generated.proto` is re-vendored from release-1.36, adding only these messages. A `kubernetes` ServiceCIDR holding `--service-cidr` is bootstrapped `Ready`, as upstream does. Allocation is unchanged: ClusterIPs come from `--service-cidr` and the allocator's own claim keys; writing an IPAddress per ClusterIP and allocating from extra ServiceCIDRs are not done.
- **test:** protobuf round-trip unit for both kinds. New `test/e2e/service-cidr.sh` (suite `rigs`).
- **feat:** VMI migrate honours `MigrateOptions.addedNodeSelector` (#208), as KubeVirt does (`virtctl migrate --addedNodeSelector`). It was refused with 422. The apiserver carries it onto the VirtualMachineInstanceMigration's `spec.addedNodeSelector` (a non-string value is 422), and a migration created directly may set it too. The scheduler adds it to the VMI's node selector when it places the target; a key the VMI already selects on keeps the VMI's value, so a migration can narrow where the machine goes, never widen it. A selector no node meets is `TargetScheduled=False` with each node's reason.
- **test:** apiserver unit (selector carried, malformed one 422) and scheduler unit (the merge). `test/e2e/vmi-migration.sh` gains the selector forcing the second-choice node and the unmeetable selector.
- **change:** A TokenRequest without `spec.expirationSeconds` gets upstream's one hour, not 24 h (#206). The 24 h existed so a kubelet that asked without it and never refreshed would not cut pods off. rustkube-node#122 (a318daf, in every stormcos release since 11.88) always asks for 3607 s with `boundObjectRef` and refreshes at 80 %. A client that asks without a lifetime and keeps the token over an hour must now refresh, as against upstream.
- **test:** A failed rig's output ends with what failed (#181). `test/e2e/lib.sh` tees the rig's stdout to `$W/rig.out`. After the log tails, `report()` prints `---- failed checks (N):` and every `FAIL  …` line, from bash and from the rigs' Python alike. The FAIL lines used to come before about 200 lines of log dumps, so build-failure issues (#178, #179) quoted openraft INFO and never named the check. `cleanup()` restores stdout first, so `tee` exits and the trap's `wait` does not hang.
- **docs:** Cross-references brought up to the other components' code (#183, stormcos#65).
  - fastetcd forwards member ops to the leader since v0.8.3 (fastetcd#7): docs/terragrunt-deploy.md and the comment in `deploy/replace-master.sh`. The script still targets the leader, which skips the hop.
  - fastetcd-ctl's commands are `put`/`get`/`del`/`snapshot-save`/`status`/`defrag`/`compact`/`alarm`/`auth`, still without `member list`.
  - rustkube-node serves `/metrics` and `/metrics/cadvisor` (rustkube-node#36, closed): docs/metrics.md.
- **fix:** The KubeVirt controllers run only while their CRDs are Established (#172). The VirtualMachine, VMI launcher and VMI migration controllers started unconditionally, so on a cluster without KubeVirt their feeds got 404 and retried every 30 s forever: requests, log lines and `apiserver_request_total` 404s from an idle controller-manager. A gate follows the CRD feed the garbage collector already shares. It starts each controller once all its CRDs (`virtualmachines` / `virtualmachineinstances` / `virtualmachineinstancemigrations.kubevirt.io`) are Established, and stops it when one is deleted. It goes with the term on lost leadership.
- **test:** `test/e2e/deadlines.sh` no longer excludes 404s from the idle check (exactly 0 requests), and checks that no request reached the KubeVirt resources. The KubeVirt rigs create their CRDs, so they check the controllers start. Unit for the Established check.
- **docs:** #166 diagnosed: the rig's `peer server exited: transport error` (2026-09-29) was fastetcd failing to bind its peer port, already in use. In tonic 0.12.3 the only error that ends `Server::serve(addr)` is the bind in `TcpIncoming::new`: accept errors are logged and continued, and the router cannot fail. On loopback at an unprivileged port that means `EADDRINUSE`. ec59f74 already picks ports after compiling and outside the ephemeral range. fastetcd hiding the OS error is fastetcd#137.
- **feat:** `--service-account-key-file` takes several public keys (#223, for stormcos#176's key rotation), as upstream's does: the flag repeated or comma-separated, and several PEM blocks in one file. A ServiceAccount token verifies against any of them; only `--service-account-signing-key-file` signs. So the signing key can be rotated with an overlap: add the new public key, switch the signing key, drop the old key once tokens have turned over. Keys may be RSA (RS256) or ECDSA P-256 (ES256), for signing and for verifying. docs/certificates.md has the rotation steps.
- **test:** auth unit: a token signed by the old RSA key verifies after the signing key becomes a new ECDSA one (two files, or one file holding both), the new key's tokens verify, and dropping the old key ends its tokens.
- **feat:** The `scale` subresource, `autoscaling/v1` Scale (#86). It is served (GET, PUT, PATCH) for Deployments, ReplicaSets and StatefulSets, and for custom resources whose CRD version declares `subresources.scale` (by its paths). Discovery advertised `deployments/scale` with no route, so `kubectl scale` and `oc scale` failed.
  - A write changes only the replicas: conditional on the Scale's `resourceVersion` when given (409 when stale), 422 for a negative count, admitted as an update of the object.
  - Discovery now also lists `replicasets/scale`, `statefulsets/scale`, and a CRD's `…/scale` and `…/status`.
  - A protobuf body on `…/scale` is decoded as a Scale.
- **test:** scale units (Scale view, CRD paths, selector string, patch and validation, protobuf path). New `test/e2e/scale.sh` (suite `rigs`) driving `kubectl scale`.
- **fix:** The scheduler honours `spec.schedulingGates` (#87), as upstream does. A Pod with a non-empty list is not placed: it reads `PodScheduled=False/SchedulingGated` ("Scheduling is blocked due to non-empty scheduling gates", written when it changes, no `FailedScheduling` Event). It is placed once the last gate is removed (the update queues it). The apiserver refuses an update, PUT or PATCH, that adds a gate: 422 `spec.schedulingGates: Forbidden: only deletion is allowed, but found new scheduling gate '…'`. Gated Pods are scheduled at once no more, which #8's multi-arch placement and Kueue rely on.
- **test:** units for gate detection and the add-is-refused rule. New `test/e2e/scheduling-gates.sh` (suite `rigs`).
- **feat:** `metrics.k8s.io/v1beta1` is served by the apiserver from each node's cadvisor (#89; owner's decision: the metrics come from cadvisor).
  - NodeMetrics and PodMetrics (list, get, label selectors; `kubectl top`) read `/api/v1.3/subcontainers/` at each node's InternalIP. New flags: `--cadvisor-scheme`, `--cadvisor-port` (default 9096), `--cadvisor-ca-file`, `--cadvisor-token-file`. Answers are cached 10 s per node.
  - A node's usage is its root cgroup's: CPU rate over the last two samples, memory working set.
  - A pod's usage is the sum of its containers, found by upstream's `io.kubernetes.pod.namespace` / `io.kubernetes.pod.name` / `io.kubernetes.container.name` cgroup labels. stormpump's containers carry none until cadvisor#3, so on stormcos `top node` works and pods have no metrics yet.
  - The group is built in. `view` (and so `edit`/`admin`) reads pod metrics.
- **feat:** The HorizontalPodAutoscaler scales (#89), replacing this morning's inert controller. It runs upstream's replica calculator on `Resource` metrics (cpu/memory, `Utilization` or `AverageValue`; cpu 80 % when none are listed), within the 0.1 tolerance. Missing pods count against the direction of change and unready pods count as 0 for a cpu scale-up. The highest metric wins.
  - `spec.behavior` is honoured, or upstream's default: up by max(100 %, 4 pods) per 15 s; down by 100 % per 15 s after 300 s of stabilisation. Then min/max, and the target's `spec.replicas` is written.
  - Status: `currentMetrics`, `AbleToScale`, `ScalingActive`, `ScalingLimited`. With no pod metrics nothing is changed (`ScalingActive=False/FailedGetResourceMetric`).
  - It re-evaluates every 15 s and reads Pods from its own feed. `Pods`/`Object`/`External`/`ContainerResource` metrics are not evaluated.
- **test:** units for the cadvisor summary (node, pods, sandbox, unlabelled cgroups, one-sample), node address, the replica calculator (ratio, tolerance, missing and unready pods, AverageValue, errors), stabilisation, rate limits, min/max, behavior overrides and quantities. New `test/e2e/hpa-metrics.sh` (suite `rigs`) with a stub cadvisor.
- **fix:** Metrics (#90).
  - Every histogram has `_bucket` series: upstream's buckets for `apiserver_request_duration_seconds` and `etcd_request_duration_seconds` (0.005 s … 60 s), upstream's exponential ones for `scheduler_e2e_scheduling_duration_seconds`, and client_golang's defaults for the rest. They were all rendered as summaries, so `histogram_quantile(…_bucket)` returned nothing.
  - `controller_reconcile_duration_seconds` and `controller_reconcile_errors_total` are recorded for every object reconcile (`owned::run`); nothing called them.
  - `process_cpu_seconds_total` is typed `counter`.
  - The controller manager's `leader_election_master_status` is 0 on a standby from the start.
  - `apiserver_storage_objects` comes only from resource-wide caches, so a namespace's cache no longer overwrites the total.
- **BREAKING:** `/metrics` needs authorization (#90).
  - The apiserver's `/metrics` is now inside authentication and RBAC: `get` on the non-resource URL `/metrics`. Bootstrap adds upstream's `system:monitoring` ClusterRole and binding (group `system:monitoring`); cluster-admin and `system:masters` are allowed as before.
  - kube-controller-manager and kube-scheduler answer `/metrics` on 10257/10259 only for a bearer token the apiserver's TokenReview accepts and SubjectAccessReview allows, as upstream delegates. `/healthz`, `/readyz` and `/livez` stay open (`--authorization-always-allow-paths`). Their roles gain `create` on tokenreviews and subjectaccessreviews.
  - New `--tls-cert-file`/`--tls-private-key-file` make that port HTTPS-only, renewal followed; without them it stays plain HTTP.
  - A scraper without a token (stormcos's ironprom jobs for 10257/10259) gets 401 until it sends one.
- **test:** apimachinery units: bucket rendering (no summaries), always-allowed paths, delegated auth 401/403/200 against a stand-in apiserver. Units for resource-wide prefixes and the roles' reviews. New `test/e2e/metrics-auth.sh` (suite `rigs`). Rigs that scrape `/metrics` send the admin token; `lib.sh` gains `RK_CM_ARGS`/`RK_SCHED_ARGS`.
- **fix:** main compiles again (#230): the ClusterIP candidate filter (#113, fd72fbc) borrowed `count` in a returned closure (E0373); it moves it (566403b).
- **perf:** A Service create is one ClusterIP claim, whatever the number of Services (#113). The allocator walked the range from the bottom, one store create-if-absent per address, until one was free. So a create cost one write per existing Service (1.5 s, growing to 5.4 s at 75), and concurrent creates all raced for the same lowest address and were answered one after another (25 at once: up to 23.7 s). The candidate is now a random free address from the watch cache's view of the claim keys, as upstream's allocator picks. The upper part of the range comes first; the bottom band (`min(max(16, size/16), 256)`, the first 256 of a /12), where fixed addresses like the DNS Service's go, is used only once the rest is full. A lost race or a view trailing another apiserver's claim moves to the next free address. The claim keys stay the durable record; nothing to migrate.
- **test:** allocator unit (every address offered once, upper band first, never network or broadcast, band sizes). New `test/e2e/service-create.sh` (suite `rigs`): 100 sequential and 25 concurrent creates timed, distinct addresses, fixed addresses.
- **fix:** The Gateway API controller acts only on what is its own (#91), as upstream controllers do: GatewayClasses whose `controllerName` is `rustkube.io/gateway-controller`, the Gateways of those classes, and its own entries in an HTTPRoute's `status.parents`. It marked every other controller's class `Accepted=False/UnsupportedController`, wrote status on their Gateways, and replaced HTTPRoutes' whole `parents` list. With Cilium's Gateway API that meant fighting Cilium over its own class. Its Gateways no longer get the invented `status.addresses: 192.168.1.100`, and are `Programmed=False` (`Pending`, "no data plane") instead of `Programmed=True`: nothing listens (#70).
- **test:** gateway units: class ownership, a Gateway's status without an address and not programmed, other controllers' route parents kept.
- **feat:** API aggregation (#83). An APIService with a `service` makes its group/version an aggregated API, served through this apiserver as upstream's kube-aggregator does. `aggregation.rs` was a registry nothing called; it is rewritten and wired.
  - **Table:** every apiserver follows the stored APIServices through the watch cache (about a second).
  - **Availability:** each apiserver checks every APIService's backend every 5 s and writes its `Available` condition when it changes: `Local`, `ServiceNotFound`, `Passed` on a 2xx from `/apis/{group}/{version}`, `FailedDiscoveryCheck` otherwise.
  - **Proxy:** after authentication and RBAC, `/apis/{group}/{version}/…` goes to the Service's ClusterIP. TLS is verified for `<svc>.<ns>.svc` against `caBundle`, presenting the new `--proxy-client-cert-file`/`--proxy-client-key-file` (renewal followed). The caller goes in `X-Remote-User`/`X-Remote-Group`; the client's Authorization, Impersonate-* and X-Remote-* headers are dropped. Responses stream, so watches work. Protobuf passes untranscoded. An unavailable APIService answers 503; upgrades get 501; built-in groups are never proxied.
  - **Discovery:** aggregated groups are listed in `/apis` and `/apis/{group}`.
  - **Front-proxy contract:** `kube-system/extension-apiserver-authentication` publishes the client CA, the new `--requestheader-client-ca-file` and `--requestheader-allowed-names`, and the X-Remote header names. `system:auth-delegator` and `extension-apiserver-authentication-reader` are bootstrapped.
- **test:** aggregation units (APIService parsing, what is claimed, group order and preferred version, availability written only on change, forwarded headers); a unit for the published contract. New `test/e2e/aggregation.sh` (suite `rigs`) with a stub backend.
- **fix:** HorizontalPodAutoscaler is inert until there is a metrics source (#89; owner's decision there). It read no metrics: its "utilization" was the fraction of Ready Pods, and the desired count only rose, so every HPA drove its target to `maxReplicas` and kept it there. It now changes no replica counts. Its status reports the target's count as current and desired, with `AbleToScale=True` (`SucceededGetScale`) and `ScalingActive=False` (`FailedGetResourceMetric`, "no metrics source"), as upstream's does when the resource metrics API answers nothing. A target it cannot read is `AbleToScale=False` (`FailedGetScale`). It no longer watches Pods. A real HPA is the next part of #89.
- **test:** HPA units: an inert status with the target's count and the metric's resource named (cpu by default); a missing target unable to scale, its last scale time kept.
- **fix:** A bearer token the apiserver does not accept is 401, even with `--anonymous-auth true` (#115), as upstream's is. It fell back to `system:anonymous` and got anonymous's 403, so a client could not tell a wrong, expired or revoked token from a valid one without permission (`sc login`, sc#11). Anonymous is now only for requests without credentials: no client certificate and no `Authorization` header, an empty `Bearer ` token, or another scheme. The scheme is matched in any case. Every 401 from authentication is now a `Status` (reason `Unauthorized`), not an empty body.
- **test:** auth units: garbage, wrong static token and lower-case scheme 401 with anonymous on; no header, empty token and Basic stay anonymous; a good token authenticates. New `test/e2e/bad-token.sh` (suite `rigs`); `lib.sh` gains `RK_ANONYMOUS_AUTH`.
- **feat:** The apiserver compacts the datastore (#139), as upstream kube-apiserver does. Nothing compacted fastetcd before (its auto-compaction is off unless a flag sets it), so history grew until its space reclaim cut it at 80% full, and a LIST continue token never expired.
  - Every `--etcd-compaction-interval` (default `5m0s`, `0` off) each apiserver runs upstream's round: a transaction on `compact_rev_key` that writes only if the key's version is the one it last saw. The one winner per interval compacts to the revision it recorded on its previous round, so a snapshot stays readable for one to two intervals. Losers learn the version and retry next interval. A revision fastetcd already compacted past counts as done. `apiserver_storage_compacted_revision` reports the last compaction.
  - A continue token whose snapshot was compacted is a 410 with an "inconsistent" continue token in the Status's `metadata.continue`, which lists the rest from the same key at the current revision (upstream's contract; the conformance chunking spec waits for it).
  - **fix:** A 410 for a compacted revision now has reason `Expired` (upstream's `ResourceExpired`, which client-go's `IsResourceExpired` and reflector relist look for), not `Gone`.
- **test:** compactor units (one winner per interval, compaction to the last win's revision, a token older than two intervals compacted, Go-duration parsing); storage unit for the compacted-continue 410 and its token. New `test/e2e/compaction.sh` (suite `rigs`), which also runs #127's watch-below-compaction check.
- **fix:** kube-controller-manager and kube-scheduler are no longer `cluster-admin` (#176; owner's decision there). Bootstrap now reconciles ClusterRoles `system:kube-controller-manager` and `system:kube-scheduler` (`control_plane_rbac.rs`) at every boot, and points the bindings of those users at them. A binding left on `cluster-admin` by an earlier release is repointed unless annotated `rbac.authorization.kubernetes.io/autoupdate: "false"`.
  - The controller-manager reads, patches, updates and deletes every resource, as its garbage collector and namespace deletion need. It creates only what its controllers create: Pods, Events, ServiceAccounts, ConfigMaps, PVs, Endpoints, ReplicaSets, ControllerRevisions, Jobs, EndpointSlices, Leases, VolumeAttachments, VMIs, VMI migrations and PodMigrations. It approves and signs only kubelet client CSRs. It has no token requests, Secret/Namespace/RBAC creates, `bind`, `escalate` or `impersonate`; its RBAC updates stay under escalation prevention (#98).
  - The scheduler gets the reads placement needs and writes Pods (bind), `pods/status`, PVCs (selected-node), VMI and VMI-migration status, its Lease and Events.
  - `system:nodes` stays `cluster-admin` until a Node authorizer exists (#228).
- **fix:** `pods/exec`, `pods/attach` and `pods/portforward` are authorized as `create` whatever the HTTP method, as upstream does since 1.31. A websocket GET was authorized as `get`, so anyone who could read Pods' subresources could open a shell.
- **test:** `control_plane_rbac` units (what each role may and may not do). `test/e2e/lib.sh` runs the controller-manager and scheduler as their own users (`RK_CONTROL_PLANE_ADMIN=1` for the old behaviour), so every rig that starts them checks the roles.
- **feat:** Custom resources follow their CRD version's structural schema (#121), in the new `schema.rs`.
  - **Defaulting:** `default` fills absent fields (or `null` ones where the field is not `nullable`) at every depth, on create, PUT, PATCH and apply, and on GET and LIST, so a default added to the CRD later shows on objects stored before it.
  - **Pruning:** undeclared fields are removed. `x-kubernetes-preserve-unknown-fields` and `additionalProperties` are honoured; root and `x-kubernetes-embedded-resource` objects keep `apiVersion`/`kind`/`metadata`, with `metadata` pruned to ObjectMeta.
  - **`fieldValidation`:** `Strict` refuses a request with undeclared fields, giving both of upstream's spellings (`strict decoding error: unknown field "x"`, `.x: field not declared in schema`). `Warn`, the default, returns `Warning` headers. Under `Strict`, a repeated key is refused too: `line N: key "x" already set in map` for an apply's YAML, `duplicate field "x"` for a JSON create or PUT.
  - Types, patterns and formats are not validated, and watch events are not defaulted.
- **test:** `schema.rs` units (pruning paths, preserve-unknown, embedded metadata, additionalProperties, defaults on read, duplicate detection). New `test/e2e/cr-schema.sh` (suite `rigs`) with the conformance bodies.
- **fix:** A Secret's `stringData` is folded into `data`, as upstream does (#101). Each entry is base64-encoded into `data`, overwriting a same-named key, and `stringData` is dropped. This happens on create, PUT, PATCH and server-side apply, after mutating webhooks, and for startup manifests. Readers that look only at `data` (`kubectl get -o jsonpath='{.data.x}'`, client-go's `Secret.Data`, the kubelet) see the value. Secrets stored with `stringData` before are folded once at boot, conditional on their revision.
- **test:** builtin-admission unit test: fold, overwrite of a shared key, `stringData` alone, no-op without it.
- **fix:** A strategic merge patch to a Service's `spec.ports` merges entries by port and protocol (#150). Every `ports` list was keyed on `containerPort`, which a ServicePort never has, so a patch to one port appended a duplicate instead of changing it. A `ports` list whose entries carry `containerPort` (a container's) still merges on it; any other is keyed on `port` + `protocol` (default TCP), upstream's `listMapKey`. Upstream's `patchMergeKey` is `port` alone, but that merges DNS's 53/UDP and 53/TCP into one. `$patch: delete` and `$setElementOrder/ports` use the same key.
- **test:** apiserver unit test: one port of a two-port Service patched, DNS's two port-53 entries kept apart, deletion by port + protocol, container ports unchanged.
- **test:** `test/e2e/multi-master.sh` (#149, suite `rigs-night`): three masters on one host. A 3-member fastetcd, three apiservers, and electing controller-managers and schedulers run through the failure matrix: cross-apiserver reads, writes and paging; a watch continued through another apiserver; leaders paused past their lease and killed; an apiserver killed; datastore quorum loss and recovery; a fresh controller-manager rebuilding. `test/e2e/lib.sh` gains `RK_ETCD_MEMBERS` (a Raft cluster on loopback, `start_member i`) and `RK_APISERVERS` (`start_apiserver n`); the single-member, single-apiserver rig is unchanged.
- **feat:** The scheduler records `Scheduled` and `FailedScheduling` Events, as upstream's default-scheduler does (#138). `Scheduled` (Normal, "Successfully assigned ns/pod to node") is written when a bind is acknowledged. `FailedScheduling` (Warning) carries the `0/N nodes are available: …` message and is written exactly when the Pod's `PodScheduled=False` condition is (#194), that is when the reason changes, so a Pod waiting for capacity is one Event per distinct reason, not one per retry. Both name `default-scheduler` as source and reporting component, with a microsecond `eventTime`. `kubectl describe pod` shows why a Pod is Pending; the conformance suite's SchedulerPredicates specs wait for these.
- **test:** scheduler unit test for the Events' shape; `test/e2e/pod-limit.sh` checks one `Scheduled` per bound Pod and one `FailedScheduling`, with the condition's message, for the refused Pod.
- **feat:** `resource.k8s.io/v1` is served (#137; owner: "make sure there added"): DeviceClass and ResourceSlice (cluster-scoped), ResourceClaim (with `/status`) and ResourceClaimTemplate (namespaced). They go through the generic handlers, in discovery and the manifest applier's table, and in protobuf (`resource/v1/generated.proto` vendored from release-1.34). That is what the conformance suite's four `[DRA] CRUD Tests` exercise. Nothing allocates: there is no scheduler plugin, claim-template controller or kubelet plugin API, filed as #225.
- **test:** protobuf round trip for a DeviceClass and a ResourceClaim with an allocation; discovery test lists `resource.k8s.io`. New `test/e2e/dra-crud.sh` (suite `rigs`).
- **perf:** The PV binder works on claims in parallel (#147). Its claim controller ran one worker, so that two claims could not both take one volume. Every claim waited its turn, and each bind is a few writes: turbomode's SQLite profile on pvetest1 (25 Pods, fresh `stormblock` WaitForFirstConsumer claims) saw request→scheduled p50 1.42, p95 2.54, max 2.58 s, against #147's 1 s target. Plain Pods took 0.17 s. Now 8 workers; only a claim choosing among unclaimed volumes takes a lock, and the volume list is read inside it. A volume pre-bound to its claim (everything a provisioner makes) binds without waiting.
- **test:** binder unit test for what counts as a choice. New `test/e2e/wffc-latency.sh` (suite `rigs`): 25 WFFC Pods, create→bound p99 < 1 s.
- **test:** Metadata-only watch frames are checked against what client-go's `PartialObjectMetadata` decode accepts (#180). Two apiserver unit tests render every frame type a metadata-only watch sends and check each against Go's `ObjectMeta` field types: ADDED, MODIFIED, DELETED with its last state, the key-only tombstone, heartbeat and initial-events-end BOOKMARKs, initial ADDED, and ERROR. New `test/e2e/metadata-watch.sh` (suite `rigs`) does the same for live frames: three metadata-only CRD watches with cilium's Accept header (plain with bookmarks, WatchList, and one from below the cache window) while CRDs are created, patched and deleted, plus a 50 s heartbeat wait. No code change: every frame decodes.
- **perf:** LIST and GET with `resourceVersion=0` or `N` are served from the watch cache, as upstream's cacher does (#171; #5's acceptance, lost since the turbomode reads went to the datastore). Without a `resourceVersion` they still read the datastore. `N` uses the default `NotOlderThan` match: the cache answers once it has reached `N` (it waits up to 50 ms, otherwise the datastore). `resourceVersionMatch=Exact` reads the datastore at `N`, and a non-numeric `resourceVersion` is a 400. A namespace's LIST and a GET read the resource-wide cache (key range), so a read opens no datastore watch of its own. A paged LIST from the cache hands out the usual `{revision}:{key}` token, so later pages read the datastore at the same snapshot. This covers built-in and custom resources. An informer relist storm after a restart is now one seed per resource, not one Range per client. New counter `apiserver_watch_cache_reads_total{operation,type}`.
- **test:** watch-cache unit test for namespace pages, single keys and the revision wait; `Read` parsing units. New `test/e2e/cache-reads.sh` (suite `rigs`): cache vs datastore A/B for LIST and GET, `resourceVersion=N` after a write, paging, `Exact`, the 400s, and a relist storm of 50 LISTs + 50 GETs adding no datastore Range.
- **test:** The e2e rigs run as pods on the test machines, not in build slots (#173; owner on #162: "Persistent tests should be pods, and should live on forge"). The test image (`test/Containerfile`, now `fedora-minimal` with bash, python3, curl and openssl) carries two new suites declared in `test/requires.toml`: `rigs` (the functional rigs, 30 min budget) and `rigs-night` (idle windows, latency, failover and reload ticks; 2 h, night only). `/test rigs|rigs-night` runs `test/rigs.sh`, which starts each rig's own fastetcd and control plane inside the pod and prints one JSON line per rig, with logs in `/results`. `test/build.sh` stages the commit's static release binaries, fastetcd and every upstream tool the rigs use (oc, kubectl, CSI hostpath and sidecars, snapshot-controller with its CRDs and RBAC). The tools are copied from their registry.k8s.io images by the new `test/fetch-image-file.py`; the rigs no longer use podman. Versions live in `test/e2e/versions.sh`, shared by the rigs. The rigs' default fastetcd is now v1.12.0, which every recent run used.

### 2026-10-06
- **feat:** Custom resources get `metadata.generation`, as upstream (#198). It is `1` on create; on a write to the main resource (PUT, PATCH, server-side apply) it is the stored value plus one when `spec` changed (CRD version with the status subresource) or anything outside `metadata` changed (without). `/status` writes and metadata-only writes leave it. A client-sent value is ignored, and an object stored without one counts from 1. Controllers can now report `status.observedGeneration` (stormcluster#12). Built-in resources are unchanged. Internally, #128's `StatusField` became `Strategy::{BuiltIn, Custom}`.
- **test:** apiserver unit test for generation. `test/e2e/cr-status.sh` checks generation through create, `/status`, metadata-only and spec writes, with and without the subresource.
- **feat:** The apiserver stamps who created a `storage.storm.io` object (#210), as `openshift.io/requester` does for projects. On create (POST, or server-side apply creating it) it sets `metadata.annotations["storage.storm.io/requester"]` to the authenticated username and `["storage.storm.io/requester-groups"]` to its groups joined by `,`, replacing what the client sent. Every update (PUT, PATCH, apply, `/status`) keeps the stored values, so a client can neither forge nor drop them. It runs in admission after the mutating webhooks. stormdrive's controller uses it to SubjectAccessReview a `DriveOperation`'s requester before touching a drive (stormdrive#45).
- **test:** `requester.rs` unit tests. New `test/e2e/requester.sh`: creates and every update path, cluster and namespaced kinds, another group left alone.
- **fix:** A VirtualMachine whose start the kubelet is retrying no longer reads `Starting` forever (#209). Under `Always`, `RerunOnFailure` and `running: true`, rustkube-node#76 retries a failed start on the node. The VMI stays `Pending` with `reason: FailedStart` and the attempt and error in its message, and is never `Failed`. #104's VM status reacted only to `Failed`, so `oc get vm` said `Starting` and `oc describe vm` named nothing. Such a VMI now makes the VM read `CrashLoopBackOff`, with a `Failure` condition carrying the VMI's reason and message, updated each attempt. The VMI is not replaced and `startFailure` is not counted, because the retry is the kubelet's. Running clears it.
- **test:** virtualmachine unit test for the FailedStart shape. `test/e2e/vm-runstrategy.sh` plays the kubelet's retries: CrashLoopBackOff, the attempt's message, no `startFailure`, the VMI kept, and Running clearing it.
- **fix:** A custom resource whose CRD version enables `subresources.status` keeps its status out of main-resource writes (#128), as upstream's custom-resource strategy does. Create through the main resource (POST, or server-side apply creating the object) drops the body's status. PUT, merge/JSON patch and server-side apply through it keep the stored status. A spec writer can no longer replace what a controller reported through `/status`. CRDs without the subresource keep whole-object semantics. The registry records the subresource per served version (apiextensions v1), or for every version when it is on the spec (v1beta1). Built-in resources are unchanged.
- **test:** apiserver units: main PUT/merge/JSON/apply keep status, apply-create drops it, `Writable` objects unchanged, the subresource read per version. New `test/e2e/cr-status.sh` runs the flowsdn audit's C12 cases over HTTP.
- **fix:** Renewed client certificates and client CAs take effect without a restart (#105). kube-controller-manager and kube-scheduler used to build their apiserver client once with `Identity::from_pem` over the startup bytes. A stormcert renewal was ignored, and a process that ran past the old certificate's expiry got 401 on every call. The apiserver read `--client-ca-file` once. Now `--client-certificate`/`--client-key` are followed every 30 s, by content. The client's rustls config presents the current pair at each new handshake, and a pair whose key is not its certificate's is refused at startup and kept out on a reload, as #93 does for the serving pair. The apiserver follows `--client-ca-file` the same way: each new connection is accepted with the current bundle, and a bundle that does not parse or is empty is kept out. One shared module, `apimachinery::tls_reload`, now also backs the serving-certificate reload. The `client-ca` expiry metric is refreshed on reload.
- **test:** `tls_reload` units: key match per key type, the reload sequence, client configs, the client resolver handing out a replaced pair. An apiserver unit runs real handshakes through a client-CA rollover (A, A+B, B). New `test/e2e/client-cert-reload.sh`: controller-manager and scheduler on x509 client certificates through a CA rollover, a key-before-certificate renewal and an apiserver restart.
- **docs:** #205 decided by the owner: node Pod capacity becomes configurable in the kubelet (rustkube-node#165) and stormcos sets 250 (stormcos#329). stormcos_qa reports slot waits apart from scheduling (stormcos_qa#49). No rustkube code change. The scheduler already honours whatever `allocatable.pods` the node reports (#194).
- **fix:** RBAC escalation prevention (#98). Anyone who could write RoleBindings could bind any role — every project admin could bind `cluster-admin` in their project, and anyone allowed `create clusterrolebindings` could make themselves cluster-admin. Now, as upstream: a Role/ClusterRole write needs `escalate` on it or every rule it grants already held (a ClusterRole with `aggregationRule` needs `escalate`); a RoleBinding/ClusterRoleBinding write needs `bind` on the referenced role or every rule of that role held in the binding's scope. Refused writes are 403 `attempting to grant RBAC permissions not currently held` with the missing rules. `system:masters` bypasses; updates touching only ownerReferences/finalizers are not checked. Runs in `admission::admit` after mutating webhooks, so POST, PUT, PATCH and server-side apply are all covered.
- **test:** `escalation.rs` units (wildcards, verbs/groups, subresources incl. `*/status` and `pods/*`, resourceNames, nonResourceURLs, admin ⊇ edit ⊇ view); `test/e2e/projects.sh` escalation section (project admin binding cluster-admin, repointing a binding, an over-wide Role; cluster-scope `bind` and `escalate` verbs).
- **feat:** Admission webhooks are called (#82). `admission.rs` was a webhook client that no handler called, so a stored `ValidatingWebhookConfiguration` refused nothing and a `MutatingWebhookConfiguration` mutated nothing. Now every write the request names (create, PUT, PATCH, `/status`, delete, each object of a deletecollection, server-side apply's upsert, `pods/eviction`) runs the mutating webhooks in configuration order and then the validating webhooks in parallel. Webhooks get the requesting user and the request's attributes, and configurations are read from the watch cache. Honoured: `rules` with subresources and scope, `namespaceSelector`, `objectSelector`, `failurePolicy`, `timeoutSeconds`, `sideEffects` against dry-run, `reinvocationPolicy: IfNeeded`, JSONPatch, and warnings as `Warning` headers. A webhook is reached by URL, or by Service through its ClusterIP with `caBundle` verification for `<svc>.<ns>.svc`. Refusals and call failures read as upstream's. `admissionregistration.k8s.io` objects are exempt. CEL `matchConditions` are not evaluated. New `test/e2e/admission-webhook.sh`.
- **docs:** #205 investigated: the ~60 s wait for the last ~12 Pods of a 100-Pod burst on pvetest1 is the node's 110-Pod limit (about 23 slots already in use) while the first `sleep 60` Pods run, not a scheduler requeue. No code change; node Pod capacity versus QA burst size is waiting on an owner decision.
- **fix:** The apiserver refuses a serving key that does not match its certificate (#93). The 30 s reload of `--tls-cert-file`/`--tls-private-key-file` applied any pair that parsed, so a renewer caught between writing the key and the certificate, or one that wrote only the key, made every TLS handshake fail. The key's public key is now compared with the certificate's (`CertifiedKey::keys_match`) at startup and on every reload; a mismatched pair is logged once per change and the running pair keeps serving. At startup a mismatch is an error instead of an apiserver that fails every handshake.
- **fix:** `deploy/renew-certs.sh` no longer installs a key without its certificate (#93). Its renew functions run under `||`, where bash ignores `set -e`, so a failed `openssl x509 -req` fell through to the moves: the new key replaced the old, the certificate was emptied, and the run reported success. Every step is now checked, the new pair is compared by public key before either file is moved, and a failure removes the new files and leaves the old pair as reported.
- **test:** Three apiserver units (#93): matching ECDSA P-256/P-384 and Ed25519 pairs accepted; another key, or another key type, refused at load and at startup; the reload tick through key-then-cert, a key-only renewal, garbage and a missing file, keeping the old pair until a matching one is on disk.
- **test:** `test/e2e/serving-cert.sh` (#93): `renew-certs.sh` and the reload against a real apiserver with openssl RSA keys. 15/15 on dev at 70fad5e (fastetcd v1.12.0); with the pre-fix `tls.rs` it fails 4 (handshake fails on a key-only renewal, no refusal logged, apiserver starts on a mismatched pair). Workspace at df35db7: 500 passed, 4 ignored.
- **fix:** The reflector's own WATCH deadline is a routine end, not an outage (#207). It asks for `timeoutSeconds=300` and bounded the whole stream with a 330 s client timeout; because the apiserver ignores `timeoutSeconds` (#165), that timeout ended every watch, and it was handled as a transport failure: a `reflector WATCH reconnecting` warning, every informer briefly unsynchronized (the GC fails closed), `rustkube_watch_reconnects_total` +1 with backoff, and a recovery wake on resume — in kube-controller-manager and kube-scheduler, per watch every ~5.5 min. An open stream reaching the deadline now resumes from its last revision at once, synchronized and silent; a watch that does not open by the deadline is still an outage.
- **test:** `test/e2e/watch-deadline.sh` (#207): an idle controller-manager and scheduler for 400 s — watches resumed, no reconnect warning, no LIST, reconnect counter unchanged. 5/5 on dev at f0fb56a (fastetcd v1.12.0: 59 watches resumed); the pre-fix reflector fails it (51 controller-manager + 8 scheduler warnings, 73 LISTs). Two reflector unit tests with a 200 ms deadline: a server that never closes is resumed without `Unavailable` or a LIST; one that never answers is `Unavailable`.

### 2026-10-05
- **feat:** VMI launcher Pods (#203; owner's choice B on rustkube-node#88). A new controller makes KubeVirt's `virt-launcher-<vmi>-<5>` Pod for each VMI on the pod network (a `pod: {}` network on an interface not put on a host bridge by `storm.io/bridge`), once the VMI has `status.nodeName`: the VMI's labels plus `kubevirt.io: virt-launcher`, `kubevirt.io/created-by`, `vm.kubevirt.io/name`; owned by the VMI; `spec.nodeName` set; one placeholder `compute` container, no requests. The kubelet adopts it (CNI identity for Cilium, status, deletion), so Services select the VM and NetworkPolicy applies to it. A live migration's target gets its own Pod (`kubevirt.io/migrationJobUID`); the source's is deleted when the VMI moves, the target's when the migration fails. The launcher takes its node's pod slot (#194: VMIs themselves still take none).
- **test:** `test/e2e/vmi-launcher.sh` (#203): 24/24 on dev at 944b89f with fastetcd v1.12.0 and stand-in kubelets — Pod shape, `storm.io/bridge` exemption, one per VM, Service endpoint from the kubelet's status, replacement, migration target/source/failed hand-off, stop.
- **feat:** VirtualMachineInstanceMigration, the control-plane half of VMI live migration (#184; the node half is rustkube-node#40). A new controller drives `kubevirt.io/v1` migrations through the VMI's `status.migrationState`, upstream KubeVirt's contract: it claims a `Running` VMI (`migrationUid`, `sourceNode`, `mode`), one migration per VMI at a time; the scheduler writes `targetNode`; the target kubelet writes `targetNodeAddress`; the source kubelet writes `startTimestamp`, then `completed` or `failed`. Phases `Pending → Scheduling → Scheduled → PreparingTarget → TargetReady → Running → Succeeded | Failed` follow, with `phaseTransitionTimestamps` and a mirrored `migrationState`; success moves the VMI's `status.nodeName`. Timeouts: 5 min unscheduled, 15 min before sending. Deleting an unfinished migration aborts it (finalizer `kubevirt.io/migrationJobFinalize`). The CRD ships with stormcos's KubeVirt manifest (stormcos#288).
- **feat:** The scheduler places a migrating VMI's target with the filters and scores a VMI placement gets, excluding the source node. The target is charged on its node from when it is chosen until the migration fails, or succeeds and the VMI has been moved there. When no node fits, the migration gets condition `TargetScheduled=False` with each node's reason, and `True` once a node is found.
- **feat:** `PUT subresources.kubevirt.io/v1 …/virtualmachines/{name}/migrate` (`virtctl migrate`) and `…/virtualmachineinstances/{name}/migrate` create a VirtualMachineInstanceMigration, and both are advertised in discovery. The response is 404 while the CRD is not installed, and 409 for an instance that is not `Running` or is already migrating. `dryRun` is honoured. `addedNodeSelector` is refused, because the scheduler would not honour it.
- **test:** `test/e2e/vmi-migration.sh` (#184): 31/31 on dev with fastetcd v1.12.0, with stand-in kubelets. It covers success, target capacity held, source failure, abort by delete, an unschedulable target, and a missing VMI.
- **feat:** Pod-bound ServiceAccount tokens, as upstream and OpenShift (#182). TokenRequest honours `spec.audiences` (default: the new `--api-audiences`, itself defaulting to `--service-account-issuer`, `https://kubernetes.default.svc`), `spec.expirationSeconds` (600 s – 2^32 s; 422 outside) and `spec.boundObjectRef` (Pod, Secret or Node; 404 if missing, 409 on a uid mismatch, 400 for a Pod of another ServiceAccount or another kind). Tokens carry upstream's claims: `iss`, `aud`, `nbf`, `jti` and `kubernetes.io: {namespace, serviceaccount, pod|secret|node, node}`. A pod-bound 3607 s request for the API audiences gets a year with `warnafter` (`--service-account-extend-token-expiration`, default true); the response's `expirationTimestamp` stays at 3607 s. A request without `expirationSeconds` still gets 24 h (upstream: 1 h), because today's kubelet never refreshes (rustkube-node#122).
- **feat:** Authentication and TokenReview check a JWT's audience (`aud`, when present, must meet the API audiences, or TokenReview's `spec.audiences`) and issuer (`iss`, when present, must be ours), and a bound token's binding: its ServiceAccount and Pod/Secret/Node must still exist with the uids it was issued for; a pod deleted more than 60 s ago, or recreated under the same name, no longer authenticates. Bound objects are read from the watch cache, a refusal confirmed from the datastore. TokenReview reports `status.user.uid`, `status.user.extra` (`authentication.kubernetes.io/pod-name`, `pod-uid`, `node-name`, `node-uid`, `credential-id`) and the matched `status.audiences`. Tokens without `aud`/`iss` (stormcert's node-admin token, `gen-node-token.sh`) authenticate as before. **Mixed versions:** an older apiserver refuses tokens that carry `aud`, so a TokenRequest token minted by a new replica fails on an old one until all are upgraded.
- **test:** `test/e2e/bound-token.sh` (#182): 24/24 on dev with fastetcd v1.12.0.

### 2026-10-03
- **test:** `test/e2e/token-auth.sh` (#188): 13/13 on dev at 3aed8c3 — the stormpump#78 line written after boot is accepted, writes, reviews as system:admin/system:masters; rotation, malformed rewrite and removal behave as documented; the token is never logged. `RK_APISERVER_ARGS` in lib.sh adds apiserver flags.
- **feat:** `--token-auth-file` (#188): static bearer tokens in kube-apiserver's format, `token,user,uid[,"group1,group2"]`. This is how install-config's `apiToken` authenticates `sc` and the console: stormpump#78 writes it as `system:admin` in `system:masters`. Tokens are compared in constant time, before the ServiceAccount JWT path, and TokenReview answers them. Unlike upstream, the file is followed: it is re-read every 5 s, so it may appear after boot, change, or be removed (revoking its tokens). A malformed rewrite is logged and the last good set kept.
- **docs:** #194 verified on dev at f1c902b (pod-limit 10/10, workspace 448 passed, scheduler rigs pass) and built as golden-rustkube-71422ae4df20 (stormcos#164).
- **fix:** The scheduler holds a node to its `allocatable.pods` (#194). It counted CPU and memory per node but never Pods, and a Pod with no requests skipped resource fit, so on pvetest1 1,000 BestEffort Pods were bound to a 110-pod node. Non-terminal Pods, bound or with a bind in flight, are now counted per node, and a Pod is refused "Too many pods" at the limit. `Succeeded`/`Failed` Pods free their slot; VMIs take none (rustkube-node runs no virt-launcher Pod).
- **feat:** A Pod no node will take gets `PodScheduled=False`, reason `Unschedulable`, with upstream's message shape (`0/1 nodes are available: 1 Too many pods.`), written only when it changes (#194). `scheduler_schedule_attempts_total{result="unschedulable"}` now counts such Pods. Resource-fit reasons are upstream's `Insufficient cpu`/`Insufficient memory` without the amounts, so the message does not change with every bind.
- **test:** `test/e2e/pod-limit.sh` (#194): 3 Pods on a 2-pod node, one held back until another finishes; a burst of 30 onto a 5-pod node binds exactly 5.
- **docs:** #190 verified on dev and shipped as golden-rustkube-c058e790b5a4 (stormcos#164). The kubelet's `scheduled` phase uses `storm.io/scheduled-at` once rustkube-node#135 lands; the pvetest1 acceptance waits for the release.
- **perf:** The apiserver sets `TCP_NODELAY` on every accepted connection, TLS and `--insecure` alike, as Go's servers do (#190). Without it, a watch that sent two events in quick succession held the second one until the client's delayed ACK, which is 40 ms on Linux. A burst of 20 pods showed 40–45 ms watch stalls; they are gone.
- **perf:** Scheduler bind writes no longer serialize placement (#190). Placement is still one Pod at a time, and each choice reserves its capacity before the write. The scheduler now goes on to the next Pod while up to 16 binds are in flight. Each bind holds its queue entry until its write answers, and the binds end with the leadership term. A failed bind backs off as before, and is now counted as `scheduler_schedule_attempts_total{result="error"}`.
- **feat:** A bound Pod carries `storm.io/scheduled-at`, the bind time as RFC3339 to the microsecond (#190). `PodScheduled.lastTransitionTime` is a whole-second metav1.Time, as upstream's is. A kubelet timing a subsecond start from that field was measuring the truncation, up to 999 ms: on pvetest1 the "156→393 ms, growing" `scheduled` phase was that truncation drifting as pods were created ~4.0x s apart. `scheduler_e2e_scheduling_duration_seconds{result="scheduled"}` is now emitted (first seen pending → bind acknowledged).
- **test:** `test/e2e/schedule-latency.sh` (#190): one Node; five pods 4 s apart, a burst of 20, then ten 1 s apart. It bounds ADDED→bound p50 < 20 ms, bounds the scheduler's own share (ADDED → `storm.io/scheduled-at`) at p99 < 10 ms, requires no growth, and requires the annotation to fall between the create and the watch event. It prints each pod's split (create POST, scheduler, bind write → seen) and the slowest pod's. End-to-end p99 is bounded only with `RK_SCHED_P99_MS`.

### 2026-10-02
- **docs:** #189 investigated on server3: after the reboot the DaemonSet controller recreated the cilium pod 32 times; the kubelet failed each one because the pod's own emptyDir/projected directories were missing on the host (rustkube-node#129). The "desired 1, current 0, no pod" state is upstream's per-node failed-pod backoff (1 s → 15 min) between those attempts. No rustkube code change.
- **fix:** Stored CRDs were not served after an apiserver restart when the boot read of them failed: the one LIST at boot swallowed its error, nothing read CRDs again, and `/readyz` said ok — every custom resource 404'd (Cilium's included, so no pod networking after a reboot; #185). The boot read now pages and retries; the CRD registry follows the CRD prefix through the watch cache (so CRDs created or deleted through another apiserver are served/unserved here too); a manifest-reconciled CRD re-registers; and `/readyz` is 503 until stored CRDs are registered.
- **test:** `test/e2e/crd-restart.sh` (#185): CRDs and CRs served after an apiserver restart, after a reboot with the datastore up 15 s after the apiserver, and across two apiservers on one store.
- **docs:** Docs refreshed from the code for everything since 2026-09-25. No CLI, port or served-API change since the 09-29 audit. README, event-driven-design and test/README now describe RBAC authorizing from the watch cache (#177), with GET and LIST still reading the datastore (#171). They also add the `deadlines.sh`/`get-latency.sh` rigs, VirtualMachine's idle KubeVirt retries (#172), unbound TokenRequest tokens (#182) and the cluster-admin bootstrap bindings (#176). Stale cross-repo references are corrected (#174, #175): fastetcd#50 is fixed in v1.6.1; fastetcd has clients besides the apiserver; stormblock-csi's class is `stormblock-csi`; snapshot install is stormcos#170; stormblock#111 is answered; stormcos_qa#25 is pending; #140 is answered "Goldens"; persistent tests are #173. "How it ships" was re-checked against stormcos bb347bf4: stage mode compiles the stormd goldens from a rustkube checkout, and no release mounts the component golden yet (stormcos#62). The audit addendum is in docs/changes-since-2026-09-18.md.

### 2026-10-01
- **docs:** #177 verified against fastetcd v1.9.0 (fastetcd#71 fix): `get-latency.sh` 0 failed; ServiceAccount GET p99 under Lease-renewal load 998 ms → 68 ms. Live check on server1 waits for the release of both goldens.
- **perf:** RBAC authorizes from the watch cache instead of the datastore (#177). Every request not from `system:masters` used to LIST every ClusterRoleBinding and GET each matching role: four linearizable fastetcd reads to serve one GET. On a busy node a Lease GET took 1–4 s, so cilium-operator lost its leader election and cilium never became ready. Bindings and roles are now parsed once per change from the watch cache's snapshots. A memory deny re-checks the datastore, so grants are immediate.
- **test:** `test/e2e/get-latency.sh`: GET vs LIST p50/p99 for an RBAC-authorized ServiceAccount and for system:masters, idle and under 40-client Lease-renewal load; datastore calls per request; grant/revocation timing; metadata-only CRD watch decoding. `RK_RELEASE=1` builds the rig's binaries as release.

### 2026-09-29
- **fix:** An idle control plane polled the API: every watch's 45 s heartbeat BOOKMARK reached subscribers as an empty notification, and the garbage collector and namespace controller re-discovered the API and restarted all their workers on each one (100+ requests per window on a rig); the scheduler re-queued every pending Pod. Feeds now deliver nothing for a heartbeat or revision-only echo, and a routine watch reconnect is no longer a reset that requeued every object (#144).
- **fix:** A ReplicaSet never replaced a Failed Pod: it keeps the newest Failed Pod for post-mortem, counted it as a new failure on every pass, and so pushed its recreation backoff out on every wake. Each failed Pod now counts once; a cleared backoff has no window (#144).
- **test:** `test/e2e/deadlines.sh` (#144): CronJob start, Job `activeDeadlineSeconds`, Event TTL, node Lease grace and ReplicaSet recreation backoff each fire just after their deadline; GC deletes a dependent of a proven-absent owner and keeps one whose owner kind is unserved; an idle control plane makes no API requests for a minute. Unit test for callbacks on heartbeats, echoes and reconnects.
- **test:** Turbomode runtime integration tests (#143, `apimachinery::turbomode_tests`): the real reflector, shared indexed feeds and reactive workers over HTTP against a scripted API server — one shared LIST+WATCH per collection with late-subscriber seeding, semantic-change filtering, watch outage (unsynchronized, never empty; resume from revision without LIST), in-stream 410 and malformed-frame relists with gap deltas, LIST and EOF backoff, cancellation by the last subscriber/worker, and exactly one extra pass for events during a pass. 20/20 repeats; five mutations each caught.
- **test:** Watch-cache revision waiters (#148): scripted-store tests on a paused clock prove the pump, the stall re-seed and teardown each wake a waiting LIST before its 50 ms budget, the store fallback at the budget, cancelled waiters leave later ones unaffected, and a 2000-round multi-thread stress loses no wakeup. The wait budget is a parameter and the stall clock is tokio's, so tests can drive it; no behaviour change.
- **fix:** Scheduler and controller-manager leadership no longer ends on one failed or slow Lease renewal: attempts retry every 2 s and the term lasts until 10 s after the start of the last successful attempt (upstream renewDeadline), each attempt bounded by the time left (`apimachinery::lease::hold`, #145).
- **fix:** Scheduler reserves capacity only just before the bind write. A Pod whose claim was missing, or whose selected-node patch failed, kept a reservation that pinned it to its first choice, so it could never bind to the node its PersistentVolume required (#145).
- **test:** `test/e2e/scheduler-failover.sh`: leader pause/takeover, stale-leader resume, standby kill, no overcommit, claim/volume wakeups (#145).
- **docs:** Record #146 dev acceptance against fastetcd v1.6.1: 418 workspace tests, 174 consistent complete/paginated snapshots with exact WATCH suffixes, selector/safety/CSI/DaemonSet/VM checks and twenty short repetitions. Preserve undiagnosed #153/#154/#166 incidents and #165 timeout limitation; live #147/#149 remain open, no golden or release requested.
- **test:** Sample distinct early, middle and late LIST revisions for exact WATCH replay, preventing duplicate empty snapshots from weakening the handoff check.
- **test:** Choose disposable rig listener ports immediately before startup and outside the host ephemeral range; avoid the compilation-time reservation gap and outbound connection collisions (#166). Silence detached-checkout advice in source pin logs.
- **test:** Wait for DaemonSet status to count newly placed Pods before asserting heartbeat-only writes leave its revision unchanged; preserve before/after objects on failure (#164).
- **test:** End LIST/WATCH replay observation at the client deadline when server-side timeoutSeconds is ignored; still fail missing, unexpected or duplicate events. Record the initial probe timeout.
- **test:** Check paginated snapshots for stable revisions and duplicate-free membership, then verify WATCH replay delivers exactly the writes after sampled LIST revisions (#146).
- **test:** Pin disposable API rigs to fastetcd v1.6.1 and report its commit; allow explicit source-ref comparison for snapshot regression. Baseline #146 unit/doc tests pass (409, four ignored).
- **docs:** Resume #146 on main after fastetcd v1.6.1; record snapshot and controller acceptance gates and intermittent-failure investigation.
- **chore:** Merge turbomode into main at 908d078 (#163). Full locked workspace builds/tests on both branch and merge commit passed: 418 tests, four datastore-dependent tests ignored, doc tests passed. Runtime/cache acceptance remains on existing issues; no golden requested.
- **docs:** Update main integration status under #163; retain datastore snapshot, latency and multi-master acceptance gaps and the explicit no-golden instruction.
- **docs:** Record owner-authorized #163 merge plan and whole-workspace verification gates; retain pending acceptance and no-golden scope.
- **docs:** Record audit verification: 41 CLI flags covered, 26 relative links valid; remote sc-build at 635855d passed 409 tests with four datastore-dependent tests ignored. Close documentation corrections #112/#117.

- **docs:** Clarify the historical oc diagnostic template and current storage work-plan scope during final review.

- **docs:** Refresh README, docs and project context from source/history since September 18: CLI defaults and boolean syntax, API gaps, informer/metrics behavior, conformance and test-container evidence, current stormcos client-certificate wiring, and private-volume golden delivery. Preserve built-in stormblock PVC ownership; correct registry and management API claims (#112/#117). Track legacy release packaging and Terragrunt installation promises in #156/#157; retain disabled workflow removal in #114.

- **docs:** Start a source-backed documentation audit of changes since September 18, including configuration, APIs, ports and delivery.

- **docs:** Record reproduced datastore snapshot inconsistency (165/255
  LISTs), hand off fastetcd#50 and block #146 acceptance pending its fix.
  Retain #153/#154 failures despite successful fresh repetitions.
- **test:** Add a concurrent LIST/snapshot-revision regression without
  controllers to isolate a datastore consistency race from indexed workers.
- **test:** Include datastore logs and request/store counters in API-rig
  failure reports; retain PDB-specific diagnostics despite startup log volume.
- **docs:** Retain final-validation failures #153/#154 alongside successful
  reruns; closure remains pending the intermittent-failure investigation.
- **test:** Preserve object observations on selector-test failure and expose
  PDB candidate counts at debug level to diagnose a startup convergence race.
- **chore:** Format migrated Rust modules with rustfmt on the build box.
- **docs:** Refresh controller/scheduler behavior, handoff checkpoints and
  verification evidence; separate completed dev checks from #147/#149 live
  acceptance. Keep turbomode unreleased under the no-golden instruction.
- **fix:** Retain backed-off detach cleanup when a removed PV still has users;
  guard PVC class/provisioner patches. Keep ordinary FIFO dequeue constant-time
  and test priority ties plus dirty-key requeueing.
- **fix:** Relist before reading a delayed write whose watch history expired;
  bounded history must never rewind or resurrect an object. Fence claim
  binding and migration source deletion with observed UID/revision.
- **test:** Verify with a fake HTTP feed that unavailable dependencies prevent
  any object reconciliation, and recovery immediately makes the key runnable.
- **test:** Add real API/store checks for all GC propagation modes, per-event
  expiry, finalizer-held namespace teardown, burst scheduling without CPU
  overcommit, and capacity-release wakeups. Requeue after resolving an old
  create expectation so already-observed recovery cannot strand a replica.
- **fix:** Retain ambiguous controller create expectations by owner/collection.
  Resolve or retry the same named object before another generated child;
  retire expectations on owner deletion. Test a committed POST with a lost
  response to prevent duplicate replicas during cache lag.
- **perf:** Replace scheduler namespace passes with a shared prioritized Pod/VMI
  object queue, indexed storage dependencies, incremental placed accounting
  and retained bind/volume reservations. Failed or lagging observations cannot
  free assumed capacity; CRD discovery gates optional VMI observation.
- **perf:** Index Gateway/HTTPRoute reference workers and per-event retention.
  GC routes changed owners/dependents through shared discovered feeds, refuses
  unsynchronized observations, and confirms destructive absence/finalization
  authoritatively with UID/revision write guards. Gateway remains status-only.
- **perf:** Index namespace provisioning and teardown with separate bounded
  pools and dynamically discovered shared feeds. Rebuild subscriptions on CRD
  changes; verify authoritative emptiness before conditional finalization.
- **perf:** Index PodMigration and HPA workers by named dependencies. Retain
  the existing migration state machine and placeholder HPA behavior while
  avoiding full lists and unchanged status timestamp writes.
- **fix:** Select an available e2e port block and fail when a rig process exits;
  overlapping disposable builds must not connect to another job’s datastore.
- **perf:** Reconcile CSI attachments per PV using claim/Pod/driver/attachment
  indexes; retain attachments when PV absence or Pod release is unproven and
  guard detach with the observed attachment UID and revision.
- **perf:** Index stormblock provisioning/reclaim per claim/volume and node
  lifecycle per Node, with Lease and assigned-Pod routes. Preserve semantic
  expiry/eviction deadlines and use conditional Pod deletion.
- **fix:** Real indexed-worker tests found UID-less bootstrap Endpoints and
  EndpointSlices. Assign/repair identity, preserve it across boot, and merge
  master addresses with CAS; synchronized informers can now accept the feed.
- **perf:** Index PV binding by storage class and claim/volume/Pod references;
  serialize claim selection with acknowledged PV writes and independently
  reconcile volume lifecycle. Only a claim GET 404 proves absence; finalizer
  removal uses observed UID/revision. Add HTTP failure regression coverage.
- **perf:** Move VM, CSR and root CA publishing to per-object workers. VMIs
  are read by owner UID and deleted conditionally; root CA ConfigMap changes
  route directly to their Namespace. CSR approval acknowledges the next work.
- **fix:** Resolve the e2e store executable by its binary name (`fastetcd`),
  not its Cargo package name, and fail immediately if absent.
- **test:** Add real API/store Service/PDB membership, deletion/recreation and
  idle-write regression checks. Keep all e2e build/scratch/store data on the
  private build drive. Limit endpoint orphan cleanup to controlling Services.
- **perf:** Migrate Service/EndpointSlice and PDB to bounded indexed workers;
  route old/new Pod labels via namespace-scoped selector anchors and preserve
  negative/empty selectors. Check all dependency sync barriers, reseed shared
  feeds, guard endpoint cleanup by UID/revision, and skip unchanged writes.
- **docs:** Resume #146 implementation under the master clarification; keep
  live-target selection and live acceptance in #147/#149, not as an
  implementation blocker. Revalidate the pushed five-crate baseline first.
- **docs:** Retry #96 real test-container validation at main@d7bc1f8:
  stormcentral refused before Job creation because the test host API is
  unavailable (stormcentral#63). Remote sc-build at a4dba9c compiled the
  test program and passed all 9 unit tests; live acceptance remains open.
- **docs:** Audit #2 controller-manager parity gaps and the totrust v1.31.4
  acceptance pin; record the missing upstream test environment and correct
  the controller inventory for the turbomode branch. sc-build at 5687d0f
  compiled kube-controller-manager and passed 58 unit tests plus doc tests.
  Correct the earlier #3 baseline uncertainty using the shared pin.
- **docs:** Reconcile #20 with stormcert renewal and stormcos#119; distinguish
  external issuance from rustkube reload gaps and record the pending CA/scope
  decision. sc-build at 6f7e318 passed 3 cert-helper and 197 apiserver tests;
  the CSR filter matched no tests. Rotation acceptance remains unverified.
- **docs:** Record #8 implementation gaps, existing arch-label/filter code,
  gate/webhook prerequisites and the required mixed-architecture test target.
  Remote sc-build at 89f36a8 passed 254 apiserver/scheduler unit tests and
  doc tests; this does not establish image-aware admission acceptance.
- **docs:** Audit #3 scheduler parity gaps and record the unresolved upstream
  version/acceptance-cluster decision before implementation. Remote sc-build
  at 58ea6d2 compiled kube-scheduler and passed 57 scheduler tests; upstream
  acceptance remains unrun.
- **docs:** Document the #66 scale protocol: complete populations, Lease
  heartbeats, CPU/API/datastore curves and Deployment scale latency. Execution
  environment and artifact delivery still need an owner decision. Five-crate
  `sc-build` at f5d3876 passed 400 unit tests (four storage tests ignored);
  these are baseline checks, not scale measurements.
- **docs:** Reconcile #146 work plan with the committed DaemonSet migration,
  record passing five-crate `sc-build` validation at fc67179 (four storage
  integration tests ignored) and the pending owner choice of live test
  target, and correct private-volume build instructions.

- Deployment, ReplicaSet, StatefulSet, Job and CronJob now use bounded
  per-object workers, shared indexed watches, write acknowledgements and
  UID/revision-conditional deletion. Other controller migrations remain open.
- Mutation requests reject expired leadership terms and use request budgets
  bounded by the remaining term. Late renewal cannot revive an expired term.

- Shared revisioned watches, coalescing async work queues, complete paginated
  reads and failure retry; controller/scheduler work wakes on dependency changes.
- Semantic deadline requeues replace controller poll clocks; scheduling no
  longer gates lease renewal. Incomplete GC/namespace observations fail closed.
- Multi-master correctness: datastore snapshot pagination, explicit watch
  expiration/lag errors, unique election identities and conditional placement
  updates. Three-master failure validation remains pending (#149).
- Lease candidates observe renewal changes using local monotonic time,
  avoiding premature takeover caused by master clock offsets.
- Event-driven architecture and C2NR0Q2 release baseline in
  `docs/event-driven-design.md`; #143–#147 track implementation and validation.
  Indexed object workers remain pending; no subsecond performance claim yet.


## [Unreleased]

### 2026-11-19
- **docs:** work plan — #285's last item (the Dell's suites) waits on stormuefi#76, not stormcentral#1407

### 2026-10-06
- **chore:** test-fixture credentials marked `not a secret` (inline, or `.github/secret_scanning.yml` for files that cannot hold a comment) — owner

<!-- New unreleased changes go here -->

## [v0.18.0] — 2026-09-28

### 2026-09-28 (volume expansion, #63)
- **feat(apiserver): PVC resize admission.** A Bound claim's
  `spec.resources.requests.storage` may grow — the start of volume expansion,
  which the driver's external-resizer carries out — if its StorageClass has
  `allowVolumeExpansion: true` (403 otherwise). It may shrink only back to
  `status.capacity` (recovery from a failed expansion). The rest of a claim's
  spec is immutable after creation (422), except a `volumeName` or
  `storageClassName` set where there was none. Any change was stored before
- **fix(persistentvolume):** the binder sets a claim's `status.capacity` as
  it becomes Bound and then leaves it, and no longer replaces the claim's
  whole status. It copied the volume's capacity onto a Bound claim on every
  pass, which claimed space the filesystem did not have yet and wiped the
  resizer's `Resizing`/`FileSystemResizePending` conditions
- **fix(patch): strategic-merge directives.** client-go's
  `CreateTwoWayMergePatch` removes a list element with `$patch: delete`,
  orders lists with `$setElementOrder/…`, removes set members with
  `$deleteFromPrimitiveList/…` and clears maps with `$retainKeys`. None were
  known: a removal was merged *into* the element as a literal `$patch`
  field, and the directive keys were stored as fields, so a client-go
  controller could not remove a condition, container or env var by
  strategic patch, nor a finalizer. All are honoured now, and `finalizers`
  merge as a set, as upstream's `patchStrategy: merge`. Found while chasing
  what turned out to be upstream behaviour: the external-resizer keeps
  `Resizing` beside `FileSystemResizePending` on its recover-expansion path

## [v0.17.0] — 2026-09-28

### 2026-09-28 (volume snapshots, #64)
- **fix(rbac):** a ServiceAccount subject with no `namespace` means the
  binding's own namespace, as upstream reads it; it was taken as `default`.
  Upstream manifests rely on it: the snapshot-controller's leader-election
  RoleBinding in `kube-system` granted it nothing, so it never took its
  Lease and never ran. A ClusterRoleBinding's unqualified ServiceAccount
  matches nothing, as upstream
- **test:** `test/e2e/snapshot-controller.sh` applies external-snapshotter's
  CRDs and runs its real snapshot-controller (from the release image, as its
  own ServiceAccount with upstream RBAC and leader election) against a real
  apiserver, playing the csi-snapshotter sidecar
- **fix(persistentvolume):** a claim bound by hand (`spec.volumeName`) binds
  its volume: the PV gets a `claimRef` with the claim's uid and goes Bound.
  Only the claim said Bound; the volume stayed Available with no claimRef —
  free for another claim — and the snapshot-controller refused the claim as
  "not bound or invalid". A claimRef set by name alone gets its uid; one with
  another claim's uid is Lost
- **fix(protobuf): Go's `json:",inline"` embeds.** In protobuf an embedded
  struct is a field of its own; in JSON its fields sit beside the outer
  struct's. The codec knew neither: encoding dropped them and decoding
  nested them. Over protobuf a PV lost its source (`csi`, `nfs`, …) — the
  snapshot-controller found "no CSI PersistentVolumeSource" — and a pod its
  volumes' sources, its probes' handlers, and the `name` of every
  configMap/secret key ref, `envFrom` and configMap volume; an Ingress rule
  its `http`; a webhook rule its groups and resources. All 14 embeds of the
  served groups are mapped, both ways
- **fix(protobuf):** Validating/MutatingWebhookConfiguration's proto field
  is `Webhooks` under the JSON tag `webhooks` (and admission-policy
  `Expression`/`Name`): over protobuf a webhook configuration lost every
  webhook

### 2026-09-28 (test container, #96)
- **feat(test):** `test/` is rustkube's test container per stormcentral's
  test standard: `/test short|medium|long`, JSON lines, exit 0/1/2, run by
  stormcentral as the `storm-test` ServiceAccount in its own namespace. short:
  the apiserver over TLS with the SA token, an object's round trip with a
  stale-update 409, a watch, the namespace's default ServiceAccount and
  `kube-root-ca.crt`, a ReplicaSet's pod created and bound. medium: SSA,
  JSON/strategic patches, conditional status, DeleteOptions, selectors,
  paging, generateName, WatchList, selector-watch DELETED,
  PartialObjectMetadata, events.k8s.io, GC orphan/foreground, a Deployment
  rolled out, its EndpointSlice, a Job, a DaemonSet. long: API waves with a
  latency, memory and residue trend. Pods run the test image itself
  (`/test idle`). A workspace member outside `default-members`, so root
  builds are unchanged. Replaces rustkube's scripts in stormcos_qa (#35,
  stormcos_qa#25)
- **fix(apiserver):** DeleteOptions in the query (`?dryRun=All`,
  `propagationPolicy`, `gracePeriodSeconds`, `orphanDependents`) are
  honoured, as upstream does without a body. A `?dryRun=All` delete deleted
  the object
- **fix(controller-manager):** Deployment, ReplicaSet, StatefulSet,
  DaemonSet and Job controllers leave an owner that is being deleted alone.
  A ReplicaSet under a foreground delete made new pods as the garbage
  collector removed its old ones

## [v0.16.1] — 2026-09-28

### 2026-09-28 (conformance, #67)
- **test:** `test/conformance/run.sh` fetches `kubectl` of the same release
  as `e2e.test` and hands it to the suite. The conformance VM has none on
  PATH, so the efbea2d run failed every kubectl spec (sig-cli) before it
  reached the apiserver — the drop from 18 to 12 passed in that chunk.
  Each rig downloads under its own temp name: `vm.sh` starts six at once.
- **fix(apiserver):** a PriorityClass's `value` and `preemptionPolicy` are
  immutable (422 on PUT or PATCH), as upstream. They were writable; the
  PriorityClass endpoints conformance spec found it once #85 served the kind.

## [v0.16.0] — 2026-09-28

### 2026-09-28 (VirtualMachine, #104)
- **fix:** The VirtualMachine controller honours `runStrategy` on a finished
  VMI: a `Failed` one is deleted and recreated under `Always`,
  `RerunOnFailure` and `running: true` (a `Succeeded` one under `Always` and
  `running: true`), with 10 s → 5 min backoff kept in `status.startFailure`;
  `Once` and `Manual` leave it. `printableStatus` reads `CrashLoopBackOff`
  while backing off and `Failed` when left failed — never `Starting` — and
  the VMI's `status.message` is on a `Failure` condition next to `Ready`.
  A refused VM status write (409/404 answered as a `Status`) was taken for
  success; it is now logged. Status fields the controller does not own are
  kept.
- **fix:** `runStrategy: Once` starts the VM. It was read as the boolean
  `spec.running`, so a `Once` VM without it never got a VMI (found by
  `test/e2e/vm-runstrategy.sh`).

### 2026-09-27 (conformance, #67)
- **test:** `test/conformance/vm.sh <sha>` runs the whole suite on the
  conformance VM (conform.g8.lo): it fetches the staged binaries, checks them
  against their MANIFEST, checks out the same commit, runs the six chunks side
  by side, and writes per-chunk logs and a SUMMARY to `~/results/<sha>`
- **fix(apiserver): smaller conformance findings.** A new Pod, PVC (#102) or
  PV gets `status.phase: Pending`; every invalid sysctl name is reported in
  one error; CSR `/approval` and `/status` take PATCH; Ingress `/status` is
  routed (it fell through to the CRD catch-all); an Event's `source` field
  selector matches `source.component`.
- **test:** Conformance runs take prebuilt binaries (`RK_BIN`, `RK_FASTETCD` in
  `test/e2e/lib.sh`), so they no longer need a build slot.
  `test/conformance/stage.sh` builds them once per commit and publishes them
  to `/build/assets/conformance/<sha>` with a MANIFEST, for a conformance VM
  that has no toolchain. Four chunks running in build slots had taken dev to
  load 48
- **fix(status): a status write keeps its label and annotation changes and
  never its spec changes.** `/status` PATCH and PUT applied only `status`, so
  an annotation set in the same write was lost; a JSON Patch to `/status`
  could change the spec. Upstream's status strategies allow labels and
  annotations and reset only the spec; so does this now.
- **fix(apiserver): immutable ConfigMaps and Secrets.** With
  `immutable: true`, an update (PUT or PATCH) that changes the data or unsets
  `immutable` is a 422; it was written.
- **feat(apiserver): `storage.k8s.io/v1` VolumeAttributesClass** is served
  and discoverable, over JSON and protobuf (the vendored `storage/v1` proto is
  release-1.36's).
- **fix(admission): validation upstream does and this did not.** ConfigMap
  and Secret data keys must be 1–253 characters of `[-._a-zA-Z0-9]` (an
  empty key was stored), a ConfigMap key may not be in both `data` and
  `binaryData`, and pod sysctl names must be valid and unique — each a 422.
  A pod gets `status.qosClass` (Guaranteed / Burstable / BestEffort) on
  create.
- **fix(controller-manager): Service endpoints.** EndpointSlices carry
  `endpointslice.kubernetes.io/managed-by: endpointslice-controller.k8s.io`,
  and the Service controller deletes the Endpoints and EndpointSlices it made
  as soon as their Service is gone, rather than leaving them to the garbage
  collector's next pass.
- **fix(watch): a watch with no `resourceVersion` (or `"0"`) starts with the
  current state**, each object as an ADDED event, then live changes — as
  upstream. It started from now and said nothing of what existed, so a client
  that created an object and then watched for its ADDED waited forever. Only
  `sendInitialEvents=true` ends the initial events with the
  `initial-events-end` bookmark.
- **fix(security): impersonation.** `Impersonate-User`/`-Group`/`-Uid`
  were ignored, so an impersonated request — `kubectl --as=alice` — ran with
  the impersonator's own rights. The caller must now be allowed `impersonate`
  on what it assumes (403 otherwise), and the request is authorized as that
  identity; groups without a user are a 400.
- **feat(admission): ServiceAccount admission mounts the API credentials.**
  A pod gets upstream's projected `kube-api-access-*` volume (bound token,
  `kube-root-ca.crt`, namespace) mounted read-only at
  `/var/run/secrets/kubernetes.io/serviceaccount` in every container, unless
  it or its ServiceAccount sets `automountServiceAccountToken: false` or a
  container already mounts that path. rustkube-node already materializes
  such a volume, and mounts its own only when none was injected.
- **fix(create): `metadata.generateName` is honoured.** A create with no name
  (or `"name": ""`, which every protobuf create carries) and a
  `generateName` gets the prefix plus five random characters, as upstream.
  The empty name was taken as given: the object was keyed `…/` and the next
  such create was `"" already exists`. events.k8s.io creates used the bare
  prefix as the name.
- **fix(events.k8s.io): protobuf and deletecollection.** `events.k8s.io/v1`
  Events decode and encode over protobuf (the vendored `events/v1` proto), so
  typed client-go clients can write them; DELETE on the collection is served.
- **fix(delete): a delete that leaves the object terminating retries a lost
  write.** Adding `deletionTimestamp` and the propagation finalizer swapped
  against the revision read, so a controller's write in between (the
  deployment controller's status) made `DELETE … propagationPolicy=Orphan` a
  409 `resource version mismatch`. It re-reads and re-applies now, as
  upstream's `GuaranteedUpdate` does; a `resourceVersion` precondition still
  makes a stale delete a 409.
- **fix(list): items carry their `resourceVersion`; paged lists are pinned to
  the first page's revision and say how much is left.** The watch cache's
  snapshot now keeps each object's mod revision, so every LIST item has
  `metadata.resourceVersion` (#111). A continue token is `{revision}:{key}`,
  and each page of one paged LIST reports the first page's revision, with
  `remainingItemCount` when no selector filtered it — the API chunking and
  ResourceQuota lifecycle conformance specs check both. Old bare-key tokens
  still work.
- **fix(protobuf): CRD schemas keep `x-kubernetes-*`, `$ref` and `$schema`.**
  A CRD created or updated over protobuf (cilium-operator, any typed
  apiextensions client) was stored with those JSONSchemaProps fields under
  their proto names (`xKubernetesPreserveUnknownFields`, `ref`, …), which no
  JSON client reads, so a JSON GET showed them unset. Both directions now use
  Kubernetes' names; a CRD stored before this keeps the old keys until its
  next write (they still encode correctly to protobuf).
- **fix(apiserver): PodTemplate, ReplicationController, ResourceQuota and
  LimitRange lists have their real kinds and are in `/api/v1` discovery.**
  They were listed as `podtemplatesList` etc., which client-go refuses, and
  their protobuf bodies decoded against a kind that does not exist (#110 in
  part). They are stored and served; no controller acts on RCs (#125) or
  quotas (#124) yet.
- **feat(apiserver): `deletecollection`.** DELETE on a collection path —
  client-go's `DeleteCollection`, `kubectl delete --all` — deletes every
  object the label and field selectors match, each as a single DELETE would
  (DeleteOptions, finalizers, propagation), for built-ins and custom
  resources; CRDs deleted this way are unregistered. It was a 405 everywhere.
  A namespaced resource's cluster-wide path refuses it (405), as upstream;
  discovery now lists the verb.
- **fix(watch): a selector watch sees an object leave and enter.** A write
  that takes an object out of the watcher's selector is a DELETED to it
  (carrying the new state) and one that brings it in an ADDED, as upstream;
  such a write was dropped or sent as MODIFIED. The watch cache hands a
  MODIFIED event the state it replaced, as it already did for DELETED.
- **fix(create): an empty `metadata.namespace` is the URL's namespace.** A
  protobuf create (every client-go typed client) sends `"namespace": ""`,
  and the object was stored and returned with it empty, so the client's next
  GET went to `/apis/apps/v1/deployments/{name}` and was answered
  `resource "deployments" not found` — every admission-webhook, conversion
  and aggregator spec failed on its server Deployment. A body naming a
  different namespace than the URL is now refused with 400, as upstream.
- **test:** the e2e rig's ports move by `RK_PORT_OFFSET`, so conformance
  chunks run side by side on the build box; `RK_SUITE_TIMEOUT` sets the
  suite timeout and `RK_LOG_GREP` prints matching apiserver and
  controller-manager log lines.

### 2026-09-26 (conformance, #67)
- **feat(controller-manager): the root CA publisher.** Every namespace that is
  not terminating gets the `kube-root-ca.crt` ConfigMap (`ca.crt`), and has it
  put back if changed. The bundle is the new `--root-ca-file`, defaulting to
  `--certificate-authority`. The conformance suite waits for it in every
  namespace it creates, so without it no conformance test could start.
- **fix(selector): an absent field compares as its zero value**, as upstream:
  `spec.unschedulable=false` matches a node that was never cordoned and
  `spec.nodeName=` a pod no one scheduled. Both matched nothing, so the suite
  found no schedulable node.
- **fix(watch-cache): a LIST reflects this apiserver's own recent writes.**
  The snapshot applies a write milliseconds after it commits, so a client that
  created and immediately listed could miss what it created. A LIST now waits
  (up to 2 s) for the snapshot to reach this apiserver's newest write under its
  prefix, and reads the store if it does not. `KvStore::delete` returns the
  revision so deletes count.
- **fix(update): PUT and PATCH keep `uid` and `creationTimestamp`; PUT answers
  404 for a missing object and 400 for a rename.** PUT stored its body as sent
  — creating missing objects, rewriting or zeroing server-owned fields — and a
  patch with `creationTimestamp: null` (the conformance suite's ConfigMap
  patch) deleted it. Built-in and custom-resource PUTs share `put_object`.
- **fix(namespace): default-ServiceAccount provisioning no longer waits behind
  namespace termination.** Two loops; terminating namespaces are purged eight
  at a time with discovery done once per pass. With dozens terminating, a new
  namespace waited more than 30 s for its ServiceAccount.
- **fix(cron): `?` is any value**, as upstream's parser takes it.
- **fix(discovery): `/api/`, `/apis/` (trailing slash) and `/apis/{group}` are
  served.**
- **fix(service): an empty `type` defaults to `ClusterIP`**, with
  `sessionAffinity`, `internalTrafficPolicy`, `ipFamilyPolicy` and
  `ipFamilies` — a client-go Service arrived with `type: ""` and kept it.
- **fix(protobuf): schemas for `authentication.k8s.io/v1`,
  `authorization.k8s.io/v1` and `node.k8s.io/v1`** — client-go's TokenRequest
  and SubjectAccessReview were refused.
- **fix(watch): a watch below the cache's window starts after the requested
  revision.** The fallback store watch passed the revision itself, and etcd's
  start revision is inclusive, so the client was replayed the ADDED of the
  object it had just read — every CR create/watch/delete spec saw
  "expected DELETE, but got ADDED".
- **fix(discovery): `scheduling.k8s.io/v1` (PriorityClass) and
  `authentication.k8s.io/v1` (TokenReview) are in `/apis` with their resource
  lists (#85); `/apis/{group}/` with a trailing slash is served.**
- **test:** `test/conformance/run.sh` — upstream `e2e.test` `[Conformance]`
  against the control plane with stand-in nodes; the e2e rig now serves a
  certificate from its own CA, keeps fastetcd on tmpfs, and reports how fast
  it writes.

## [v0.15.3] — 2026-09-26

### 2026-09-26 (oc adm, #69)
- **fix(protobuf): nested `kind` and `apiVersion` survive encoding.** The
  encoder skipped both keys at every depth, not just the envelope's, so every
  protobuf response carried `roleRef`, `subjects`, `ownerReferences` and object
  references with no kind. `oc adm policy remove-role-from-user` (and the
  other remove verbs) could never find the binding the add verb had just made.
- **fix(create): the server assigns `uid` and `creationTimestamp` when a body
  sends them empty or null.** A protobuf create decodes with every field at its
  zero value, and only absent keys were filled, so objects created by `oc` or
  any client-go were stored with `uid: ""`. A Deployment created that way handed
  the empty uid to its ReplicaSet's ownerReference and the GC deleted the
  ReplicaSet every pass as orphaned (#99).
- **docs: the `oc adm` checklist** in docs/oc-compatibility.md, every verb run
  against a live apiserver; what fails is filed: OpenShift authorization
  reviews for `who-can`/`new-project` (#106), aggregated discovery for
  `inspect` (#107), `nodes/proxy` for `node-logs` (#108). Found on the way:
  #109, #110, #111. The earlier note that `oc policy who-can` works was wrong.
- **test:** `test/e2e/oc-adm.sh`; a round-trip test for RoleBindingList and
  ownerReferences; `ensure_metadata_never_panics_on_bad_shapes` had no
  `#[test]` and now runs.

### 2026-09-26 (presentation, #81)
- **docs: `docs/presentation.md`** — a 12-slide Marp deck: what rustkube is,
  where it sits in stormcos (stormcentral's relationships), how it works,
  what works today, interfaces, how it ships, how it is tested, what is
  planned, and the open issues that matter. Drawn from the code and the
  README as of v0.15.2; each slide names the file to check it against.
  Linked from the README.

### 2026-09-26 (docs re-checked against the code, #80)
- **docs: README** — the layout block named k8s-openapi types in
  `apimachinery` (nothing imports it) and put the `KvStore` trait in
  `storage` (it is in `apimachinery`); "How it ships" names the component
  golden (`golden-rustkube-*`, the three binaries) and notes that on the
  `storage` profile the controllers start without a credential and are
  refused (stormcos#76). Flags, env vars, defaults, ports and the controller
  list re-checked against the source; the stormcos and stormcert
  cross-references against their code.
- **docs: storage.md** — the intro said every PVC is a clone made by a CSI
  driver; the built-in `stormblock` class is made by the kubelet and CSI is
  for other classes (#103). stormblock-csi's `CreateVolume` makes an empty
  volume formatted on first stage, or clones a `dataSource` — it does not
  clone a blank template (#95). Blanks are `pvc-ext4j-<MiB>m`.
- **docs: upstream-feature-inventory.md** — current to v0.15.2: Projects
  served (#97), RBAC partial for want of escalation prevention (#98), the GC
  bug (#99) on the checklist, #78 and #100 done.
- **docs: CLAUDE.md** — issues found since the docs pass in the work plan.

## [v0.15.2] — 2026-09-26

### 2026-09-26 (watch DELETED, #100)
- **fix: a custom resource's DELETED event named its plural as its
  namespace** — `virtualmachineinstances/web-1` for `default/web-1` — so no
  informer could drop it, and a deleted VMI stayed "running" in every cache
  until a relist. The tombstone read the namespace at a fixed position in the
  key, and a custom resource's key has a group segment (#76). The key's shape
  is now read properly for both scopes.
- **fix: DELETED carries the object's last state**, as upstream: the watch
  cache attaches what it removes from its snapshot
  (`WatchEvent::Deleted.prev_value`), at the delete's resourceVersion. Label
  and field selectors now apply to deletions, so a selected watch no longer
  hears about every object's deletion. A watch opened below the cache's window
  still gets a name-only tombstone.
- **fix(watch cache): a watch with no resourceVersion is served from the
  cache.** Revision 0 means "from now", but it was read as "before the cache's
  window" and given a store watch of its own — one more upstream watch per
  such client, and none of the cache's state (the last state above among it).
- **test:** `test/e2e/watch-deleted.sh`.

## [v0.15.1] — 2026-09-26

### 2026-09-26 (status PUT, #78)
- **fix: `PUT …/status` is conditional on the body's `resourceVersion`**, in
  all four handlers — built-in cluster-scoped (nodes, PVs, namespaces,
  storage.k8s.io, CSR `/status` and `/approval`), built-in namespaced, and
  custom resources of either scope. It used to copy `status` onto a fresh read
  and swap against *that* revision, so a stale writer silently overwrote newer
  status, and a current one could 409 when another write landed between the
  read and the swap. A stale version is now a 409 with nothing written; a body
  with no `resourceVersion` is an unconditional update, retried against fresh
  reads like a PATCH without one (#77). Shared as `resource::put_status` over
  the new `resource::guaranteed_update`.
- **fix(cronjob): a pass's second status write starts from the first's
  result.** The stats write was built from the CronJob as listed, so after a
  scheduling write it put back the old `lastScheduleTime`; under #78 it would
  have 409'd and dropped the pruned-job counts instead.
- **test:** `test_store::MemStore`, an in-memory `KvStore` with etcd's
  revision and compare-and-swap semantics, so handlers can be tested as they
  run; each status PUT handler is tested stale / current / unconditional.

## [v0.15.0] — 2026-09-25

### 2026-09-25 (Projects, #97)
- **feat: `project.openshift.io/v1` Projects over Namespaces.** `oc
  new-project` (ProjectRequest) creates the Namespace annotated with its
  requester, display name and description, and binds the requester to `admin`
  in it; `oc projects` lists only the namespaces the caller holds a
  RoleBinding in (everything for a caller who may list namespaces); get,
  update (display name/description only) and delete of a project are
  authorized in its own namespace; deleting a project terminates its
  namespace. Discovery, Table columns (NAME, DISPLAY NAME, STATUS).
- **feat: bootstrap `admin`, `edit`, `view`, `basic-user` and
  `self-provisioner` ClusterRoles**, the last two bound to
  `system:authenticated` (`basic-users`, `self-provisioners`). The roles are
  reconciled at boot unless annotated `rbac.authorization.kubernetes.io/autoupdate:
  "false"`; the bindings are created once, so emptying `self-provisioners`
  turns self-service off for good.
- **feat: `get namespaces/{name}` is authorized in that namespace**, as
  upstream does, so a RoleBinding reaches its own Namespace. Writes to a
  Namespace stay cluster-scoped: there is no RBAC escalation check (#98), and
  a project admin who bound cluster-admin in their project must not reach its
  pod-security label.
- **fix: `oc get all` / `kubectl get all`** failed with `the server doesn't
  have a resource type "all"`: no discovered resource carried the `all`
  category. Pods, Services, Deployments, ReplicaSets, StatefulSets,
  DaemonSets, Jobs, CronJobs and HPAs now do, as upstream.
- **refactor:** namespace termination is `resource::terminate_namespace`,
  shared by namespace and project DELETE.
- **test:** `test/e2e/projects.sh` — apiserver + controller-manager on
  fastetcd, driven by `oc` as two users and an admin.

### 2026-09-24
- **docs:** storage.md: the `stormblock` class is stormcos's built-in PVC driver, built on stormblock/sbregistry blanks for speed (a claim is a CoW clone of a sealed, pre-formatted blank); CSI exists only for third-party drivers — not "an exception" to the CSI path

### 2026-09-24 (docs from the code, #80)
- **docs: README rewritten from the code.** It said "Phase 0 — scaffolding",
  and named kube-rs, CRI, eBPF and a single-binary mode, none of which is in
  this repo. It now describes what each binary does, every flag with its
  default and env var, ports and health/metrics endpoints, the build
  (`sc-build`), and how stormcos ships it (stormd goldens built from source,
  the flags it passes, the stormcert files it reads).
- **docs: what is built but not wired is said so.** Admission webhooks
  (#82), aggregation (#83) and scheduler preemption (#84) exist as modules
  that nothing calls; HPA reads no metrics and never scales down (#89); the
  Gateway controller writes status only (#91); `pkg/cloud` is empty. CLAUDE.md
  had them ticked as complete.
- **docs: CLAUDE.md** — the Phase 0–3 checklists described the old 10-crate
  repo (kubelet, proxy, DNS, CNI, stormforce store) and are replaced by a
  short history; Key Dependencies no longer lists kube-rs, tonic-for-CRI or
  hickory; `oc exec`/`attach`/`port-forward` are marked as needing the
  kubelet half (rustkube-node#56).
- **docs: `docs/`** — the feature inventory (about twenty statuses wrong
  since July) rewritten; metrics.md says which promised metrics are not
  emitted, that histograms render as summaries and that `/metrics` is
  unauthenticated (#90); storage.md corrects who deletes a released clone
  (the kubelet) and records the `stormblock` class-name collision (#92);
  certificates.md records that a mismatched key/cert pair is reloaded (#93);
  releasing.md says stormcos builds from source and that no release since
  v0.7.30 carries an RPM; terragrunt-deploy.md warns that a fresh provision
  cannot install a current rustkube for that reason; research docs are
  marked as research.
- **docs: module doc comments** corrected where they described behaviour the
  code does not have — controllers and the scheduler "watch" (they poll),
  bound tokens (unbound, 24 h), SubjectAccessReview "deliberately not here"
  (it is), old `rk-*` crate names, and others.
- **docs: deploy examples** — the packaged env-file examples could not start
  (no TLS; `http://` URLs); they now show the flags a working setup needs.
- New issues for what the docs promised and the code does not do: #82–#93,
  rustkube-node#56.

### 2026-09-24 (node ssh login)
- **feat(bootstrap):** the ServiceAccount `kube-system/node-admin` and the
  ClusterRoleBinding `node-admin` → `cluster-admin` are created at boot,
  idempotently, with the rest of the bootstrap RBAC (#79). stormcert mints
  that ServiceAccount's token on each node for the ssh login container's `sc`.
- **change(auth):** a token's `groups` claim is optional, and ignored for a
  ServiceAccount subject — its groups are `system:serviceaccounts` and
  `system:serviceaccounts:<ns>`, derived from the name as upstream does. A
  ServiceAccount token minted outside the apiserver no longer has to spell out
  its own groups, and cannot claim more. TokenReview answers the same identity.
  The claims an offline-minted token must carry are in docs/certificates.md.

## [v0.14.1] — 2026-09-23

### 2026-09-23 (PVCs)
- **fix(stormblock provisioner):** `WaitForFirstConsumer` is honoured. The PV
  is created only once the scheduler has written `selected-node`, with the
  node's affinity and the CSI handle the kubelet clones to. It used to be
  created as soon as the claim existed, with no node and no source, so the
  binder bound it at once and the scheduler never placed the claim.
- **change(stormblock provisioner):** reclaim with policy Delete is done by the
  node that holds the volume (rustkube-node `reclaim_released`); this reports
  it instead of warning that nothing would.

### 2026-09-23 (scheduler)
- **fix(scheduler):** resource fit reads a pod's requests by the same rule the
  node accounting charges it by — pod-level `spec.resources.requests` in place
  of the container sum, init containers as the largest single one (#73). A pod
  that stated its requests at pod level passed as requesting nothing and then
  oversubscribed the node it landed on. Preemption's victim check reads the
  same function; there is now one definition, `filter::pod_requests`.

### 2026-09-23 (namespaces)
- **fix(namespaces):** a namespace created through the API — or from a startup
  manifest — is stored with `status.phase: Active` and the `kubernetes`
  finalizer, as upstream's namespace strategy sets on create (#75). Only the
  four bootstrap namespaces had them; the rest printed a blank STATUS and were
  neither Active nor Terminating. Namespaces already stored without them are
  backfilled once at boot (CAS per object; terminating ones left alone).

### 2026-09-23 (PATCH)
- **fix(patch):** a PATCH that names no `resourceVersion` never returns 409
  (#77). Every PATCH — built-in objects and their `/status`, custom resources
  and their `/status`, `events.k8s.io` — now runs as upstream's
  `GuaranteedUpdate`: read, apply, compare-and-swap against the revision read,
  and on losing the swap read again and re-apply, after a random pause whose
  window doubles from 10 ms to 200 ms, for up to 30 s. Two writers patching one
  object lost roughly a third of their writes to 409, which no client retries
  for a merge patch. Retrying with no pause was not enough: the loser re-read in
  lockstep with the other writer and lost every swap. A `resourceVersion` in
  the patch body is still a precondition and still 409s when stale; a
  server-side-apply field conflict still 409s; an apply-create that loses a
  create race applies to the winner's object.

### 2026-09-22
- **build:** `Cross.toml` passes `PROTOC` into `cross` builds, which
  `pkg/apimachinery/build.rs` needs; it existed only in a dev checkout.
  `.protoc/` (a downloaded protoc) is ignored.

## [v0.14.0] — 2026-09-22

### 2026-09-22
- **fix(crd):** custom resources are stored under their API group,
  `/registry/{group}/{plural}/...`, which is upstream's layout (#76). They were
  keyed by plural alone, and a plural is unique only within its group, so
  `baremetalhosts.metal3.io` and `baremetalhosts.metal.storm.io` shared one
  keyspace: a list of one returned the other's objects under the wrong kind,
  and the second object of a name was refused as AlreadyExists. A CRD whose
  plural matched a built-in's (`events`, `leases`) shared the built-in's keys
  the same way. The CRDs themselves and every built-in keep their keys.
- **fix(crd):** existing custom resources move to the new keys at apiserver
  boot. What moves is decided per object by the group in its own
  `apiVersion`, never by the prefix it was found under, so plurals that
  collided separate correctly and a built-in is never swept into a CRD's
  keyspace. Idempotent and safe across HA replicas: created at the new key
  before the old is deleted, and a new key already holding the same `uid` just
  has the stale copy removed. A *different* object at the new key is logged
  and left alone rather than overwritten. A replica still on the old code
  writes old keys during a rolling upgrade; the next upgraded boot moves them.
- **BREAKING (pre-1.0):** a CRD whose `spec.group` has no dot is refused (422),
  as upstream refuses it, and one already stored is no longer served. The dot
  is what keeps `/registry/{group}/` disjoint from a built-in's
  `/registry/{plural}/`.
- **fix(crd):** the `type` label on store metrics names a custom resource by
  its CRD name (`baremetalhosts.metal3.io`), not by the first key segment.
- **chore:** #74 verified end to end on dev and closed — a CRD created only by
  server-side apply is Established and serves its custom resources without a
  restart.

### 2026-09-20
- **feat(scheduler):** VirtualMachineInstances are scheduled (#72). Nothing
  placed one. `rk-scheduler` watched pods, and rustkube-node's kubelet refuses
  to touch a VMI that names no node — correctly, because a kubelet that
  claimed unassigned work would start the machine on every node at once. Its
  comment named the component that was missing: "`status.nodeName` first,
  **because that is what the scheduler writes**". So a VM only ever ran if
  somebody set `spec.nodeName` by hand, and one created from the console never
  started and never said why.
  **A VMI is scheduled as the pod it would have been.** Upstream KubeVirt does
  not schedule VMIs either — it creates a virt-launcher pod and lets the
  ordinary scheduler place that. There is no launcher pod here, so the faithful
  analogue is to build the pod that would have existed, use it to choose a
  node, and throw it away. That keeps taints, node selectors, node affinity,
  inter-pod affinity, topology spread and resource fit working on a VM the day
  they are written for a pod, instead of being reimplemented for machines and
  drifting. It is also what finally reads `nodeSelector` and `tolerations` on a
  VMI, which the spec converter has always said were "the scheduler's" and
  which nothing read.
  Placement is written to **`status.nodeName`** through the status subresource,
  by merge patch — a pod is bound by writing `spec.nodeName`, a VMI is not, and
  the kubelet reads status first for exactly that reason. `spec.nodeName` stays
  the manual override and a VM pinned that way is left alone.
- **feat(scheduler):** what a VM costs is not what a pod costs. Memory counts
  in full — a guest's memory is allocated by the hypervisor and is not given
  back — while vCPUs are timeshared and reserve nothing unless
  `dedicatedCpuPlacement` pins them or the object states a CPU request
  outright. Charging four whole cores for a four-core VM would make a node look
  full while it idles.
- **fix(scheduler):** a running VM is charged to its node. Nothing in the pass
  knew a node was holding guest memory, so pods were scheduled onto capacity a
  VM had already taken. Placed VMIs now fold into the same `ClusterState` as
  placed pods — usage *and* `placed`, so inter-pod affinity and topology spread
  see a running VM the way they see a running pod. Machines are also charged as
  they are placed rather than at the next pass, because two 8 GiB guests
  scheduled onto a node with 12 GiB free in one pass both get a node and the
  second one fails to start.
- **feat(scheduler):** a VM that cannot be placed says so. `status.phase:
  Pending`, `reason: Unschedulable` and a message naming each node and why it
  was refused — the silence was half the bug, since `kubectl get vmi` showed no
  node, no phase and no reason, and the only trace was the absence of one.
  Written only when the message changes, because the loop runs at 1 Hz and a
  VM stuck on a full cluster would otherwise be a write per second for hours.
- **feat(scheduler):** `scheduler_pending_virtualmachines` — its own gauge, not
  folded into `scheduler_pending_pods`, which is an upstream metric name with
  an upstream meaning.
- A cluster with no kubevirt CRD answers 404 to the VMI listing, which is not
  an error: it is a cluster with no VMs, logged once at debug, and pod
  scheduling carries on.

## [v0.13.0] — 2026-09-20

### 2026-09-20
- **feat(controller-manager):** a provisioner for the in-kubelet stormblock
  PVC path (#71). The kubelet has served stormblock claims directly for a
  while — clone, attach, mount, no CSI — but it provisions at pod start from
  the PVC alone and never told the control plane, so a claim backing a healthy
  running pod read `Pending` for the life of that pod and everything gating on
  `Bound` saw a cluster stuck when it was not. The controller writes the
  `PersistentVolume`, pre-bound to the claim that caused it, with
  `nodeAffinity` where the node is known — a ublk clone lives on one node, and
  saying so is what stops a later pod being placed where the data is not. Both
  orders converge: the kubelet may provision before the object exists or
  after.
- **docs:** `docs/storage.md` said rustkube "never provisions", which stopped
  being true when the kubelet took over stormblock claims. The reasoning is
  kept for foreign classes, where it is still right, and the `stormblock`
  class is now described as the exception it is.
- **known gap:** `reclaimPolicy: Delete` does not yet delete the clone.
  stormblock's API is loopback, so only the node holding a volume can remove
  it (rustkube-node#46). The PV is left `Released` with a `VolumeNotDeleted`
  warning rather than deleted — removing the object without the volume behind
  it turns a visible leak into an invisible one, and the name is claim-derived,
  so a later claim of that name would silently adopt the old contents.
- **fix(scheduler, apiserver):** enforce `ReadWriteOncePod` (#65). The mode
  means exactly one *pod*, where `ReadWriteOnce` means one *node* and has
  always let several pods on that node share a volume. Binding already matched
  the mode, so a claim asking for exclusivity bound correctly and then meant
  nothing. The scheduler now refuses to place a second pod against an RWOP
  claim, naming the pod that holds it, and the check runs before any node is
  considered because it is not a property of nodes — running the per-node
  filters first would report "no node was suitable" for a pod that was never
  placeable anywhere. Admission additionally rejects `ReadWriteOncePod`
  combined with other modes, as upstream does.

## [v0.12.0] — 2026-09-09

### Fixed
- **fix(controller-manager):** **data loss** — `ApiClient::list` follows the
  `continue` token instead of reading one page (#66). The apiserver answers an
  unbounded list with the first 500 objects and a token; the client ignored
  the token, so every controller worked from a truncated view it could not
  tell from a complete one. The garbage collector decides an object is garbage
  when every owner is absent from the list it just read, so past 500 objects
  of a kind an owner beyond the first page read as deleted and **the collector
  deleted live objects** — its per-kind guard does not help, because the kind
  was seen and only that owner was not. The ReplicaSet controller under-counts
  the same way and creates duplicates, which is the #27 runaway by a second
  route. Found by measuring at 3000 objects, where controller CPU stopped
  rising with the object count.

### Added
- **feat(apiserver):** `SubjectAccessReview` and `LocalSubjectAccessReview` —
  asking what *another* identity may do (#69). Deferred when the self-reviews
  landed (#59) because they are a different question: a self-review reveals
  nothing the asker could not learn by trying, while these report on somebody
  else and so are governed by ordinary RBAC, which no bootstrap role grants
  except cluster-admin. `oc adm policy who-can` is what asks them, as does any
  admission webhook that needs to know whether the requesting user may do a
  thing. The Local variant takes its namespace from the path and refuses a
  body that names a different one.

### Changed
- **docs:** the work plan's open items now carry issue numbers (#63–#70). The
  storage, Phase 4 and `oc` gaps existed only as unchecked boxes in
  `CLAUDE.md`, so nothing tracked them and they could not be picked up — a
  checklist that disagrees with the tracker understates the work as surely as
  a stale plan overstates it.

## [v0.11.0] — 2026-09-09

### Added
- **feat(controller-manager):** VirtualMachine controller — one VMI per
  VirtualMachine, named after it and owned by it, created when
  `spec.running`/`spec.runStrategy` says so and deleted when it does not
  (#62). stormpump applies both CRDs and its own comment said an instance is
  applied directly *until a controller exists*; until now `spec.running` was
  decoration and deleting a VM left its guest running. Writes
  `status.created`, `ready` and `printableStatus`, and only when they change.
- **feat(apiserver):** `virtualmachines/start|stop|restart` under
  `subresources.kubevirt.io/v1` (#62). `start` and `stop` set `spec.running`
  and let the controller reconcile — a start that created the VMI itself would
  race the controller into making two. `restart` deletes the instance and lets
  the controller make another, as upstream does, and answers 409 on a stopped
  VM rather than doing nothing quietly.

### Fixed
- **fix(apiserver):** discovery paths are recognised by **shape**, not by a
  hardcoded list of group-versions, so every CRD group's discovery document
  stops answering 403 to everyone — cluster-admin included, since that check
  runs before authorization. The garbage collector is discovery-driven, so it
  could not see a single custom resource and never collected a custom
  dependent; that is why a deleted VirtualMachine left its instance running.

## [v0.10.0] — 2026-09-09

### Added
- **feat(apiserver):** serve `subresources.kubevirt.io/v1` — the
  `virtualmachineinstances/console` and `/vnc` doors `virtctl console` and
  `virtctl vnc` resolve through (#61). `oc get vmi` already worked, because
  VirtualMachineInstance is an ordinary CRD; what a CRD cannot carry is a
  subresource that is not stored, which is what these are. The apiserver finds
  the node from `status.nodeName` and proxies the WebSocket upgrade to that
  node's kubelet, which splices it to stormvm on loopback.

### Changed
- **refactor(apiserver):** the exec/attach/port-forward proxy takes a node and
  an HTTP method rather than a pod, so one mechanism serves pods and VMs. A
  pod carries its node in `spec.nodeName` and a VMI in `status.nodeName`, and
  the splice in the middle does not care which; the method matters because a
  WebSocket handshake must be a GET where SPDY exec is a POST.
- **docs:** correct what the release profile actually keeps. The v0.7.35 entry
  and the `Cargo.toml` comment both said `strip = "debuginfo"` keeps line
  tables for symbolicated panics; it does not — `strip = "debuginfo"` removes
  the line tables that `debug = "line-tables-only"` asks for. Measured on
  `kube-apiserver`: the only debug section left is `.debug_gdb_scripts`, while
  `.symtab` survives with 12,611 function symbols. So a panic backtrace names
  functions, not file and line. The settings are unchanged — only the claim
  was wrong — and dropping the `strip` is what would buy file:line, at the
  cost of carrying the DWARF onto every node.

## [v0.9.1] — 2026-09-09

### Fixed
- **apiserver:** **security** — bootstrap now *removes*
  `clusterrolebindings/system:anonymous-admin` when the dev grant is not in
  effect, instead of merely not creating it (#60). The binding is a stored
  object and the authorizer reads stored bindings, so an apiserver brought up
  once with `--dev-anonymous-admin true` and later restarted without it kept
  answering every anonymous request as cluster-admin — the removed flag read
  as though it had done something. A warning names the binding when it is
  removed; a failure to remove it is logged as an error that says anonymous
  still has cluster-admin.

## [v0.9.0] — 2026-09-09

### Added
- **feat(apiserver):** `authorization.k8s.io/v1` — `SelfSubjectAccessReview`
  ("may I do X on Y?") and `SelfSubjectRulesReview` ("what may I do in
  namespace N?") (#59). Write-only virtual resources answered by the same RBAC
  engine that decides the real request, so a review cannot drift from what the
  request path would do; the access review reports which binding granted it.
  Without them a console had to infer a viewer's access by probing — one list
  per namespace, as them, reading the status code — which is 200 requests per
  viewer on a 200-namespace cluster and answers a question next to the one
  asked.
- **feat(apiserver):** every authenticated identity now carries the
  `system:authenticated` group, and `system:basic-user` is bootstrapped and
  bound to it, so any authenticated user may ask about themselves — as
  upstream does. Bindings written against `system:authenticated` previously
  matched nobody.

### Fixed
- **apiserver:** **security** — an RBAC rule that names no `apiGroups` or
  no `resources` no longer grants every resource request. The bootstrap
  `system:discovery` ClusterRole is a single `nonResourceURLs` rule and
  `system:anonymous` is bound to it, so with `--anonymous-auth=true` anyone
  who could reach the port could GET any resource in the cluster, secrets
  included — which is exactly what the #16 hardening in v0.7.17 was meant to
  prevent. Absent and empty now mean "matches nothing", as upstream does.
  `cluster-admin` is written with explicit `*` entries and is unaffected.
- **apiserver:** `/apis/{group}/{version}/namespaces/{ns}/{resource}` is no
  longer parsed as a subresource of a namespace — it has the same six-segment
  shape as `{resource}/{name}/{sub}` and the generic arm was tried first, so
  every namespaced request in a non-core group asked the authorizer about
  `namespaces/{resource}`, which nothing grants. This is what refused
  cilium-operator its leader-election lease.

## [v0.8.1] — 2026-09-09

### Fixed
- **apiserver:** `pods/log` and `pods/exec` accept an init or ephemeral
  container name, not only one from `spec.containers` (#55, #54). A failed
  init container's log is the only thing that says why it failed, and a
  sidecar — an init container with `restartPolicy: Always` since K8s 1.28 —
  is not in `spec.containers` at all; both were refused with "container X is
  not valid for pod". The error now lists every valid name. The default when
  none is given is unchanged.

## [v0.8.0] — 2026-09-08

### 2026-09-08 — certificates
- **feat(apiserver):** the serving certificate reloads **without a restart**
  (#20 phase 1). rustls asks a resolver for the certificate on every
  handshake, so the apiserver now watches `--tls-cert-file` /
  `--tls-private-key-file` (by content, every 30s) and swaps what the resolver
  hands out. This was the blocker the issue named: the components read their
  certificate once at startup, so a renewed cert on disk did nothing until the
  process restarted — which meant the only way to rotate a ten-year PKI was to
  redeploy the control plane, which is why nobody would. A cert file that is
  unreadable or half-written is kept, not applied: the running certificate is
  known good, and a parse failure would take TLS down at exactly the moment
  someone is touching the PKI. `apiserver_certificate_expiration_seconds` is
  refreshed on reload.
- **feat:** `deploy/renew-certs.sh` — renew the control-plane leaves from the
  cluster CA, in place, for anything expiring within `DAYS_LEFT` (30 by
  default). It preserves the **subject** of a client cert (the subject is the
  identity RBAC binds to, so re-deriving it by hand is how a renewal quietly
  locks a component out) and the **SANs** of a serving cert, and swaps key and
  certificate together, because a moment with the new key and the old
  certificate is a moment where nothing works.
- **fix:** generated certificates have a real lifetime — a year for a leaf,
  ten for a CA. rcgen's default `notAfter` is the year 4096, which made the
  apiserver's own startup line read "valid for 755801 more day(s)": not a
  lifetime, the absence of one, and a rotation path never exercised until it
  is needed in anger. `notBefore` is backdated five minutes, so a cert minted
  on one machine and used on another with a slightly slow clock is not "not
  yet valid".
- **docs:** [docs/certificates.md](docs/certificates.md), including what is
  still missing: CA rotation (a dual-CA trust-bundle rollover), SA signing key
  rotation, an automatic renewer, and cert-manager CRDs.

### 2026-09-08 — metrics
- **feat:** every component exposes the upstream metric names (#51). The names
  are the point: a Kubernetes dashboard, recording rule or alert should work
  here unchanged. `apiserver_request_total` and
  `apiserver_request_duration_seconds` now carry upstream's full label set
  (`verb,group,version,resource,scope[,code]`) with the **Kubernetes** verb
  rather than the HTTP method — a GET of a collection is a `list`, a GET with
  `?watch=true` is a `watch` — and the labels are derived from the path's
  shape rather than a table of known resource names, so custom resources stop
  landing in `other`. `apiserver_current_inflight_requests` gains
  `request_kind`. New: `etcd_request_duration_seconds{operation,type}` around
  every datastore call, and `apiserver_storage_objects`,
  `apiserver_watch_events_total`, `watch_cache_capacity` from the watch cache,
  which already had the numbers.
- **feat:** the `process_*` family — CPU, RSS, virtual size, start time, open
  and max fds — read from `/proc/self` at scrape time. Upstream gets these
  free from the Prometheus Go client, so every Kubernetes dashboard assumes
  them and nothing in Rust provides them. Absent (not zero) on a non-Linux
  build.
- **feat:** `leader_election_master_status{name}` on the controller manager
  and the scheduler, replacing `controller_manager_leader`, which no dashboard
  looks for. It is 1 on the holder, so two instances both reporting 1 is
  visible immediately rather than when they start fighting.
- **feat:** `scheduler_pending_pods`, `scheduler_e2e_scheduling_duration_seconds`
  and honest `scheduler_schedule_attempts_total` results.
- **refactor:** one exporter (`apimachinery::metrics`) instead of three copies
  of the same thirty lines that had already drifted.
- **docs:** [docs/metrics.md](docs/metrics.md), including what is deliberately
  *not* exported: no `workqueue_*`, because these controllers are poll loops
  with no queue and a constant-zero depth is a number that reads as a fact.

### 2026-09-08 — release artifacts
- **build:** static musl binaries and `FROM scratch` images (#50). The
  Distroless base shipped 20 MB of glibc and 5 MB of documentation per
  component — 37.2 MB and 1,282 files for an apiserver that is one file. Built
  for `x86_64-unknown-linux-musl` with no source changes at all, the images
  are **14 MB / 10 MB / 8.1 MB**, one file each, on no base. That is slab
  saved on every node in the fleet, because stormcos carries every golden on
  every node; and a static binary in a golden has one file to be wrong about,
  where a dynamic one starts only if its loader and libraries are exactly
  where it expects them.
- **build:** `deploy/build-release.sh` — the dev-side build, writing tarballs
  and podman-built scratch images to `$OUT` (default `/build`, so pointing it
  at a golden's NVMe mount writes them straight there). It **refuses to
  package a binary that is not statically linked**: that failure works
  perfectly on the build host and only shows up on a node.
- **build:** CI builds the same way, and attaches the bare musl binary tarball
  alongside the image tarball — a golden wants the file, not an image.
- **docs:** [docs/releasing.md](docs/releasing.md).

### 2026-09-08 — exec, attach, port-forward
- **feat(apiserver):** `pods/exec`, `pods/attach` and `pods/portforward`
  (#42) — so `oc exec`, `rsh`, `cp`, `rsync`, `port-forward` and `debug` work,
  and so the Cilium CLI can talk to its agent. Proxied to the kubelet as a
  transparent connection upgrade: nothing here parses SPDY or WebSocket
  frames, the client's headers (including `Sec-WebSocket-Key`, so the accept
  value is the client's) go up verbatim and the kubelet's `101` comes back
  verbatim, which is one implementation for both protocols. Cilium links
  client-go's `FallbackExecutor` — WebSocket first, SPDY second — and both
  paths are verified end to end against a fake kubelet on dev.
- **fix(apiserver):** the exec query is translated, not forwarded. `kubectl`
  speaks `stdin`/`stdout`/`stderr`; the kubelet's endpoint reads
  `input`/`output`/`error`, and a session opened with no streams attached
  hangs rather than fails. `command` is passed through in order (it is argv)
  and `ports=8080,9090` becomes `port=8080&port=9090`.
- **fix(apiserver):** `kubectl logs -f` streams. The body was read to a String,
  which waits for an end that a followed log does not have, so `follow` hung
  until the client timed out and then printed everything at once.
- **SECURITY(apiserver):** subresource requests were **not authorized at
  all**. `parse_authorization_request` could not parse a path with a
  subresource — `pods/log`, `nodes/status`, every CRD `/status` — and an
  unparsed path skipped the RBAC check entirely. With exec now served that is
  a shell in any pod for anyone who can reach the port. Subresources are now
  parsed and matched as `resource/subresource` (so a rule granting `pods` does
  not grant `pods/exec`, `pods/*` grants every subresource of pods, and `*`
  still grants everything), and **an API path the authorizer cannot parse is
  denied rather than waved through**. Verified: a Role granting `pods` gets
  403 on exec and on log; adding `pods/exec` lets exec through.

### 2026-09-08 — garbage collection
- **feat(controller-manager):** foreground and orphan deletion (#43). The
  apiserver has set `foregroundDeletion` and `orphan` finalizers since v0.7.30
  and nothing ever removed them, so `kubectl delete --cascade=foreground` and
  `--cascade=orphan` left the object in `Terminating` forever. Foreground now
  deletes the dependents first (propagating the policy, so a two-level cascade
  stays foreground all the way down) and clears the finalizer once nothing
  with `blockOwnerDeletion` remains; orphan strips the dead owner from each
  dependent's `ownerReferences` and then lets the owner go.
- **fix(controller-manager):** the collector discovers its kinds instead of
  carrying a hardcoded table of eight. It could not see custom resources, and
  a child whose owner is a kind the collector cannot see is indistinguishable
  from a child whose owner is gone — a KubeVirt `VirtualMachineInstance` owns
  its launcher pod, and every pass would have deleted that pod. Ownership is
  now only acted on for kinds actually observed, and an unknown owner means
  leave the child alone.
- **fix(controller-manager):** removals are sent as RFC-7386 merge patches.
  Strategic merge keys `ownerReferences` by `uid`, so orphaning by sending a
  shortened list removed nothing at all — the reference survived, the owner
  went, and the background pass then collected the dependent that had just
  been orphaned.
- **perf(controller-manager):** the collector sweeps again while a sweep is
  still changing things, instead of advancing one level of a cascade per
  30-second interval. A two-level foreground delete took a minute and a half
  and now takes seconds.

### 2026-09-08 — storage
- **feat(controller-manager):** the PV/PVC binder (#56). The API served both
  objects and nothing ever acted on them: a claim stayed `Pending` forever and
  every pod that mounted one hung. `persistentvolume.rs` is upstream's
  `pv_controller` — default StorageClass resolution (written back, so
  tomorrow's default cannot silently become an existing claim's class),
  matching on class, capacity, access modes, volume mode and selector, the
  smallest volume that fits rather than the first, pre-bound volumes winning
  outright, `kubernetes.io/pvc-protection` and `pv-protection` finalizers,
  `Bound`/`Available`/`Released`/`Lost` phases, the claim's real capacity in
  its status, and Events for each decision.
- **feat(controller-manager):** the hand-off to external provisioners. A claim
  under a class with a real provisioner gets
  `volume.kubernetes.io/storage-provisioner` (and the beta spelling), which is
  the *only* signal the upstream `external-provisioner` sidecar acts on —
  without it `stormblock-csi`, or any OpenShift/vendor CSI driver, provisions
  nothing. `WaitForFirstConsumer` holds the hand-off until the scheduler has
  chosen a node, because a StormBlock PVC is a CoW clone of a blank filesystem
  template made local to that node. rustkube provisions nothing itself and
  deletes no backing volume; see [docs/storage.md](docs/storage.md).
- **feat(controller-manager):** attach/detach (`attachdetach.rs`).
  `csi.stormblock.io` declares `attachRequired: true`, and the only thing that
  asks a CSI driver to attach is the existence of a `VolumeAttachment` object,
  which nothing created. Named exactly as upstream names it (`csi-` + SHA-256
  of handle+driver+node), created for every live pod-to-bound-CSI-volume pair,
  deleted when the last pod on that node lets go.
- **feat(scheduler):** volume-aware placement (`volumebinding.rs`). A bound
  volume's `nodeAffinity` now keeps a pod on the node its storage is on; a
  claim that already selected a node is not re-placed; `CSIStorageCapacity` is
  honoured for drivers that publish it, so a pod is not placed where the
  driver has no headroom. A pod with unbound claims has its node written onto
  the claims and is **not** bound until they are.
- **fix(apiserver):** the write that clears the last finalizer is the delete.
  An object with a `deletionTimestamp` was kept until its finalizers emptied —
  and then kept anyway, because nothing removed it when the list became empty.
  Every finalizer in the system was therefore a permanent one: a PVC that
  never went away, a PV that never released. PUT and PATCH (including
  server-side apply) now remove the object on the write that empties the list.
- **refactor(apimachinery):** one quantity parser (`apimachinery::quantity`)
  and one label-selector matcher (`apimachinery::selector`), replacing three
  drifted copies of `parse_memory_bytes` in the scheduler and a
  matchLabels-only selector in the PDB controller that ignored
  `matchExpressions` — which silently guarded a wider set of pods than it
  named.

### 2026-09-08
- **fix(controller-manager, scheduler):** a credential that is still being
  written is "not yet", not a fatal error (#58). Both processes exited with
  status 1 exactly once on every boot of the R230 and came up on the restart
  two seconds later, which is the whole diagnosis: nothing in either binary
  can produce status 1 except a `?` in `main` — the run loops retry forever
  and a panic would be 101 — and the only failing paths the two share are
  reading `--certificate-authority` / `--client-certificate` / `--client-key`
  and parsing them. The control plane starts as one set of processes and the
  PKI under `/etc/kubernetes/pki` is written alongside them, so the read races
  the write and loses often enough to be the normal case. Credential files are
  now waited for — until they exist *and* every PEM `BEGIN` has its `END`, so
  a file caught mid-write is waited out rather than parsed into a fatal error
  — with a bounded `--startup-timeout` (default 120s) and a log line naming
  what is missing. The retry was load-bearing and undocumented; on a slower
  machine it becomes a crash loop with no better explanation than it had.
- **fix(controller-manager, scheduler):** wait for the apiserver to serve
  before starting work, instead of failing leader-election acquires against a
  socket nobody is listening on. Not reachable within the timeout is a warning
  and the existing retry loop carries on — a component that is up and saying
  the apiserver is unreachable is more use than one that has exited.
- **fix(controller-manager, scheduler):** a fatal startup error is now logged
  through `tracing` as well as returned from `main`, so the reason is in the
  console stream next to everything else rather than only in the exit status.
- **feat(scheduler):** `--token-file`, matching kube-controller-manager.

### 2026-09-02 (v0.7.36)
- **fix(apiserver):** a datastore that cannot serve is **503, not 500** (#57).
  A gRPC `Unavailable` from fastetcd fell into the catch-all arm of
  `From<apimachinery::Error> for ApiError` and came back as 500 carrying the
  backend's raw message. The apiserver was healthy and correct — it was
  faithfully reporting a full disk underneath it — but 500 reads as "the
  apiserver is broken", and `client-go`/`kubectl` retry a 503 with backoff
  while treating 500 as terminal for the call. 503 responses now also carry
  `Retry-After`.
- **fix(apiserver):** the backend's internals no longer reach the client.
  `Status.message` carried ~400 characters of openraft `Debug` output —
  `SnapshotSignature { last_log_id: Some(LogId { leader_id: … } } }`, a raw
  u64 node id, `backtrace: None` — with the one useful fact (`No space left on
  device (os error 28)`) at the far end. The cause is condensed to its first
  line and capped; the full backend error is logged server-side, where it is
  searchable and nobody reads it in `kubectl` output.
- **fix(storage):** classify failures while the gRPC status is still
  structured. `etcd_err` stringified every `etcd_client::Error` into
  `Error::Store`, discarding the status code and leaving downstream code
  nothing to tell "the store is down" from "the store rejected this". gRPC
  `Unavailable` / `DeadlineExceeded` / `ResourceExhausted`, and transport and
  IO failures, now map to a new `apimachinery::Error::Unavailable`; genuine
  store errors still go to `Error::Store` and still 500.

### 2026-08-28
- **fix:** taints and tolerations. A not-ready taint was added when a node went
  bad and **never removed when it recovered**, leaving a healthy node
  permanently unschedulable with the reason in `spec` while everyone reads
  `status`. `NoExecute` now evicts rather than only blocking placement — without
  that it was `NoSchedule` with a different spelling — and `tolerationSeconds`
  is honoured, so a pod that tolerates `not-ready` for 300s gets its five
  minutes instead of a blip becoming an outage. The matching rules move to
  `apimachinery::taint`, shared with the scheduler, whose own copy had already
  drifted: it treated an unknown `operator` as `Equal`, so a typo tolerated a
  taint instead of failing closed.
- **feat:** Deployments do **real rolling updates**. The controller created the
  new ReplicaSet at full size and zeroed every old one in the same pass — an
  outage, not a rollout, and it ignored `maxSurge`/`maxUnavailable` entirely.
  The arithmetic is now pure functions in `rollout.rs` holding two tested
  invariants: never more than `replicas + maxSurge` pods, and never fewer than
  `replicas - maxUnavailable` available — counting the new ReplicaSet's
  not-yet-ready pods against the second, which is the classic bug.
- **feat:** revisions and rollback. Every ReplicaSet carries
  `deployment.kubernetes.io/revision`, retained to `revisionHistoryLimit`; a
  rollback takes a *new* revision rather than reclaiming an old number. This is
  what makes `rollout history` and `rollout undo` work at all.
- **feat:** `Recreate` strategy and `spec.paused`.
- **feat:** CronJob rejects a schedule that can never fire (`0 0 30 2 *`), with
  the reason, at admission — it used to be accepted silently and never run.
- **feat:** CronJob lifetime stats and an Event per scheduling decision, naming
  the scheduled time so a catch-up run is distinguishable from an on-time one.
- **feat:** the apiserver applies a directory of manifests at startup
  (`--manifest-dir`), `EnsureExists` by default and `Reconcile` opt-in.
- **feat:** `route.openshift.io/v1` Routes; printers for routes, services,
  ingresses, deployments and daemonsets; custom resources honour their CRD's
  `additionalPrinterColumns`.
- **fix:** cron's day-of-month/day-of-week **OR** rule was implemented as an
  AND, turning `0 0 1 * 1` from "the 1st, and every Monday" into roughly one
  run every seven months. Missed starts were also lost entirely.
- **fix:** status is written through the `/status` subresource. Nine
  controllers PUT the whole object, so a status write reverted whatever spec
  change had happened since that controller's last list — the Deployment
  controller's scale-up lost to the ReplicaSet controller's status write,
  repeatedly.
- **fix:** CRD registration kept only `spec.versions[0]`, so every other served
  version 404'd — half of Cilium's API did not exist.
- **fix:** the Route group served its resources but was absent from `/apis`, so
  discovery never found them.
- **fix:** a CRD declaring its own Age column no longer gets two.
- **fix:** the pod-template hash moves off `DefaultHasher`, which is documented
  as unstable across Rust releases; it names a ReplicaSet, so a change would
  orphan every existing one and its pods.

## [v0.3.0] — 2026-03-19

### Added
- **Status subresource endpoints** — GET/PUT/PATCH `/status` for all resource types
  - Cluster-scoped and namespace-scoped status handlers with merge-patch support
- **Admission webhooks** — mutating and validating webhook chain
  - JSON patch (add, remove, replace) application from webhook responses
  - Rule matching against webhook configurations (apiGroups, resources, operations)
  - Dynamic webhook loading from storage
- **CSI volume support** — Container Storage Interface plugin framework
  - Identity, Node, and Controller service traits
  - Unix socket CSI client for driver communication
  - Volume setup/teardown helpers for kubelet integration
- **NetworkPolicy enforcement** — network policy engine for pod traffic control
  - CIDR matching, pod/namespace selector matching
  - Ingress/egress rule evaluation with port filtering
  - iptables rule generation from NetworkPolicy resources
- **eBPF service proxy** — BPF-based service dispatch (Linux-only, feature-gated)
  - Service map with endpoint tracking, protocol-aware routing
  - BPF map types for O(1) service VIP resolution
- **eBPF CNI encap/decap** — VXLAN overlay with BPF (Linux-only, feature-gated)
  - Peer management, bulk peer updates, VNI configuration
  - Attach to network interfaces for encapsulation/decapsulation
- **DNS upstream forwarder** — forward non-cluster queries to upstream resolvers
  - Round-robin server selection, UDP transport, configurable timeout
- **HPA controller** — Horizontal Pod Autoscaler (15s reconcile interval)
  - Scales Deployments, ReplicaSets, StatefulSets
  - CPU utilization metrics, velocity-limited scaling (doubles/halves)
  - stabilization window for scale-down cooldown
- **Gateway API controller** — Gateway API v1 support
  - GatewayClass, Gateway, HTTPRoute reconciliation
  - Listener status tracking, route-gateway binding
- **Scheduler preemption** — priority-based pod eviction
  - Finds preemption candidates when scheduling fails
  - Minimizes number of victims, respects PDB-like constraints
  - Resource parsing for CPU (millicores) and memory (bytes)
- **API aggregation layer** — external API server registration
  - APIService registry (register, unregister, lookup)
  - Request proxying to aggregated API servers
  - Availability tracking from APIService status conditions
- **Cloud provider framework** — pluggable cloud controller interface
  - CloudProvider trait (node addresses, zones, load balancers, routes)
  - NoopCloudProvider for bare-metal/dev environments
  - CloudControllerManager with reconciliation loops
- New API groups: `autoscaling/v2`, `networking.k8s.io/v1`,
  `admissionregistration.k8s.io/v1`, `gateway.networking.k8s.io/v1`,
  `apiregistration.k8s.io/v1`
- New list kind mappings for all new resource types

### Changed
- Controller manager now runs 12 controllers (was 10)
- ApiError gains `forbidden()`, `unauthorized()` constructors and `Display` impl
- rk-cni gains tokio and anyhow dependencies for async eBPF module

## [v0.2.0] — 2026-03-18

### Added
- Label and field selector parsing and filtering for list/watch operations
  - Label selectors: `=`, `!=`, `in`, `notin`, exists, `!key`
  - Field selectors: `metadata.name`, `metadata.namespace`, `spec.nodeName`, `status.phase`
  - Selectors applied in list handlers and watch event streams
- Authentication middleware (JWT bearer token with HMAC-SHA256 signing)
- RBAC authorization engine
  - Evaluates ClusterRoleBindings and RoleBindings against ClusterRoles and Roles
  - system:masters group always has full access
  - Bootstrap creates cluster-admin role and system:masters binding
  - Dev-mode anonymous admin access for kubectl without certs
- StatefulSet controller — ordered creation/deletion by ordinal, waits for Ready
- DaemonSet controller — one pod per Ready node, bypasses scheduler via nodeName
- Job controller — tracks completions, parallelism, backoff limits, active deadlines
- CronJob controller — 5-field cron parser, concurrency policies (Allow/Forbid/Replace), history limits
- CRD support — dynamic resource registration via CustomResourceDefinition
  - CrdRegistry for in-memory tracking of registered custom resources
  - Catch-all routes serve custom resources through generic storage layer
  - Dynamic API discovery includes CRD groups
- `batch/v1` API group with jobs and cronjobs resources
- `apiextensions.k8s.io/v1` API group for CRD management

### Changed
- Controller manager now runs 10 controllers (was 6)
- API group discovery is now dynamic (includes CRD groups)
- AppState includes CrdRegistry for dynamic resource support
- ApiServerConfig adds `service_account_key` and `anonymous_auth` fields

## [v0.1.0] — 2026-03-17

### Added
- Pod migration controller — runtime-aware pod migration between nodes
  - MigrationService trait with per-runtime strategies (CRIU, live migrate, snapshot, evacuate)
  - CRIU checkpoint/restore for native containers (~100ms downtime)
  - VM live migration helpers: cloud-hypervisor REST API, QEMU QMP, Firecracker snapshot
  - MigrationService implemented for NativeRuntime, VmRuntime, CriClient
  - PodMigration custom resource (rustkube.io/v1alpha1) with state machine controller
  - Migration state machine: Pending -> Checkpointing -> Transferring -> Restoring -> Verifying -> Completed
  - Kubelet migration annotation handling (checkpoint, prepare-target, live-migrate, restore)
  - Node drain helper (creates PodMigration for all non-DaemonSet pods)
  - Non-Linux stubs for macOS development
- rk-store — KvStore trait implementation wrapping stormforce-kv (CRUD, CAS, watch, lease)
- rk-apiserver — Full K8s REST API server (axum 0.8)
  - Discovery: /api, /apis, /version, /healthz, /livez, /readyz
  - Core v1: namespaces, nodes, pods, services, configmaps, secrets, endpoints, serviceaccounts, events, PVs, PVCs
  - Apps v1: deployments, replicasets, statefulsets, daemonsets
  - Coordination v1: leases
  - RBAC v1: roles, clusterroles, bindings
  - Generic CRUD handlers (GET/LIST/POST/PUT/DELETE) with watch streaming
  - ResourceVersion tracking, K8s Status error responses
  - Bootstrap namespaces (default, kube-system, kube-public, kube-node-lease)
- rustkube-apiserver binary with clap CLI
- kubectl verified: get ns/nodes/pods, version, api-resources all working
- rk-controllers — 5 built-in controllers
  - Deployment: creates/manages ReplicaSets, rolling updates, scale up/down
  - ReplicaSet: creates/deletes Pods to maintain replica count
  - Service: creates/updates Endpoints from selector-matched pods
  - Namespace: ensures default ServiceAccount in each namespace
  - Node Lifecycle: monitors Lease heartbeats, marks nodes NotReady
- rk-scheduler — pod scheduling with filter/score framework
  - Filters: NodeReady, Unschedulable, TaintToleration, NodeSelector, ResourceFit
  - Scores: LeastRequested, ImageLocality, NodeAffinity
  - Plugin trait framework for Phase 3 extensibility
- Single-binary control plane (rustkube) — apiserver + controllers + scheduler
- End-to-end verified: Deployment -> ReplicaSet -> 3 Pods -> scheduled to node
- rk-kubelet — Node agent with CRI, pod lifecycle, health probes
  - CRI trait definitions (RuntimeService, ImageService) matching K8s CRI v1
  - Pod lifecycle manager (Pending -> Running -> Succeeded/Failed)
  - Health probes: HTTP GET, TCP connect, exec, gRPC
  - Node registration and Lease heartbeat reporting
- rk-proxy — Service proxy with iptables DNAT
  - Service map tracking ClusterIP -> pod endpoint backends
  - iptables rule generation with probabilistic load balancing
  - NodePort support, session affinity, IP masquerade
- rk-dns — Cluster DNS server (hickory-dns 0.25)
  - A records for ClusterIP services and headless pod IPs
  - SRV records for named service ports
  - PTR records for reverse DNS
  - Pod DNS: `<ip-dashed>.namespace.pod.cluster.local`
- rk-cni — CNI plugins for pod networking
  - CNI v1.0 spec types (config, result, error)
  - Host-local IPAM with disk-persisted allocations
  - Bridge plugin: veth pair, netns, IP assignment, routing
  - VXLAN overlay: VTEP creation, FDB entries, peer routes
- Native container runtime via youki libcontainer
  - NativeRuntime: OCI container lifecycle without containerd/runc
  - Full OCI spec builder (rootfs, process, mounts, cgroups v2)
  - NativeImageService: image pulls via skopeo
  - Architecture: kubelet -> libcontainer -> kernel (no Go)
- VM runtime for microVM-isolated pods
  - VmRuntime: each pod sandbox runs as a microVM with own kernel
  - Supports cloud-hypervisor (Rust-native), Firecracker, QEMU/KVM
  - Per-pod VM config via annotations (rustkube.io/vm-*)
  - virtiofs volume sharing, guest agent exec, SSH fallback
  - Runtime selection: `--runtime=native|vm|cri --vmm=auto|cloud-hypervisor|qemu|firecracker`
- Initial repository setup — Cargo workspace with 10 member crates

### 2026-09-20
- **fix:** a CRD created by server-side apply was stored but never registered,
  so its custom resources returned 404 until the apiserver restarted (#74).
  POST registered inline; PATCH and PUT — cluster-scoped and namespaced — did
  not, and apply is how an operator installs its own CRDs at startup. The
  restart-fixes-it behaviour (`load_existing_crds` re-reads storage at boot)
  is what made it read as a cold-start race rather than a missing call. It
  cost a VM create that failed with `resource "cloudimages" not found`.
- A CRD upserted by apply is also **established** now. POST establishes before
  storing; the shared patch path knows nothing about CRDs, so one installed
  that way arrived with no status, and a client waiting for `Established=True`
  before using its own resource waited for ever. Registration happens on every
  write rather than only at create, because a CRD whose spec is changed by
  apply — a new served version, different printer columns — would otherwise
  leave the registry holding what it got at create time.
