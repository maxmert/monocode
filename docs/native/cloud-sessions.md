# Claude cloud sessions

Monocode shows the claude.ai/code sessions of a project in the project's
**Sessions** list. You can read such a session in a tab and send messages to
it. The session continues to run where it runs:

- A **cloud session** runs in Anthropic's cloud or in a self-hosted
  environment. The sidebar marks it with a cloud.
- A **Remote Control session** runs with Claude Code on another computer. The
  sidebar marks it with a globe.

The cloud or the globe is green while the session's machine is connected, as
the phone of a chat with Remote Control is green while the Claude app is
connected. Example: the Remote Control session "Write the docs" runs on the
laptop "studio". The globe is green while the laptop is on, and grey after
the laptop goes to sleep.

Example: the project `~/code/web` has the git remote
`git@github.com:acme/web.git`. On claude.ai/code, a cloud session of
`acme/web` fixes the login page. The **Sessions** list of `~/code/web` shows
"Fix the login page" with a cloud. You open it, and the tab shows its
transcript. You type "Also fix the logout page" and send it. The cloud session
runs that turn, and the tab shows it.

## Requirements

- Claude Code is installed. The project's Claude account uses a claude.ai
  subscription login. An API key login has no cloud sessions.
- The project has a git remote on github.com. Monocode reads `origin` first,
  then the other remotes.
- Your organization allows cloud sessions.
- Monocode starts outside a Claude Code session. Claude Code refuses
  cloud-session reads from a program that a Claude Code session started.

The setting is **Settings → Providers → Claude cloud sessions
(experimental)**. It is on by default.

## What you can do

- Read the transcript: prompts, answers, thinking, tool steps and context
  compactions. The steps of a subagent do not show. Its Agent step shows its
  result.
- When the transcript has no rows, the tab tells you why:
  - The service gave no stored turns. This can occur for a Remote Control
    session: claude.ai shows its turns, but Claude Code gives none of them to
    monocode. Open the session on claude.ai, or on the computer that runs it.
  - The service gave entries that monocode cannot read. The tab gives their
    count.
- Send a message. Monocode runs `claude -p --cloud <session>`, which puts the
  message in the session's queue. A later read shows the turn. The line
  "Sent." goes away after 30 seconds, or when the new turn shows.
- Open the session on claude.ai. Use the **Cloud session** or **Remote
  Control** pill in the composer, or the row menu.
- Copy the link or the ID of the session from the row menu.

Do these things on claude.ai. Monocode does not do them for a cloud session:

- Answer a permission prompt or a question. When the session waits for an
  answer, the tab tells you.
- Attach files. Change the model or the permission mode.
- Rename, pin, archive or delete the session. A drag can still put its row in
  a sidebar folder, because folders are monocode's own groups.
- Edit a message, fork the session, or hand it off to another provider.
- Follow the session on your phone. The monocode phone app shows only
  monocode's own sessions.

## How it works

- Monocode starts one Claude CLI process for each Claude account. The process
  gets no prompt, so it runs no model turn. Monocode sends the
  `list_cloud_sessions`, `get_cloud_session` and
  `get_cloud_session_transcript` control requests on its stream-json pipe. The
  CLI uses its own sign-in. Monocode never reads or refreshes a token.
- The process stops after two minutes with no reads. After 30 minutes, a new
  process replaces it.
- The sidebar lists the active project when it opens, and then every five
  minutes. It reads one page of the account's sessions (200 sessions). So the
  green mark of a row without a tab can be five minutes old. An open tab reads
  the status every 30 seconds, and the mark follows the tab.
- An open tab reads the transcript every 3 seconds in these conditions:
  - the session runs or waits for an answer;
  - the transcript changed in the last minute;
  - you sent a message in the last minute.

  In other conditions, the tab reads every 15 seconds. A tab that no pane
  shows does not read.
- The store keeps nothing of a cloud session. A cloud tab does not open again
  after a restart. Open the session again from the sidebar.
- A session that Claude Code on this computer shares with Remote Control is
  in the list too. The sidebar does not show it a second time. Claude Code
  writes a `bridge-session` line with the session's id into the local
  transcript, and each start of Remote Control gives a new id. When the list
  has a Remote Control row, monocode reads these lines in the transcripts of
  every Claude account folder on this computer, also of a removed account and
  of a Claude Code terminal (`~/.claude`). So the sidebar also leaves out a
  session that a Claude Code terminal on this computer shares. The first read
  of a run reads all transcripts: about 2 seconds for 8 GB when the files are
  in the file cache, and more after a restart of the computer. The first list
  of a run waits for this read, so that no row shows and then goes. A later
  read reads only the new lines.

  Example: the chat "Fix the login page" turned on Remote Control two times.
  Its transcript names `cse_01ABC` and `cse_01DEF`. The list rows
  `session_01ABC` and `session_01DEF` are that chat, so the sidebar leaves
  them out.

The control requests are not in Claude's public documentation. The field
names come from Claude CLI 2.1.339 and the Claude Code IDE extension 2.1.341.
The connection word `connection_status` comes from the claude.ai app. A later
CLI can change them. Set `MONOCODE_CLOUD_DEBUG=1` to write the shape of each
answer to stderr: its keys, the length of its lists, and the service's words
in the rows (for example `environment_kind=[bridge:2]`
`connection_status=[connected:1,?:1]` or `types=[user:3,assistant:5]`), never
their text. The first read of a tab, and each read that changes its rows,
writes one more line:
`monocode cloud: read kind=bridge stored=0 kept=0 rows=0 types=[]`.

## Live check

1. Quit Monocode Native. Open a terminal that is not inside a Claude Code
   session.
2. Run `MONOCODE_CLOUD_DEBUG=1 npm run native:dev -- --monocode-data --cwd
   ~/code/web`. Use a project whose GitHub repository has cloud sessions.
   `--monocode-data` uses the data and the accounts of the installed app. A
   development run without it uses separate development data, with its own
   accounts.
3. Compare the Sessions list with claude.ai/code, and read stderr:
   - No cloud rows, and a line `could not list the cloud sessions of a
     project: <reason>`: Claude refused the list. The reason names the
     refusal, for example `started_by_session` or `unauthenticated`.
   - No cloud rows, but a line `monocode cloud: list_cloud_sessions
     status=ok … sessions=12`: the rows do not match the repository of the
     project. The `first=[…]` keys show whether the rows have a
     `repository`.
   - Cloud rows, but no globe row for a Remote Control session that runs:
     the Remote Control rows have no `repository`.
   - A tab shows no rows: read the `monocode cloud: read` line of the tab.
     - `stored=0`: the service gave no entries for the session.
     - `stored=12 kept=0`: the entries do not have the `.jsonl` shape. The
       `first=[…]` keys of the `get_cloud_session_transcript` line show the
       shape.
     - `kept=12 rows=0`: the entries have types that monocode does not show.
       The `types=[…]` words show them.
   - No row is green: the `connection_status=[…]` words of the
     `list_cloud_sessions` line show whether the rows have that word.
   - A tab does not show the new turns of a running session: the cursor of
     the last page does not give the newer entries.

The [parity notes](parity.md) list each assumption with its symptom.

The code is in these files:

- `crates/monocode-core/src/provider/cloud_sessions.rs` and the
  `cloud_sessions/` folder: the requests, the reader process, the transcript
  rows and the send.
- `crates/monocode-gpui/src/shell/cloud_sessions.rs`: the sidebar rows.
- `crates/monocode-gpui/src/conversation/cloud.rs`: the tab.
