# Validation report

| Item | Result | Evidence |
| --- | --- | --- |
| Baseline commit | Verified | GitHub main: 37a9c04e43beb5030c5629d54d0fc03553c75349 |
| Local source integrity | Pass | All 22 existing project files matched GitHub blob SHA |
| Native Rust toolchain | Blocked | No rustc or cargo in the execution environment |
| GitHub Actions | Blocked | Job was not started because GitHub account is locked due to a billing issue (run 50402196175) |
| Baseline compound Rust build (debug, edition 2021) | Pass | Rust Playground: compilation succeeded; 9 tests passed, 0 failed (user-authorized remote test) |

No native workspace build or benchmark has been reported as passing.

## F1 — bytecode correctness

- Code checkpoint: 316d376849e14d17f429334ba9787df9f38a6cec.
- Offline workspace validation: passed (UTF-8, 5 Cargo member manifests, dependency paths, deterministic bundle).
- Rust Playground (stable, Rust 2021), debug: **17 passed, 0 failed**.
- Recheck in release: **17 passed, 0 failed**. Includes golden outputs for three published examples.
- The bundled test is a real compilation and test run but uses one Rust crate instead of the Cargo workspace; native build/fmt/clippy/CLI executable validation remains pending.
