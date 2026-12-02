# Surplus & Gap List — machine-readable synthesis

> Updated 2026-12-02 for the post-payment-removal product boundary.
> Audience: an AI coding agent picking up follow-up work on this repo.
> Dense, declarative, file:line-oriented. Not prose for a human skim-reader —
> see `docs/ASSESSMENT.md` / `README.md` for that framing.
> Status tags: `[DONE]` `[BLOCKED:build]` `[BLOCKED:consent]` `[BLOCKED:decision]` `[OPEN]`
>
> **Product-boundary note**: On 2026-12-02 the payment functionality was removed by
> product decision. bearer tokens, escrow, streaming payments, mint integration,
> BDHKE implementation plans, sats conversion, and payment-rate CLI flags are out of
> scope. Older git history and dated research documents may mention them, but they
> must not be reintroduced without a new explicit user decision.

---

## 0. Precondition every item below depends on

`[BLOCKED:build]` Some previous execution environments could not run
`cargo build`/`test`/`clippy` because `static.crates.io`/`crates.io` returned HTTP 403
through the egress proxy. That constraint is environmental, not a repository invariant.
**At the start of each session, run one build/test probe.** If cargo works, use the compiler
normally. If cargo cannot fetch dependencies, every code change must be marked
“compiler-unverified” in `CHANGELOG.md` and the commit message, with manual type/borrow/
reference review as the only substitute. Do not poll repeatedly.

Expected local gates when cargo works:

