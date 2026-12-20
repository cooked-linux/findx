# Finder QA report

## Executive summary

Automated checks completed with 356 passing and 11 failing tests. Eight failures concern icon identifiers, and three concern the preview execution environment. No user-visible defect has been confirmed through desktop interaction. Native Finder fidelity remains unmeasured.

## Environment

Linux x86_64, GTK4/libadwaita Rust workspace, rustc 1.99.0. Tests ran offline in the managed environment. The application launch used temporary HOME and XDG directories and disposable fixtures under /tmp/findx-qa. GTK reported “Failed to open display.” No macOS host or live Finder reference was available.

## Functional results and matrix

“Partial” indicates automated coverage only. “Unverified” indicates no live visual comparison. Passing tests do not establish end-to-end behavior.

| Component | Functional status | Visual status | Notes |
|---|---|---|---|
| Main window | Unverified | Unverified | Launch blocked by display access |
| Toolbar | Unverified | Unverified | No live control or overflow check |
| Sidebar | Partial | Unverified | Two icon identifier assertions fail |
| Icon view | Partial | Unverified | Model tests only |
| List view | Partial | Unverified | Automated tests passed |
| Column view | Partial | Unverified | Automated tests passed |
| Quick Look | Partial | Unverified | Preview tests pass except environment-dependent execution tests |
| Inspector | Partial | Unverified | Metadata tests passed |
| Context menus | Unverified | Unverified | No interactive test |
| File operations | Partial | Unverified | Automated operation and undo tests passed |
| Navigation | Partial | Unverified | History tests passed; path icon assertions fail |
| Search | Partial | Unverified | Smart-folder tests passed; interactive search untested |

## Confirmed automated failures

### FQA-01 — Icon identifier contract mismatch
- Component: sidebar, path bar, operation UI
- Severity: Low (test contract discrepancy; visual severity unknown)
- Environment: Linux, current workspace
- Steps: run `cargo test -p finder --offline --tests --no-fail-fast`.
- Expected: assertions receive identifiers such as `user-home-symbolic`.
- Actual: eight assertions receive identifiers such as `findx-user-home-symbolic`. Failures span operations_ui_tests (2), path_bar_tests (4), sidebar_tests (2).
- Evidence: [test log](finder-qa-evidence/tests.log), particularly the named test failures.
- Suggested resolution: verify the custom icon assets render in a live window, then reconcile assertions with the intended icon naming contract.

### FQA-02 — Preview execution unavailable in test environment
- Component: Quick Look
- Severity: Medium (environment limitation, product defect unconfirmed)
- Environment: managed Linux sandbox
- Steps: run the command above and inspect test_sandbox_benign_command, test_sandbox_timeout_kill and test_3_bubblewrap_sandbox_isolation_and_timeout_safety.
- Expected: benign command completes and timeout test reports Timeout.
- Actual: bwrap reports “Failed to create NETLINK_ROUTE socket: Operation not permitted.”
- Evidence: [test log](finder-qa-evidence/tests.log).
- Suggested resolution: repeat on a supported desktop host with the required sandbox facilities available.

## Visual comparison and compatibility

No current application screenshot or matched macOS screenshot was obtained. Existing project images were not treated as fresh evidence. Window geometry, typography, materials, spacing, selection, hover, animations and scaling remain unverified. Linux modifier conventions require live validation against macOS Command shortcuts.

## Missing verification and priorities

1. Launch on a display-capable host and capture matched Finder and Findx screens at equal sizes, light/dark appearance and multiple scales.
2. Exercise navigation, selection, keyboard shortcuts, Quick Look focus and inspector editing.
3. Use disposable files to verify copy, move, trash, permanent delete, undo/redo and checksums. Test transfer conflicts, pause, resume, cancellation and restart recovery.
4. Verify search scope, rapid changes, cancellation, empty results and unavailable indexing.
5. Check sorting, tags, favorites and smart-folder persistence across restart.

## Regression risks

Icon renaming can break tests or leave missing artwork. Preview execution depends on host facilities. File operations, recovery and undo need integrity checks on a live supported host. Automated model checks cannot establish visual fidelity.

## Evidence

[Automated results](finder-qa-evidence/tests.log) · [Launch log](finder-qa-evidence/launch.log)

No source fixes were made.
