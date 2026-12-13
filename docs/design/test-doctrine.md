# Test doctrine: the DevPULSE Labs testing standard

**Status:** DRAFT for the operator's review. It is not a requirement and not
law until the operator approves it in an explicit prompt.

**Scope:** every automated test in this repository:

- Rust unit and integration tests;
- in-process UI tests (`egui_kittest`);
- the end-to-end flows EguiPilotAI runs against the real executable.

**Conformance language:** MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are used
as in BCP 14 [RFC 2119] [RFC 8174], when, and only when, they appear in
capitals.

---

## 1. Purpose

A test is an executable specification of one behaviour. Its value is the
regressions it catches, not the fact that it exists. A suite that passes no
matter what the code does is worse than no suite: it gives false confidence
and costs maintenance.

The **number** of tests and the **line coverage** of the suite are not
quality measures. Once either becomes a target, it stops measuring anything
[Goodhart] [Fowler-Coverage]. This repository does not report them as
evidence (§10).

## 2. Principles

These follow Kent Beck's *Test Desiderata* [Beck-TD] and Google's published
practice [SWE-Google]. Where a principle names a desideratum, the test is
judged by it.

| # | Principle | Desideratum |
|---|---|---|
| P1 | **Test behaviour, not implementation.** Exercise the public API the caller or UI uses. A refactor that keeps behaviour MUST NOT require a test change. | behavioural, structure-insensitive |
| P2 | **One behaviour per test, named for that behaviour.** A failure points at the broken promise without reading the body. | specific, readable |
| P3 | **Assert observable outcomes, not interactions:** state, return values, persisted files, rendered text. Do not assert which internal calls were made. | behavioural |
| P4 | **Deterministic and hermetic.** The result depends only on the code under test and the test's own inputs: not on order, wall-clock time, the network, or the developer's machine. | isolated, deterministic |
| P5 | **Every test can fail, and has been seen to fail.** A test that cannot go red is not a test (§8). | predictive |
| P6 | **The smallest size that can prove it.** Push each check to the cheapest layer that can observe it (§3). | fast |
| P7 | **Failures explain themselves.** An assertion message states the expected behaviour in domain terms. | specific |
| P8 | **Test code favours clarity over reuse** (DAMP, not DRY). No branching or loops that compute the expected value. Fixture builders are fine; logic that could hide a bug is not. | readable, writable |

## 3. Taxonomy: sizes, scopes and homes

Size is about **resources**: what a test may touch. Scope is about **how
much code** it checks. Both follow [SWE-Google ch. 11].

| Size | Constraints | Scope here | Home | Runs in |
|---|---|---|---|---|
| **Small** | One process, no I/O beyond memory, no sleeps, no clock. | Unit: a rule, a parser, a pure function, a layout calculation. | `#[cfg(test)] mod tests` beside the code [Rust-Book 11.3]. | `cargo green` test phase |
| **Medium** | One machine. Scratch filesystem only; localhost at most. No real external services. | Integration and component: a store against a scratch library, a window driven in-process with `egui_kittest`. | Beside the code, or `crates/<crate>/tests/` when it crosses modules. | `cargo green` test phase |
| **Large** | Multiple processes and the real executable. Hermetic by fixture. | End-to-end: a person's journey through the shipped app, driven by declared ids. | `tests/eguipilotai/<domain>/<flow>.toml` | `cargo green` flows phase |

**Shape.** Most checks SHOULD be small. Integration tests cover each seam
once. Each user-facing feature has **one** end-to-end flow for its main path
(the "golden path"), plus a flow for any failure a person must be able to
recover from. This is a pyramid shape [Cohn] [Vocke], not a quota. An E2E
flow MUST NOT re-prove what a smaller test already proves.

**Environment probes** are not tests of the app. A probe checks the state of
a particular machine:

- the operator's real provider sign-ins;
- real chat history on disk;
- a physical drive being unplugged.

