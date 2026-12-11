# Native preview limitations

The native app is still experimental. A feature being present in source does not
establish runtime or platform parity with the production React/Tauri app. See
[verification](verification.md) for recorded checks.

## Providers

All eleven providers have discovery, model selection and native transports.
The live results below are historical spot checks, not certification of every
provider feature or the current revision.

| Provider | Transport | Last recorded live coverage |
| --- | --- | --- |
| Claude Code | stream-json | Streaming, resume and cancellation during the initial native slice |
| Codex | app-server | Streaming, relaunch persistence, resumed context and cancellation (Oct 22) |
| Cursor | ACP | Catalog, streaming, two-turn resume and read-only Plan mode (Oct 19) |
| Grok Build | ACP | Catalog, streaming and two-turn resume (Oct 19) |
| OpenCode | HTTP/SSE v1/v2 | Current transport has source review only; earlier ACP checks do not cover it |
| Pi | RPC | Catalog, streaming and two-turn resume (Oct 19) |
| omp | RPC | Catalog, streaming and two-turn resume (Oct 19) |
| fx | ACP | Catalog, streaming and two-turn resume (Oct 19) |
| Hermes Agent | ACP | Catalog; prompt blocked by upstream account credit (Oct 19) |
| Antigravity | ACP | Protocol fixtures only; no installed server for a live check |
| Devin | ACP | Catalog, streaming, two-turn resume and supervised write approval (Oct 19) |

Changes to provider lifecycles on Oct 21 still need live checks, especially
steering, compaction, rewind, warm resume, questions and MCP confirmations.
Command discovery before the first turn is incomplete outside Pi/omp.
Provider permissions depend on the CLI: Cursor's default policy did not request
approval for every edit. Native Supervised mode does not add that guarantee.

[Claude Remote Control](remote-control.md) uses a control request that is not
in Claude's public documentation. It was checked live with Claude CLI 2.1.328
(Nov 19): turning it on, a turn from the Claude app, a live model switch and
turning it off. The full native flow still needs a live check.

[Claude cloud sessions](cloud-sessions.md) also use control requests that are
not in Claude's public documentation. The parsers come from the CLI's schema
errors and from the code of the Claude Code IDE extension 2.1.341. The first
live use (Dec 11) found three faults: a tab showed no turns, the rows had no
connected mark, and monocode's own Remote Control sessions showed two times.
Monocode now says in the tab why it has no rows, marks a connected session
green, and finds this computer's Remote Control sessions in the local
transcripts. These assumptions need a live check:

- The transcript pages come oldest first, and the entries keep their order
  across pages. If not, the turns of a long session show in the wrong order.
- `get_cloud_session` gives a `status`. If not, a tab knows the status only
  from the sidebar list, which can be five minutes old. Then a tab tells you
  late that the session waits for an answer.
- A read with the cursor of the last page gives that page and the newer
  entries. If not, the new turns do not show until you open the tab again.
- The `cse_…` and `session_…` ids of one session end with the same text.
  The IDE extension makes `session_X` from `cse_X`, and three local
  transcripts that name both forms agree. If not, a monocode chat with Remote
  Control on shows a second time in the sidebar.
- `get_cloud_session_transcript` gives the stored turns of a Remote Control
  session. The claude.ai app says of some Remote Control sessions that their
  history is not in the cloud. If a tab says "Claude Code gives no stored
  turns", that is the cause, and such a tab can only send.
- A list row has `connection_status` with the word `connected`. The CLI
  2.1.345 schema names a third status word beside `lifecycle_status` and
  `worker_status`, but not its key; the claude.ai app reads
  `connection_status`. If the rows have no such word, a row is green only
  while a turn runs.
- Claude Code writes a `bridge-session` line with `bridgeSessionId` into the
  local transcript of each session that it shares with Remote Control
  (checked in the local transcripts, Dec 11). If a later version stops, the
  sessions of this computer show two times again.
- A Remote Control row (`environment_kind` `bridge`) has a `repository`. The
  schema says only that `repository` comes from the session's first git
  source. If a Remote Control row has none, no project shows Remote Control
  sessions.
- `claude -p --cloud <id>` takes the id of a Remote Control session. If not,
  a send to a Remote Control session fails. The tab shows the CLI's error and
  puts the text back into the composer.

The tests use a fake `claude` that answers in the shape of this reading of
the schema. So they check monocode's own code, not the protocol.

## Application work

| Area | Remaining verification or work |
| --- | --- |
| Chat | Live attachment/steering/rewind checks, complete keyboard selection and screen-reader navigation, richer nested task artifacts and provider-specific task controls |
| History and workspace | Transcript/database paging, cache runtime checks, remaining desktop layout consumers, explicit import/export |
| Files and Git | Platform visual/IME checks, Linux/Windows media hosting, non-Git checkpoints, per-file checkpoint Undo/Keep and orchestration checkpoint integration |
| Accounts and settings | Live OAuth/MCP authentication checks and remaining platform-specific settings behavior |
| Inbox | Runtime/visual checks, inline video, linked-update notices and richer CI evidence/repair progress |
| Notes | Runtime/visual checks and composer note-card presentation |
| Automations | Scheduler, provider and recovery checks; current implementation has source review only |
| Monos | Existing-data checks, live heartbeat and background delegation checks, native visual/document accessibility, floating-document interactions and durable orchestration recovery |
| Remote connections | Real-machine installation/update, existing-data restoration and cross-platform checks; the existing host's feature limits still apply |
| Integrations | Completion/approval notifications, sounds and Dock badges; Quick Composer attachments/shortcut checks, MCP/skills checks and remaining app-control endpoints. macOS reminder delivery and click routing passed on Oct 22 |
| Shared data | Concurrent Tauri/native use with active scheduled tasks or phone connections remains unverified and deferred |

## Platform and distribution

macOS is the primary verified preview target. Remaining verification includes
accessibility, IME and scroll profiling, crash/recovery testing and actual
packaged upgrades.

On October 25, a Linux ARM64 source build was launched and exercised in an
Ubuntu 24.04 Noodle VM using Rust 1.98 and a VM-specific graphics workaround.
This covered launch and basic UI interaction, not live provider requests or
installation/upgrades of the downloadable Linux x64 packages. On October 27,
a Windows 10 x64 source build passed manual title-bar interaction checks;
broader Windows GUI behavior and the downloadable packages still need runtime
testing.

On Linux and Windows, HTML panels currently use a text fallback, native
notification delivery is unavailable, and media hosting still needs platform support.
Windows close-to-tray behavior also needs implementation/verification.
Desktop webview preferences (theme, projects, model defaults, and related
settings) are read from the installed app on Linux as well as macOS. The Windows
WebView2 reader has synthetic fixture coverage on Linux; real Windows profile
compatibility remains unverified. The reader opens only a temporary copy;
copying an actively written profile is best-effort.

The preview workflow checks core on macOS, Linux and Windows, but checks/builds
the GUI only on macOS.
