# Spanda repo audit: status, doc drift and architecture (as of 2026-12-13)

**Basis.** Seven dimension audits, each re-checked against the repo, plus a final spot-check of `Cargo.toml:93`, `git tag` and `ROADMAP.md:7-11`. Items marked *(lower confidence)* were only partly verified.

---

## 1. Executive summary

- **Activity.** The last commit was 2026-08-23 (e2b17cb0, "Restore green CI Fast…"), about 3.7 months ago. Nothing has been committed since.
- **Release state is inconsistent.**
  - The workspace is at **1.0.0** (`Cargo.toml:93`), and tag `v1.0.0` exists (2026-07-10, `CHANGELOG.md:71`).
  - The **v1.0.0 Release workflow failed** at "Validate before release" (run 29113538849). No GitHub Release exists; v0.7.0 is still "Latest".
  - README, ROADMAP (`:7-11`), feature-status, release-readiness, versioning.md and organizational-gates all still say **v0.7.0 is current and v1.0 is gated**.
  - The tag was cut while its own exit criteria were unmet: `docs/organizational-gates.md:91-101` shows soak not done, audit Open, RB-007 Open and row 7 Partial.
- **CI is red and security signal is gone.**
  - CI Fast has failed on the last 4 pushes to main, including HEAD (lint-rust).
  - CI Integration has been "skipped" since July.
  - CI Nightly failed on RustSec advisories (h2 0.4.15, rustls 0.23.40, both still in `Cargo.lock`). It was then auto-disabled for inactivity, so there has been no audit signal since 2026-10-23.
- **The code is substantive, not stubbed.**
  - CLI handlers exist for every pillar feature checked (`crates/spanda-cli/src/main.rs:1584-1851`).
  - There are no `todo!`/`unimplemented!` macros, and the runtime crates rarely unwrap.
  - The Rust layering validator passes, and the production crate graph has no cycles.
  - All 176 gRPC RPCs are implemented on the server.
- **Main risks:**
  - **(a) Security defects in the hosted Twin Cloud:**
    - Session tokens can be forged, because the JWT signing secret falls back to the public path `/var/lib/spanda` and the hosted manifests never set a real one.
    - Twin Cloud read endpoints require no login.
    - OIDC state/PKCE handling is broken.
  - **(b) The default execution path is the Experimental LLVM backend.** In that path, certify/policy enforcement is skipped and state, telemetry and trace come back empty.
  - **(c) A 56k-line TypeScript duplicate of the compiler/runtime** (`src/`) has started to drift from Rust, with no ADR and no sunset plan.
  - **(d) Tier labels contradict each other** across ROADMAP, feature-status and the topic docs, so "Stable" is not a reliable signal.

---

## 2. Pending work (not started)

| Item | Source doc | Evidence | Priority |
|---|---|---|---|
| Third-party security audit and signed sign-off | organizational-gates.md:64-65, :93 (Open) | No sign-off artifact exists. The gates only `json.load` the self-generated prep file (`scripts/enterprise_ops_stable_promotion_gate.sh:38-46`); the local prep has `cargo_audit: skipped` | P0 for v1.0 |
| RustSec fix (h2 ≥0.4.16, rustls ≥0.23.46) | (untracked) | Nightly run 39945535807 security-audit failure; `Cargo.lock` pins h2 0.4.15 and rustls 0.23.40 | P1 |
| Release-blocker rows for red CI, RustSec and the failed v1.0.0 release | release-blockers.md:25-44 (only RB-007 open) | Not tracked anywhere | P1 |
| Plan to retire or consolidate the TS mirror | non-duplication-policy.md (requires ADR and sunset) | `docs/adr/` has only 0001 and 0002; no roadmap item exists | P1 |
| spanda-reference.md regeneration (`@policy`, export trait, typed enums) | roadmap-codebase-audit-2026-06.md:53 (deferred P1) | 0 `@policy` mentions in `docs/spanda-reference.md`, although v1.0.0 made `@policy` the only syntax | P1 |
| SDK 0.6.0 bump and publish | versioning.md:13 | `git diff npm-sdk-v0.5.9..HEAD` shows 6 SDK files changed (programSource), but all manifests are still 0.5.9 | P2 |
| Generics: type bounds, `where` clauses, trait/enum generics | feature-status.md:204 | Parser rejects them (`crates/spanda-parser/src/lib.rs:~3330-3362`) | P2 |
| Self-hosting compiler | ROADMAP.md:184 (Future) | `examples/self_host` holds only lexer_keywords.sd and word_tokenizer.sd | P3 |
| Production verify (5+ profiles), hardware adapter codegen | ROADMAP.md:252-253 (Future) | No implementing crate | P3 |
| Full world model / fusion | ROADMAP.md:211; feature-status.md:173-177 | Parser block only (`spanda-parser/src/lib.rs:3988`) plus a minimal belief buffer | P3 |
| Production ledger adapters | feature-status.md:175 (Planned) vs ROADMAP.md:1344 (Out of scope) | Only `MockLedgerBackend` exists (`crates/spanda-audit/src/backend.rs:350,480`) | Decide scope |
| ROS2 production adapter | feature-status.md:173-177 | Planned | P3 |
| docs/solutions pages for SAR, Healthcare, Critical Infra, Transportation, Space, Research | docs/solutions/README.md:42 | Pages missing | P3 |