Probes are non-hermetic by nature. They live in `tests/eguipilotai/probes/`,
run only by hand, are excluded from the gate, and MUST NOT be cited as
evidence that a feature works.

## 4. Authoring conventions

### 4.1 Naming

The test name MUST state the behaviour and its observable outcome, in plain
words, readable as *Given / When / Then* [North-BDD]. Use
`snake_case` and no `test_` prefix.

- ✔ `archived_chat_enter_keeps_the_draft_and_explains_read_only_state`
- ✔ `a_corrupt_index_is_set_aside_and_the_library_still_opens`
- ✘ `test_parse`, `it_works`, `roundtrip`, `smoke`: these name a mechanism, not
  a behaviour.

The body MUST prove the whole claim in the name, not less. If it proves
less, rename the test to what it does prove, or finish the test.

### 4.2 Structure

Arrange → Act → Assert [Wake-AAA], separated by a blank line when the test is
longer than a few lines:

- **one Act per test**;
- **assertions only after the Act.**

An end-to-end flow is the exception: one journey may hold several acts, each
followed by the assertion a person would make at that point.

### 4.3 Assertions

- Assert the **value** that matters, with `assert_eq!` / `assert_ne!` on
  domain values, and a message where the default would not explain the
  failure (P7).
- None of these is sufficient **on its own**:
  - `is_ok()`, `is_some()`, `!is_empty()`, `len() > 0`;
  - a path existing;
  - `unwrap()` / `expect()` with no assertion after.

  Each MAY appear as a guard before the real assertion.
- A **validator** or parser test MUST pair the accepted case with at least
  one refused case. It asserts the reason the refusal gives.
- A **serialization** test asserts compatibility against a checked-in fixture
  (a golden file) or asserts specific field values. A bare
  `to_string → from_str → assert_eq` round trip proves only that serde is
  symmetric, which serde already guarantees.
- Tests MUST NOT read source code or documentation text to look for strings.
  Structural rules belong in the `cargo green` audits (`structure`,
  `contracts`). There they are enforced once, with a gate message.
- A circular check MUST NOT stand as the only assertion. Passing a value in
  and asserting the same value comes out is circular unless a transformation
  in between is the behaviour under test.

### 4.4 Test doubles

The order of preference follows [SWE-Google ch. 13] and Meszaros' vocabulary
[Meszaros]:
1. the real implementation;
2. a fake, meaning a working in-memory or scratch-disk implementation;
3. a stub;
4. interaction checks, only when the interaction itself is the contract.

AI providers are faked with the authored models (`--chat-authored`, the
`--chat-proof` presets). A test MUST NOT start a real sign-in, send a real
chat turn, or reach the network.

### 4.5 Sweeps and properties

A test MAY check one promise across many inputs: every registered component,
every size from 8 to 400 px. Its assertion MUST be the promise, for example
"each list item stays inside the stage", checked for every input.
Property-based testing is the generalised form, and it is welcome where the
input space is large.

### 4.6 Crash regressions

"It does not panic" is a valid assertion only when the defect was a panic.
The name or doc comment MUST name the panic it guards against.
`every_body_survives_a_tiny_stage` guards egui's `px_scale_factor`
assertion.

### 4.7 Characterization tests

Before restructuring code whose behaviour is not yet specified, a
characterization test MAY pin what it does today [Feathers]. It MUST say so
in its doc comment. When the restructure lands, it either becomes a
behaviour test or is deleted.

### 4.8 Golden and visual baselines

Pixel claims use renderer-keyed baselines under `tests/ui/baselines/`,
approved in review. Snapshot files are part of the specification, and a
diff to one is reviewed like code.

## 5. End-to-end flows (EguiPilotAI)

The harness follows Playwright's model [Playwright-BP]. The authoring
mechanics are in [authoring](../eguipilotai-devpulse-authoring.md). The
policy:

- **User-visible behaviour.** A flow asserts what a person sees or keeps,
  never internal state.
- **Stable locators.** Target the owner-declared pilot id, never position,
  visible text or index.
