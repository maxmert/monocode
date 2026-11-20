# Claude Remote Control

Remote Control lets you continue a Claude conversation from the Claude app on
your phone or from [claude.ai/code](https://claude.ai/code). Claude still runs
on this computer, in the conversation's folder, with the conversation's
permission mode. The phone shows the session and sends messages to it.

Remote Control is a Claude Code feature. It works only in Claude conversations
that run on this computer. It does not work in SSH host conversations, in other
providers or in Monos. For other providers, use [monocode mobile](../../mobile/README.md).

## Requirements

- The Claude account of the conversation must use a claude.ai subscription
  login. An API key login cannot use Remote Control.
- Your organization must allow Remote Control.
- Keep monocode open and this computer awake. When monocode quits, Remote
  Control stops.

## Turn it on

Use one of these:

- Type `/rc` (or `/remote-control`) in the composer and send it.
- Open the composer **+** menu and choose **Remote Control**.

`/rc` turns Remote Control on or off. `/rc on`, `/rc off` and `/rc status` do
what they say. In a new conversation, Remote Control turns on with the first
message, because Claude starts the session with that message.

When Remote Control is on, the composer shows a **Remote** chip. The sidebar row
and the tab of the conversation show a phone icon too. The phone icon is green
while the Claude app is connected and grey while it waits. Click the chip to open the link
card. The card has a QR code for the phone, the link, **Open**, **Copy link**
and **Turn off**. The Claude app also lists the session under the
conversation's title.

## What happens

- A message from the Claude app starts a turn on this computer. The
  conversation shows that turn like any other turn. The prompt row shows the
  phone's message.
- If a turn already runs, Claude queues the phone's message and runs it next.
- Approvals and questions show on both sides. The first answer wins, and the
  other side closes its card.
- A change of model, effort, fast mode, extended thinking or permission mode
  applies at once, on the same Claude process, so the phone keeps its link.
  A change to or from read-only access, or to full access, needs a new Claude
  process. Monocode then turns Remote Control on again, and the link changes.
- A change of account moves the conversation to the other account. A link
  belongs to one claude.ai account, so Remote Control starts again with a new
  link. Sign in to that account in the Claude app to see the session.
- Closing the tab does not stop Remote Control: the conversation stays open
  in the sidebar. Turn it off, delete the conversation or quit monocode to stop
  it.

## How it works

Monocode sends Claude's `remote_control` control request on the stream-json
pipe that it already uses. A conversation with Remote Control keeps its Claude
process open between turns, outside the warm-process pool and its time limit.
A watcher reads that process between turns. A turn from the Claude app starts
with `command_lifecycle` frames whose `command_uuid` monocode did not send.
The watcher buffers the turn and the conversation attaches a turn to it.
Claude does not echo the phone's prompt on the pipe, so monocode reads it from
Claude's transcript (`projects/<folder>/<session>.jsonl`).

The `remote_control` request is not in Claude's public documentation. A later
Claude CLI can change it. The code is in
`crates/monocode-core/src/provider/remote_control.rs`.