---

## 3. In progress / partially done

| Item | Source | Current reality | Status |
|---|---|---|---|
| Enterprise field soak (30 days) | organizational-gates.md:91 "In progress since 2026-06-29" | `.spanda/` is gitignored. The main checkout has no `.spanda/field-soak-start.txt` (only under `.spanda.bak.ci-test/`), so the gate fails with "missing soak start file". No logs or incident records exist | Stalled; no evidence |
| Entity Mesh field pilot | organizational-gates.md:92 | Start file 2026-07-09, but no weekly smoke logs (entity-mesh-field-pilot.md:30). Promoted to Stable one day after starting (`CHANGELOG.md:140`) | Stalled |
| RB-007 / #51 | release-blockers.md | Issue OPEN, last updated 2026-07-04 | Open |
| v1.0.0 release | ROADMAP.md:1278 | Release run 29113538849 failed; no installers produced | Broken |
| CI green on main | organizational-gates.md:96 says "Met" | CI Fast failing 4×; Integration skipped 5× | Regressed |
| VS Code Marketplace listing | vscode-marketplace-publish.md:8-14 ("2026-07-09", Blocked by scanner) | ROADMAP labels it five different ways (:184, :560, :1189, :1206, :1265) | Blocked; 5 months stale |
| Native codegen, device pool, RBAC promotion | organizational-gates.md:98 | Partial, yet native is already the default runtime (§5) | Partial |
| Desktop release with the honesty pass and Demo mode | control-center-versioning.md:7 (0.6.3) | db0a1c82 and 3922dcbb changed `packages/web/src` with no desktop bump. No `desktop-v0.6.3` tag exists; only desktop-v0.4.2 and desktop-v0.5.0 do | Unreleased |
| SDK gRPC coverage | feature-status.md:37 "gRPC parity — Stable" | Server 176 RPCs; Rust SDK 94; TS 10 and Python 10 (mesh only, Python uses a hand-rolled codec). The TS proto copy has no sync check | Partial |
| Promotion gates never run by CI | feature-status.md:41, :54, :158, :315; plugins.md:98 | Not in any workflow: `hri_`, `plugin_` and `cognitive_resilience_stable_promotion_gate.sh`, plus `spatial_computing_smoke.sh`, `plugin_system_smoke.sh`, `sensor_pipeline_golden_path.sh`, `adas_automotive_sensors_smoke.sh`, `adapters_vehicle_io_golden_path.sh` and `bundled_trust_smoke.sh` | Unverified Stable |
| Native golden path | feature-status.md:138 | `scripts/llvm_golden_path.sh` runs only nightly (`ci-nightly.yml:79-80`), and nightly is disabled | Ungated |
| Smart Spaces vendor transports | ROADMAP.md:1023 (Stable) | All 12 dependency packages are "(stub)" (24 of 92 registry packages overall). Live I/O is env-gated in `crates/spanda-providers/src/iot_live.rs` | Experimental in practice |

---

## 4. Doc drift and overclaims

### 4a. Release and version drift (high)