```bash
cargo build
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

---

## 1. GAPS (不足) — missing functionality, ranked by what blocks what

### 1.1 No real cryptography for transport or attestation `[BLOCKED:build]`
- `src/core/confidential.rs` `build_evidence_signature` — TEE attestation
  “signature” is an honestly-prefixed `unverified-digest:` blake3 digest, not a real
  NVIDIA NRAS/RIM/OCSP-verified chain.
- `src/core/pair.rs` — Noise XX/IK is a `HandshakeState` enum with no actual key
  exchange. `x25519-dalek`/`aes-gcm`/`snow` are not dependencies.
- Real implementations need new vetted dependencies (`snow` or libp2p's Noise stack),
  so they are blocked in environments where crates cannot be fetched.

### 1.2 No real P2P I/O `[BLOCKED:build]`
- `src/core/pair.rs` — mDNS/Bluetooth/DHT discovery and the Noise handshake are pure
  state machines. Zero sockets are opened anywhere in `core::pair`.
- `main.rs::run_pair` never performs real peer discovery or handshakes; it reaches a
  deliberate `capability_boundary!` that says the state machine works and real I/O is next.
- No NAT traversal (AutoNAT/DCUtR/relay) exists. This is the largest functional gap.
- `docs/P2P_IMPLEMENTATION_READINESS.md` is the current runbook; it compares libp2p
  and Iroh and sequences mDNS → Noise → NAT traversal.

### 1.3 No inference execution engine `[OPEN, foundational]`
- There is no binding to llama.cpp, mistral.rs, Candle, vLLM, or any other engine.
  `llama` hits in the repository are model-name strings, not an execution backend.
- `ExecutionPlan` can describe a plan, but no component executes it. This is the only
  core product capability for which not even a placeholder type exists.
- `docs/FIRST_PRINCIPLES_AUDIT.md` §8 derives the minimum sufficient implementation;
  `docs/RESEARCH_UPDATE_2026-08.md` §2 recommends mistral.rs under the current
  dependency/MSRV constraints.

### 1.4 No proof-of-execution / verification engine `[OPEN, depends on §1.3]`
- `src/core/intent.rs` `VerificationLevel` exists as an enum, but nothing implements it.
- Verification cannot meaningfully start before §1.3 because there is no inference output
  or execution trace to verify.
- `docs/RESEARCH_UPDATE_2026-08.md` §1 must be read before choosing a method:
  Hollow-LLM shows that output-correctness-only schemes can be defeated when the
  verifier cannot observe the weights; acceptance criteria need evidence about the
  computation actually invested, not only output agreement.

### 1.5 TEE privacy claim doesn't match the “idle GPU” supply story `[OPEN, product decision]`
- README's privacy promise is true only for NVIDIA Hopper/Blackwell+ GPUs with
  Confidential Computing. Most consumer idle GPUs do not support CC.
- Partial mitigation exists: `src/core/intent.rs` refuses to route
  `Privacy::ConfidentialCompute` intents to unverified/non-TEE peers. But the underlying
  attestation chain is still a placeholder (§1.1).

### 1.6 Persistence is checkpoint-only, not WAL `[OPEN]`
- State is saved at coarse CLI boundaries rather than after every important transition.
- This is currently tolerable because real network/job execution is not wired, but it
  becomes a correctness issue once long-running lending/borrowing sessions exist.

### 1.7 Several `format_*` functions are not surfaced to any verb `[OPEN, product/UX decision]`
- `format_confidential`/`format_plan`/`format_session`/`format_session_list`/`format_config`
  exist and are tested; only `format_pair` is called from `main.rs`.
- No `rope status`-style verb exists. Adding one is a product decision because it conflicts
  with the strict 4-verb minimalism principle.
- Related QR/TOFU counters in `pair::PairStats` are tested but not displayed.

### 1.8 CI defined but not activated `[BLOCKED:consent]`
- `.github/ci.yml.disabled` contains a pipeline but is not in `.github/workflows/`, so
  GitHub Actions does not run it.
- Moving it activates a pipeline with potential access to repository secrets. Do not move
  it without explicit human consent.

---

## 2. SURPLUS (過剰) — code/commitments beyond what's currently backed by use or roadmap

### 2.1 Removed by the 2026-12-02 payment removal `[DONE — do not re-add]`
- `src/core/ecash.rs` — Cashu-shaped bearer token wallet, escrow, streaming payment
  state machines, persistence, formatting, and 39 payment tests.
- `src/net/cashu_mint.rs` and `src/net/mod.rs` — Cashu mint HTTP/DTO/translation layer
  and 23 payment/mint tests (6 of them `http`-feature-gated).
- `core::sats_to_usd` and its unit test.
- CLI `--budget` / `--rate` payment wiring and all `EcashManager` construction/persistence.
- `tokio`/`reqwest` optional dependencies and the `http` feature, whose only purpose was
  the mint client.
- `docs/CASHU_BDHKE_IMPLEMENTATION_READINESS.md` — implementation runbook for a now
  out-of-scope payment primitive.

### 2.2 Confirmed surplus, kept anyway (deliberate — do not delete without re-reading the reasoning)
- `intent::Intent::with_region` — currently unused setter, but it is the only setter for
  `RegionConstraint`, which energy/carbon-aware routing research expects to use.
- `pair::CapabilityChallenge` and proof-of-capability helpers — unreachable from the CLI,
  but they are a direct precursor for establishing trust in unknown peers. Keep as a
  reserved, tested API unless a product decision replaces the trust model.
- `session` capability-token machinery — partially unused by the CLI but security-relevant
  for future real execution.

### 2.3 `session.rs` local process-management cluster — ambiguous `[BLOCKED:decision]`
- A cluster of `SessionManager`/panic-stop related functions is not reached by the current
  4 verbs. It is not obviously part of the pure lending state machine, but it may become
  relevant once real execution exists.
- Do not delete merely because call count is zero; make an explicit product/architecture
  decision when the inference execution layer is designed.

### 2.4 Fixed cost-estimation model inside `intent` `[OPEN, non-payment planning residue]`
- `intent` still estimates computational cost in USD-shaped units for planning and
  comparison. This is **not a payment rail** and does not move money, but its numeric
  prices are static approximations.
- It was retained to avoid changing the behavior of the core `intent` planner during the
  payment-removal lane. If the product wants cost to mean resource cost rather than money,
  rename/rework it in a separate deliberate change.

---

## 3. Cross-reference: what's actually reachable from the 4 CLI verbs today

- `rope` (no args): `first_run` orchestration, `pair` state loading/saving, `confidential`
  state loading/saving, demo intent construction, local simulated haiku display.
- `rope pair`: `pair` accept-mode update, `session` waiting-state creation, formatting,
  persistence. No real sockets.
- `rope run`: `intent` construction/resolution/formatting, provider feasibility checks,
  persistence. No real inference execution.
- `rope earn`: `pair` state update, `session` waiting-state creation, persistence.
  No listener, rate, payment, or settlement path.

The payment manager and mint client are gone rather than merely unreachable.
