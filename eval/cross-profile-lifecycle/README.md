# Cross-profile WebView lifecycle check

Use a clean Windows test account or VM and synthetic profiles only. Start the
local page with `node eval/cross-profile-lifecycle/server.mjs`, then run
`pnpm dev` from another terminal. Open `http://127.0.0.1:8765/` in three
regular profiles. Give each profile a different synthetic marker and save it
with the page button.

In Profile A, leave text in both unsaved fields, increment the JavaScript
counter, mutate the DOM, and scroll to the bottom. Record the document token,
creation count, cookie, local-storage marker, and session-storage marker. Switch
through Profiles B and C using the unified sidebar and the profile selector,
then return to A. Repeat rapidly. A retained WebView should keep the same
document token, creation count, counter, DOM text, unsaved inputs, and scroll
position. Each profile should show only its own synthetic cookie and storage
marker. A changed token or incremented creation count means a new document was
created; investigate native view retirement before accepting the result.

Repeat with Keep Alive enabled on A through the tab context menu, then without
it. Try a ninth Keep Alive tab to verify the visible limit refusal. Close a
protected tab and verify that another can be protected. For resource testing,
measure the Zephium process and every related WebView2 child process in the
same build type and workload for 1, 2, 4, and 8 profiles. Record working set,
private bytes, CPU idle/switching, view and process counts, switch latency,
document creation count, and memory after close. Compare against a separate
Phase 2 checkout; do not alter this worktree to create the baseline.