**Current release.** ROADMAP.md:7-11, README.md:32, release-readiness.md:3, feature-status.md:3/31, versioning.md:109-113, roadmap-codebase-audit-2026-06.md:4/10 and organizational-gates.md:1 all say v0.7.0. The actual tag and workspace version are **1.0.0**.

**Version numbers out of step across manifests:**

| Component | Documented / expected | Actual |
|---|---|---|
| Root `package.json` | Workspace stream (versioning.md:12) | 0.5.0 (also 0.5.0 at both the v0.7.0 and v1.0.0 tags) |
| Desktop app | Lockfile records 1.0.0 (`package-lock.json:3668-3670`) | 0.6.3 in desktop `package.json` |
| Desktop tag | `desktop-v0.6.3` (README.md:260, desktop-release-runbook.md:6, versioning.md:113) | Tag does not exist |
| v0.3.0, v0.4.0, v0.6.0, v0.6.1, v0.6.2 | CHANGELOG sections exist | No tags |
| SDK version | ROADMAP.md:143, :555 say 0.5.8 | 0.5.9 (ROADMAP.md:11 itself says 0.5.9) |
| SDK publication | ROADMAP.md:486 "PyPI/npm Pending" | Published (tags exist) |
| Registry packages | ROADMAP.md:581, :1222, :1263 and website/platform.html:68 say 89; platform-maturity-roadmap.md:193 says 91 | **92** |
| gRPC | ROADMAP.md:554 and enterprise-operations-roadmap.md:97/674/743/822 say 139 RPCs / proto 1.0.9; feature-status.md:237/297 say 174 / 1.0.15 | **176 RPCs / 1.0.17** (`crates/spanda-api/src/grpc_policy.rs:9`) |
| Bundled demos | ROADMAP.md:557, :1223 say 9 | About 30+ distinct demos in `demo_cli.rs`; bundle has 46 of the 56 showcase entries |
| Public website | website/roadmap.html:42 says "Current release v0.4.0"; :49 lists CC Stable as "Next" | Last touched 2026-07-08 |

**Stale dates and windows.** ROADMAP "Last audited 2026-07-09", the "post v0.6.3" heading (:1179) and the "Shipped (v0.6.3)" table (:1211-1222). Also platform-maturity-roadmap.md:20 (2026-07-02), tier-3-priority-plan.md:16 (P0 "Ship v0.5 beta"), feature-status.md:352 "Known limitations (v0.6.3)", and the honesty-audit follow-up promised at :336-349 that never happened.

**CHANGELOG structure.** A second `## [Unreleased]` block sits at :2320. There are duplicate `### Changed` headings (:10, :55). The [1.0.0] section references "release-readiness for v0.7.0" (:144). CHANGELOG.md:883-884 still names `agriculture_smoke.sh` as the job, which has been replaced.

### 4b. Tier contradictions

| Feature | Says Stable | Says Experimental / Planned |
|---|---|---|
| LLVM / execution path | feature-status.md:138, :172 ("primary"); CHANGELOG.md:122 | ROADMAP.md:206/208, feature-status.md:214/271/357, known-limitations.md:12-13 (interpreter primary) |
| LSP, N-API | ROADMAP.md:178, :214, :560 | feature-status.md:145, :258, :260 |
| Twin / Replay | ROADMAP.md:245, :247 | feature-status.md:130-131, :231 |
| Trust / Risk / Certification | ROADMAP.md:288-297, :434 | ROADMAP.md:242, :249, :251 (same document) |
| Policy engine / threat model / tamper | feature-status.md:162, :164, :317 | ROADMAP.md:433-436, policy-engine.md:3/59-62, threat-modeling.md:3 |
| Readiness forecasting | ROADMAP.md:296, :510; feature-status.md:106 | ROADMAP.md:464; feature-status.md:285 (Planned) |
| WASM playground / marketplace | ROADMAP.md:536, :524 | ROADMAP.md:562, :587 |
| Secure-boot attestation | feature-status.md:164 | ROADMAP.md:242 |
| Cognitive & Resilience | ROADMAP.md:399; CHANGELOG Unreleased | ROADMAP.md:1285 ("Beta tab"); audit doc :73 |
| Generics | ROADMAP.md:166; feature-status.md:204 | Parser error text: "Experimental generics" |
| Admin console | All rows under it marked Stable | Heading "planned (not yet shipped)" at ROADMAP.md:492; "shipped (experimental)" at :489 |
| Ledger | — | ROADMAP.md:591 says "community only", but official `spanda-ledger` is in registry/index.json:898 and used by the Defense blueprint (:924) |

