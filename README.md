# diu-kernel

**Independent verification of computational and AI-generated scientific claims.**

`diu-kernel` is the open core of **DIU OS** (Decentralized Intelligent Universe
Operating System). It holds the invariants every model (gene), run, claim and
export must satisfy. With this crate alone, without our service, anyone can recompute
the data, criterion and evidence digests of a DIU OS export and the outcome of its run
(see "Recheck an export" below).

**License:** Apache-2.0 (ADR D-124). **Norm:** ADR D-123 (Kernel & Userland), D-131
(criterion before execution), D-137 (status vocabularies).
**Digest:** RFC 8785 (JCS) → SHA-256 → lowercase hex.

## What the kernel proves, and what it does not

It proves that a result was **computed correctly** from a declared model, declared
inputs and a bar declared **before** the run. It does **not** prove that the model
is adequate to the world (K-4: verification ≠ validation). A `PASS` is relative
to the stated bar, never a verdict on nature.

## Modules

| Module | Contract |
|---|---|
| `digest` | `canonical_digest()` — RFC 8785 JCS → SHA-256 → hex. The client never supplies a digest. |
| `manifest` | Module manifest (D-113): identity, engine binding, typed ports, epistemic ceiling, provenance and, since 0.5.0, `fit_domain`. Field names are the contract. |
| `criterion` | The acceptance criterion an experiment declares before it runs (D-131) and `evaluate()`, which yields one SVVRE outcome: `PASS` `PARTIAL` `FAIL` `INCONCLUSIVE` `NOT_APPLICABLE`. A missing bar is never a passed bar. `evaluate_fit()` (0.3.0) judges a fit's diagnostics: no measurement (`fit.converged`, finite `fit.r_squared`, `fit.within_bounds`) → `INCONCLUSIVE` before the bar is read (D-108 A3). Since 0.5.0 also `fit.stalled = 1` with `fit.gradient_norm = 0` (the solver saw no change in the model) → `no_gradient`, no measurement (D-143). |
| `fit_domain` | (0.5.0, D-143) Where a gene's free parameters may be fitted, declared by the gene author in the manifest: `positive`, `between`, `below_observed_max` (a cap tied to the largest observed value, so units never matter), `product_within_over_observed_max` (a dimensionless group kept inside a band). `validate_rules()` — one rule per free parameter, in order; `check_point()` — is a fitted point inside. |
| `bars` | (0.5.1, D-145) The bars the DIU OS server declares when the author does not. Since 0.5.2 (D-147): `R2_MIN_ACCEPTANCE` = 0.5 on `metrics.r2_min`, the R² of the worst fitted series, in `worst_series_criterion()`. Before that: `R2_ACCEPTANCE` = 0.5 on one R² over all series, in `calibration_criterion()`; it stays for the experiments declared with it. An export names the kernel version its bar came from, so anyone can compare the value and the publication date on crates.io without trusting the server. |
| `vocabulary` | The three status axes (D-137), with disjoint literals and no conversion between them. |
| `epistemic` | Declared ceiling: `fact` / `hypothesis` / `speculation` / `unknown`. Ceilings never rise through the chain. |
| `gate1` | Gate 1 validator for a gene passport (`gene.json`). Since 0.4.0 it checks content, not only presence: a `REPLACE` template marker anywhere is refused, a declared ORCID must pass the ISO 7064 Mod 11-2 check digit (all-zero refused), a port `data_type` must be `scalar`, `series`, `matrix` or `string`. Offline: DOI *existence* is not checked here. |
| `doi` | DOI normalisation and format gate (a Gate 1 dependency). |
| `syscall` | Six verbs: `submit_module`, `run`, `digest`, `claim`, `export`, `attest`. REST today; MCP planned. |

Engines, HTTP, databases, AI and production endpoints **do not** belong here.

## Three status axes (D-137)