- **Auto-retrying assertions.** An `expect` step retries until its deadline.
  `wait` steps MUST NOT be used to let the app settle; elapsed time is
  allowed only when time itself is the behaviour.
- **Isolation.** Every run gets a fresh scratch library, seeded only from
  fixtures checked into the repo. A flow MUST pass alone and in any order,
  and MUST NOT depend on another flow's leftovers.
- **Captures** only when pixels are part of the promise. They are taken at
  the two real window sizes (maximized and 1100×700) that the ColdLight gate
  requires. A size is a parameter of the flow, not a copy of it.

## 6. Determinism and flakiness

- No sleeps in small or medium tests. Time comes from an injected clock
  (`PilotClock` for UI).
- Each medium test uses its own scratch root. The gate supplies one per run
  under `target/gate-tests`, and the test removes what it creates.
- **A flaky test is a defect** [Micco]. It is fixed or deleted in the
  milestone that finds it. Retries are not used to turn a test green: the
  runner's `retries` is `0` and stays `0`.
- A test that is skipped on a platform says so in its output and its doc
  comment. A skip MUST NOT report as a pass.

## 7. Measuring effectiveness

Line coverage shows which code no test executes. That is useful for finding
gaps, but it does not show whether a test would *notice* a bug
[Fowler-Coverage].

The measure of effectiveness is **mutation testing**: deliberately introduce
a fault into the behaviour and confirm a test fails [Petrović].

- Every new or rewritten test MUST be shown red at least once by a deliberate
  fault in the **behaviour**, never in the test. The plan's §8 records the
  fault and the failure message.
- Automated mutation testing ([cargo-mutants]) is the target method. It is an
  external tool, so adopting it needs the operator's sign-off.

## 8. Review checklist

A PR that adds or changes a test is reviewed against this list. Every item
is a yes.

1. **Behaviour-named.** Does the name state the behaviour and its outcome,
   and does the body prove all of it? (P2, §4.1)
2. **Public door.** Does it act through the API the caller or UI uses, with
   no private reach-in? (P1)
3. **Outcome asserted.** Does it assert a domain value or a visible or
   persisted result, not a proxy? (P3, §4.3)
4. **Seen red.** Was it shown to fail on a fault in the behaviour, and is
   that recorded? (P5, §7)
5. **No forbidden proxies.** No source or doc greps, no bare round trips, no
   circular echo, no unnamed "doesn't panic", no sleeps. (§4.3, §4.6)
6. **Hermetic.** Does it use its own scratch root and clean up? Does it pass
   alone and in any order, with no network, real sign-in or operator
   library? (P4, §6)
7. **Right size.** Is it the smallest test that can observe the behaviour,
   without duplicating one that already does? (P6, §3)

## 9. When behaviour changes

A test changes when the **promise** changes, and the commit cites the
ruling's R-id. A test MUST NOT be inverted, weakened or deleted to make the
gate pass. If a refactor that keeps behaviour breaks a test, the test was
coupled to implementation and is fixed to P1.

Each organize step (R311 M3 onward) re-checks the tests of every crate it
touches against §8. Tests that fail are rewritten or deleted in that step's
PR and listed in its §8.

## 10. Reporting

Plans, PRs, `status.md` and journals report evidence as:

- the **behaviours and flows proven**, by name;
- what each new test was **shown red** against;
- mutation results, once adopted.

They MUST NOT present a count of passing tests as evidence of quality.

## 11. Enforcement

Mechanical checks belong in the gate. Judgement belongs in review.

| Check | Enforced by |
|---|---|
| Every E2E flow passes on a fresh library | `cargo green` flows phase |
| Flows live in a domain folder and probes in `probes/`; every gated flow names a fixture | `cargo green` flows phase |
| No `wait` step in a gated flow | `cargo green` flows phase |
| Structural rules (layers, contracts, harness flags) | `structure` and `contracts` audits, not tests |
| §8 items 1–5 and 7 | Review, recorded in the plan's §8 |

## References

To be completed with verified citations (R317 research pass).