### 4c. Overclaims (the Stable label is not backed by the code)

- **`spanda demo spatial` (Stable HRI) always fails.** `repo_root()` prefers the bundled root (`crates/spanda-cli/src/demo_cli.rs:24-26`, :47-49), but `scripts/sync_bundled_examples.sh:43-52` copies only adas and smart-spaces. `require_file` then exits 1 (:151-157, :1430-1436).
- **Device discovery (Stable) adds made-up devices to the live registry.** When a non-subnet transport is requested and nothing answers, it returns a "stub" match marked reachable (`crates/spanda-config/src/discovery_transport.rs:71-160`). `ingest_discovery_matches` (:319-330, via `handlers.rs:1525-1545`) registers it without filtering. The default transport list is subnet only.
- **Secure-boot attestation in the OTA agent is trust-on-env.** `SPANDA_ATTESTATION_VERIFIED=1` is enough to mark it verified (`crates/spanda-ota/src/agent.rs:180-199`). Real verification code exists in spanda-tamper (`tpm.rs`, `remote_attestation.rs`), but the OTA path does not call it.
- **"AI-assisted development" (Stable, ROADMAP.md:264)** is three fixed templates. The LLM path only runs when `SPANDA_LLM_ENDPOINT` is set (`crates/spanda-generate/src/generate.rs:1, 19-43`).
- **Hosted Twin Cloud.** "RBAC + tenant scoping — Shipped" (hosted-twin-cloud.md:105) overclaims, because read endpoints require no login (§5). The "Shared Control Center" multi-tenant mode (:31; deploy README:25) is not supported: `handlers.rs:172` rejects any key whose tenant differs from the instance tenant.
- **Demo mode / honesty pass.**
  - The toggle is client-only and defaults to ON (`packages/web/src/useControlCenterDemoMode.tsx:25-34`).
  - Turning it off removes catalog examples in ResilientAutonomyPanel only. SmartSpaces, Adas and SolutionDomain panels just change the notice text and still show the readings.
  - The server still returns seed readings tagged "simulated" (`crates/spanda-api/src/smart_spaces_panels.rs:233-237`), with no flag to suppress them.
  - The docs promise at control-center.md:1147 is therefore too strong.
- **TS mirror parity.** CONTRIBUTING.md:149-150 says the mirror should stay in parity and feature-status.md:201 lists "Rust authoritative; TS mirror", but the TS compiler rejects examples the docs present as valid:
  - all 5 `examples/security/*.sd`
  - `esp32_sensors.sd`
  - `decision_tree_options.sd`
  - `gps_loss_full_stack.sd`

  The figure of 61/319 rejected could not be reproduced here, because no Rust binary is built in this worktree *(lower confidence)*.
- **"Requires built native CLI" for LSP (feature-status.md:145).** Definition, rename and symbol hover come only from the monorepo tsx helper and are switched off in marketplace builds. The Rust CLI has no symbols command.
- **OpenAPI completeness.** The parity test checks a hand-kept route list (`tests/openapi_parity_tests.rs:1`). Three routed endpoints are undocumented: `/v1/decisions/escalations`, `/v1/decisions/mesh` and `/v1/decisions/mesh/conflicts` (`handlers.rs:459, 470, 473`).
- **Two Python SDKs with the same name.** Both are `spanda-sdk` 0.5.9 with import package `spanda_sdk` (`packages/sdk-python`, `sdk/python`).
  - Several docs send users to the legacy one: getting-started.md:952-956, control-center.md:1213-1221, pillars/developer/README.md:25.
  - The legacy client has OTA, drift and SRE methods that the canonical Python, TS and Rust SDKs lack.

### 4d. Architecture-doc drift