| Axis | Question | Carried by | Literals |
|---|---|---|---|
| Declared ceiling | How strong may a statement built on this be, at most? | gene manifest, run, project | 4 (D-042) |
| Execution outcome | Did this run clear the bar declared before it? | one run | 5 (SVVRE) |
| Claim state | What has a human assessment of the evidence established for this claim version, in this scope? | one claim version + scope | 10 (ARCH-0001 §11) |

`hypothesis` never becomes `UNTESTED`, and `PASS` never becomes `SUPPORTED`.
Crossing an axis is a human assessment, never a lookup. A claim with no
assessment has no state; that is not `UNTESTED`.

## Kernel invariants

- **K-1** The digest of a recorded result is computed from the canonical form. Request bodies are never trusted for it.
- **K-2** Same engine + same params + same horizon ⇒ same digest (determinism).
- **K-3** The epistemic ceiling does not rise: engine → gene → run → claim → export → attestation.
- **K-4** Verification ≠ validation: the kernel proves “computed correctly”, not “adequate to the world”.
- **K-5** An executable module carries a manifest whose ports/defaults/horizon match the engine bit-for-bit.
- **K-6** No execution is recorded without a previously declared experiment.
- **K-7** An experiment's acceptance criterion is immutable once its first execution exists.

A change to the digest algorithm is a major semver bump and requires a new ADR. Never silently.

## Use it

```toml
[dependencies]
diu-kernel = "0.5"
```

```rust
use diu_kernel::digest::canonical_digest;
use serde_json::json;

let d = canonical_digest(&json!({"b": 1, "a": [1.0, 2.5]})).unwrap();
assert_eq!(d.len(), 64); // key order does not matter: JCS canonicalises first
```

Or from source:

```bash
git clone https://github.com/diu-os/diu-kernel.git
cd diu-kernel
cargo test
```

## Breaking change in 0.5.0

Object members are now sorted as RFC 8785 says: by the UTF-16 units of the bare name
(ADR D-144). Kernels 0.2–0.4 sorted names together with their quotes. **A digest computed
with 0.2–0.4 changes if the object has such names:** one name continues another with a space
or `!` (`hares` and `hares (thousands)`), a name contains a character that JSON escapes, or a
name contains a character outside the Unicode basic plane. All other digests stay the same.

Known limit: integers beyond 2^53 are hashed digit for digit, while RFC 8785 rounds them to
a 64-bit float. Write such a number as a string if another JCS library must agree.

## Recheck an export

Exports made since D-143 (December 2026) carry what the digests were computed from. Paths are
in the export manifest:

| Recorded | Recompute with |
|---|---|
| `system.run.fit.dataset.content_digest` | `canonical_digest` of `system.run.fit.dataset.raw` (fits only) |
| `system.spine.criterion_digest` | `canonical_digest` of `system.spine.criterion` |
| `evidence_digest` of each item in `system.spine.attempts` | `canonical_digest` of its `evidence` object |
| the outcome of a fit | `evaluate_fit(criterion, evidence.measurements)` |

`content_hash` covers the trajectory itself. Recomputing it takes the CSV, the time grid in
`system.reexecution` (`dt`, `steps`) and all parameters of the gene, including defaults the
run did not send. The engines that produce the trajectory are not in this crate.

To check an export without Rust and without this crate, use
[`github.com/diu-os/recheck`](https://github.com/diu-os/recheck): one Python file, standard
library only. It recomputes every digest and, for Rosenzweig-MacArthur, solves the model again.

## Boundary

- **Kernel (this crate)** — Apache-2.0, inspectable verifier.
- **Distro** — `diu-os.com` is the commercial service that runs genes and seals results.
- **Platform source** — genes, API gateway, frontend and chain code stay private.

This crate is mirrored at [`github.com/diu-os/diu-kernel`](https://github.com/diu-os/diu-kernel)
as an Apache-2.0 subtree of `kernel/` only. It is **not** `diu-os.com` and **not**
the private platform repository.