- **"Zero waived upward edges"** is claimed in layered-architecture.md:58-59, dependency-rules.md:70-71/89, architecture-waiver-burn-down.md:15/168 and platform-architecture.md:179. In fact `scripts/architecture-manifest.yaml:344-357` has 4 waivers, none with the required ticket, and the validator does not check for tickets.
- **Crates missing from the layer and ownership docs.** 8 crates (autonomy, governance, plugin, recovery, entity-mesh, risk, twin-cloud, whatif) are absent from layered-architecture.md and module-ownership.md. `crates/README.md` omits 30 crates and links 22 READMEs that do not exist.
- **Dependency graph artifact.** `docs/architecture-dependency-graph.dot` is from 2026-06-29 (471 edges vs 490 actual, and new crates missing). dependency-rules.md:181 says 399/75.
- **spanda-core usage.** crates/README.md:8-15 and layered-architecture.md:180 say no first-party app uses spanda-core, but spanda-node does (`crates/spanda-node/Cargo.toml:12`).
- **Package-first rule.** dependency-rules.md:127 and layered-architecture.md:213 say ROS2 and MQTT belong in registry packages. They are core workspace crates, and no ADR records an exception.
- **Smaller doc errors:**
  - architecture.md:181 says the interpreter runtime is "21 modules / 10.7k LOC"; it is actually 34 files / 14.5k.
  - compiler-backend-roadmap.md:17-18 names spanda-core as the authoritative crate and says the playground uses the TS mirror; the playground actually uses the Rust WASM build.

---

## 5. Architecture assessment

### Sound

- **Layering is enforced.** There is a machine-checked manifest (`scripts/validate_architecture.py --check-manifest-sync` passes), 490 production edges, no cycles, and manifest membership matches the workspace.
- **Pluggability by design.** Trait boundaries exist (`SharedDecisionRuntime`, the OnceLock runtimes), and the package/registry model keeps official packages consistent: index.json, packages/registry and registry/packages all have 92 entries.
- **Interface surfaces line up.** The SDK REST paths all exist on the server, and the server implements every RPC in the proto.
- **Runtime crates are hygienic.** spanda-interpreter has 0 non-test unwraps, and spanda-safety and spanda-hal have none either.

### Wrong or risky, ranked by impact

| # | Problem | Evidence | Recommendation | Impact / Effort |
|---|---|---|---|---|
| 1 | **Hosted auth can be forged** | Pepper falls back to the state dir and the JWT secret falls back to the pepper (`crates/spanda-security/src/api_key_hash.rs:11-15`, `session_token.rs:41-43`). The hosted Helm, k8s, compose and Dockerfile manifests set `STATE_DIR=/var/lib/spanda` with a 0.0.0.0 bind and no secrets, so anyone can mint an administrator token | Refuse to start on a non-loopback bind without `SPANDA_SESSION_JWT_SECRET` and `SPANDA_API_KEY_PEPPER`, or generate and persist a random secret on first boot. Add both to `secret.yaml` and `.env.example` | Critical / S |
| 2 | **Twin Cloud reads require no login; OIDC flaws** | `twin_cloud.rs:26-48` checks no ctx, and `/v1/twins` is missing from `is_sensitive_read` (`auth_handler.rs:60-90`). In OIDC (`control_center_extras.rs:316-620`): the state check is skipped once state is cleared; the verifier is `skip_serializing`, so PKCE is broken; the callback ignores `enabled`; `client_secret` is stored in plaintext | Require authenticated, tenant-matched ctx on Twin Cloud reads. Keep per-flow state and verifier with a TTL. Encrypt the secret with the existing vault. Validate the id_token | High / S-M |
| 3 | **Default runtime is Experimental native and bypasses enforcement** | `ExecutionRuntime::Auto` is the default (`execution_runtime.rs:9-11, 41-43`); `default=["llvm"]` (`spanda-cli/Cargo.toml:98`). `try_run_native` (`spanda-driver/src/native_run.rs:27-134`) skips `enforce_certification`, policy, kill-switch, record and twin-export, ignores the module registry, returns zeroed state/telemetry/trace, and writes to a fixed `cwd/target/spanda-native/…`. No test covers it | Default to `Interpreter` until promotion, **or** force interpreter fallback whenever any enforce, record, twin, inject or persist option or a module registry is set. Use a per-run temp dir. Add driver tests and run the native golden path in CI Integration | High / S-M |
| 4 | **TS mirror is an ungoverned second implementation** | `src/`: 123 files, ~56.5k lines, ~9k of them platform-service ports. Regex semantics differ: TS replaces first match only, keeps captures in split, and accepts backrefs/lookaround (`src/regex.ts` vs `crates/spanda-regex-lang/src/lib.rs:76-99`). Readiness weights differ (`src/readiness.ts` vs `crates/spanda-readiness/src/engine.rs:233-239`), and OperationsPanel's local Evaluate shows TS scores. Recovery heuristics exist three times. Telemetry store schema differs (no `platform` kind in TS, missing indexes, no version). The TS CLI delegates `run` only with `--json` (`src/cli/index.ts:~752-765`). Golden test cannot fail because try/catch swallows expect (`tests/golden/rust.test.ts:13-29`). N-API bindings are unused (`src/rust-bridge.ts` spawns the binary instead) | Write an ADR: freeze TS feature work, move consumers onto `@spanda/native` and WASM (add readiness, recovery, symbols and telemetry exports), then delete `src/` modules in stages behind a real differential test. Fix the golden test now | High / L |
| 5 | **Global Mutex serializes the API** | `SharedState = Arc<Mutex<…>>` (`crates/spanda-api/src/state.rs:207`), held for the whole request (`server.rs:~170`) including blocking OIDC HTTP calls. gRPC locks the same mutex. Thread-per-connection with no cap (`server.rs:143-147`). Conflicts with the 99.9% SLA target (hosted-twin-cloud-product.md:43) | Narrow lock scope: do I/O outside the lock, or split the state into separate stores. Cap connections | High / M |
| 6 | **providers → plugin waiver comes from an unnecessary feature gate** | `spanda-providers/Cargo.toml:17` enables `api-host` only to reach `provider.rs` (41 lines, no api-host needs). This pulls 9 L4 crates into L3 | Ungate `pub mod provider` in `spanda-plugin/src/lib.rs:18-19`, drop the feature, delete the waiver | Med / XS |
| 7 | **Interpreter (L2) calls decision and autonomy globals directly** | `runtime_decision.rs:7-10`, `run.rs:210`, `runtime_kill_switch.rs:121` call into LazyLock statics. This transitively pulls in governance (L4) | Extend the `DecisionRuntime` trait and add an `AutonomyHooks` port in spanda-runtime. Inject from the CLI and API. Drop 2 waivers | Med / S |
| 8 | **spanda-decision mixes layers** | Fleet (L3) needs consensus types from a crate that depends on governance (`spanda-fleet/Cargo.toml:17`; `mesh.rs:16, 83`) | Split into `decision-core` (L3: CompetingDecision, resolve_conflict, nonce registry) and an L4 audit/report crate | Med / M |
| 9 | **spanda-runtime is a grab-bag** | 13k LOC, 52 modules, 7 global `OnceLock<Arc<dyn…>>` slots; 39 crates depend on it. Includes wire_crypto (aes-gcm) and a 1,511-line providers/registry.rs | Extract a `spanda-runtime-ports` crate holding only traits. Move wire_crypto, providers/registry and the recovery/health types to their owners. Replace globals with a RuntimeContext injection | Med / L |
| 10 | **Services re-parse source** | readiness, security, generate, capability and fleet have lexer/parser production deps, against the "Service owns parsing" anti-pattern (dependency-rules.md:62). readiness is the L4 hub (17 of 62 intra-L4 edges) | Entry points take `&Program`; the driver compiles. Add a validator rule banning lexer/parser deps in L3/L4 | Med / M |
| 11 | **Overlapping concept families** | governance/compliance/policy/certify have parallel compliance and policy models with no edges between them (`spanda-governance/src/validate.rs:16-41` vs `spanda-compliance/src/profiles.rs:14`, `evaluate.rs:18-27`). trust/score/risk/assurance/whatif/estimate are tiny composites over the same inputs; score and risk are each under 400 LOC with a fan-in of 2 | ADR with one owner per concept. Merge score, risk, whatif and estimate into assurance, or into one `spanda-scoring` crate | Med / M |
| 12 | **Duplicated compile→verify→"compatible" logic** | Lives in the spanda-core facade (`hardware_verify.rs:10-35`) and is repeated in spanda-wasm (`lib.rs:201-215`), `demo_cli.rs:471`, and spanda-config (`integration.rs:127-149`) | Move it into spanda-driver or spanda-hardware. Keep spanda-core as re-exports only, reclassified as interfaces | Low-Med / S |
| 13 | **Transport backends hard-wired** | routing and providers depend on all of mqtt, ros2, dds and websocket | Use a `Vec<Box<dyn TransportAdapter>>` registry with cargo features, or document the exception in an ADR | Low / M |
| 14 | **Oversized files and crates** | `spanda-parser/src/lib.rs` 11,368 lines; `spanda-typecheck/src/checker.rs` 7,907; `spanda-cli/src/main.rs` 3,216; `spanda-api/src/handlers.rs` 2,466. cli + api + interpreter + runtime = 28% of 240k Rust LOC. No size governance | Split the parser by grammar area and the checker by pass. Use per-domain API and CLI modules. Add a soft LOC ceiling with an allowlist | Med / M-L |
| 15 | **Validator blind spots** | Dev-deps are not tracked (compiler crates dev-depend on spanda-driver). spanda-rt is misclassified as compiler. The CLI is double-keyed in the manifest (`spanda-cli` and `spanda`, lines 139-140) | Move cross-layer tests into a tests crate. Fix the classifications. Generate the docs and `.dot` from the manifest in CI | Low / S |

---

## 6. Code health highlights

**Good**
- Only 2 TODO markers in the whole repo, and no `todo!`/`unimplemented!`.
- `Cargo.lock` passes `--locked`, and no `node_modules` is committed.
- The CI job tables in `docs/ci-architecture.md` match the workflows.

**Problems**
- **Tests that cannot fail or do not exist.**
  - The golden Rust test swallows its own assertion errors (`tests/golden/rust.test.ts:13-29`).
  - `tests/parity-ts.test.ts` never compares against Rust.
  - 12 crates have zero tests: ast, runtime-host, transport-mqtt, transport-dds, transport-websocket, concurrency, node, wasm, codegen, debug, regex-lang, error.
- **Stub data reported as success.** `src/providers/package_dispatch.ts:157-216` returns GPS 37/-122 and an MQTT "ok" to "/topic" through `finish(false)`, with no simulated marker. Rust reads the sensor hub first (`package_stubs.rs:276-298`).
- **Script-generated comment noise.**
  - About 4.2k "Caller-supplied" lines in 260 `.rs` files, about 1.4k in 71 `.ts` files, and 845 narration comments.
  - Some generated examples reference paths that do not exist (`spanda-cli/src/main.rs:450-470`).
  - The 6 generator/repair scripts under `scripts/` are not in CI.
  - Duplicate doc blocks appear in `src/regex.ts` and `src/rust-bridge.ts`.
- **Dead code.** A 1,926-line legacy `crates/spanda-api/src/static/control-center.html` is unreachable but still compiled in, with hardcoded `tower-demo`/`home-demo` IDs. test-plan.md:60 still points at it.
- **Web auth gaps.** Panels use bare `fetch()` with no auth headers in 40 files; `DecisionsPanel.tsx:42-56` silently shows empty data when reads require auth.
- **Two native-binary resolvers disagree.** `src/rust-bridge.ts` and `packages/lsp/src/server.ts` resolve the binary differently; the TS CLI ignores `SPANDA_CLI_PATH`.
- **Unwrap lint.** No `[workspace.lints]`; spanda-cli has about 156 unwraps.
- **Repo weight.** Content-hashed UI build outputs are committed (`spanda_wasm_bg-*.wasm` 4.2 MB, `control-center-*.js` 480 KB), so every UI rebuild grows git history. `assets/image` is 12 MB.
- **Docs sprawl.**
  - 441 markdown files.
  - 44 top-level docs are not in the index (for example 12 `stable-hardening-*.md`).
  - `debugger.md` and `language-capabilities-audit.md` are orphaned.
  - Some families overlap: damage-risk vs damage-risk-model, 4 Twin Cloud docs, and 9 `*roadmap*.md` files.
- **Script and workflow hygiene.**
  - `scripts/ci-fast.sh` does not match CI: it skips docs validation and `npm ci`.
  - release-bump.yml:4 references a workflow name that does not exist.
  - `verify-sdk-publish.yml` and `sdk-publish-verify.yml` have confusingly similar names.
  - About 52 of 192 scripts are unreachable from CI *(lower confidence)*.
- **docs-site.** Uses `create-missing = true`, so a local `mdbook build` without the sync script silently creates stub pages. CI already runs the sync.

---

## 7. Recommended next actions (ordered)

1. **Close the forgeable-auth hole now.**
   - Require explicit JWT and pepper secrets on non-loopback binds; add them to the Helm, k8s, compose and `.env` templates.
   - Require login on `/v1/twins` GETs and add `/v1/twins` to the sensitive-read list.
   - Fix the OIDC state, PKCE verifier and `enabled` checks.

   Files: `crates/spanda-security/src/{api_key_hash,session_token,auth_handler}.rs`, `crates/spanda-api/src/{twin_cloud,control_center_extras,auth_routes}.rs`, `deploy/twin-cloud-hosted/*`.
2. **Get main green.** Fix the CI Fast lint-rust failure (run clippy with `-D warnings`). Run `cargo update -p h2 -p rustls`. Re-enable the CI Nightly workflow and confirm Integration runs on main. Change organizational-gates.md row 5 to "Not met" until it passes.
3. **Decide what 1.0.0 means and record it.**
   - Either fix and re-run the failed Release job and declare 1.0.0 a semver bump for a breaking change while positioning stays beta, amending organizational-gates.md:30/100-101;
   - or retract the tag and use 0.8.0.

   Then update README:32, ROADMAP:7-11, release-readiness, feature-status:3, versioning.md, the website, and root `package.json` (0.5.0).
4. **Make the execution path safe.** Default `ExecutionRuntime` to Interpreter, or force interpreter fallback whenever enforce, record, twin, inject, persist or a module registry is set. Add driver tests for `run_with_source_dispatch`. Run `llvm_golden_path.sh` in CI Integration. Use a per-run temp dir in `native_run.rs:50-51`.
5. **Track the real blockers.** Add rows to release-blockers.md (CI red, RustSec, release failure, auth findings) with issues. Update #51 with the actual soak and audit status. Restore `.spanda/field-soak-start.txt`, or mark both soaks "stalled". Require a signed audit sign-off artifact in the promotion gates.
6. **Run one honesty and reconciliation pass on tier labels.** Pick one tier per feature across ROADMAP, feature-status and the topic docs (§4b). Fix the stale counts (92 packages, 176 RPCs / 1.0.17, SDK 0.5.9, demo list). Rename the admin-console heading. Downgrade or qualify Smart Spaces, AI generate, attestation and Demo-mode claims. Better still, generate the counts from the code in a docs-consistency check.
7. **Fix the broken Stable demos and gates.** Bundle `examples/solutions/spatial-computing`. Stop ingesting discovery stub matches, or make stubs opt-in. Wire the hri, plugin and cognitive_resilience promotion gates and their smokes into ci-nightly.
8. **Write the TS-mirror ADR and freeze it.**
   - Fix `tests/golden/rust.test.ts` and add a real Rust-vs-TS differential test.
   - Make TS `run`/`sim` delegate to Rust whenever the binary exists.
   - Expose readiness, recovery, symbols and telemetry through `spanda-node` and `spanda-wasm`, and move OperationsPanel and the LSP onto them.
   - Align the regex semantics now.
9. **Quick architecture wins.**
   - Ungate `spanda-plugin::provider` (removes 1 waiver).
   - Route interpreter decision and autonomy calls through injected traits (removes 2).
   - Give the remaining waivers ARCH tickets and make the validator require them.
   - Regenerate the `.dot` file, layered-architecture.md, module-ownership.md and crates/README.md from the manifest.
10. **Consolidate duplicates and release the pending surfaces.**
    - Merge `packages/sdk-python` into `sdk/python`, port its OTA, drift and SRE methods, and fix the 4 doc references.
    - Bump the SDK to 0.6.0 and publish.
    - Cut a desktop release that includes the honesty pass.
    - Regenerate spanda-reference.md for `@policy`.
    - Narrow the API mutex scope.
    - Then start the larger refactors: split spanda-decision, the spanda-runtime ports crate, and the scoring/governance concept merges.
