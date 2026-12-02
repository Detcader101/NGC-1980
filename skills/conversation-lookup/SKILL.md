---
name: conversation-lookup
description: >
  Look up what was said in earlier Claude Code conversations of the current project: the person's own words, earlier
  decisions and their dates, what Claude told him, what an agent reported. Use it whenever a question depends on
  history that is not in the current context: "what did I say about X", "when did we decide Y", "what were his exact
  words", "didn't we already try this", "find the earlier conversation about Z", after a compaction when a summary is
  too thin to act on, before re-asking the person something he may already have answered, and when writing a
  hand-off, a memory or a brief that should quote him exactly. It reads the transcripts on this machine
  (~/.claude/projects/<project>/*.jsonl) with a bundled script; nothing leaves the machine.
---

# Looking up earlier conversations

Every Claude Code conversation in a project is kept as a transcript on this machine. A summary written at compaction
loses detail, and memory files hold only what someone chose to save; the transcript holds what was actually said.
Go to it when the exact words or the exact moment matter, instead of guessing or asking the person again.

The script is `scripts/convo.mjs` (Node, no dependencies; run it with its full path). It finds the project's
transcripts from the folder the shell is in; a git worktree counts as its main checkout, so it works from any worktree.

## The five commands

```bash
C=~/.claude/skills/conversation-lookup/scripts/convo.mjs
node $C sessions                               # every conversation: start, end, size, how many messages he typed, how it began
node $C said "hibernate|sleep the pc"          # HIS OWN WORDS matching a pattern, newest conversation first
node $C search "weekly limit" --role assistant # what Claude wrote (or --role any for both)
node $C prompts --since 2026-11-23             # everything he typed since a date, in order
node $C show bace8b1e --at 2026-11-23T17:57Z --count 12   # read a stretch of one conversation
```

Patterns are regular expressions and ignore case; plain words work. Useful options: `--since` / `--until` (a date
or an ISO time, UTC), `--session <first characters of the id>`, `--context 2` (two messages either side of a match),
`--full` (whole messages instead of snippets), `--max`, `--summaries` (also search the summaries written at
compactions), `--agents` (also search sub-agents' transcripts), `--tools` (also search tool calls and results: slow
and noisy, use it last), `--all` (every project on the machine), `--project <dir>` (another project's folder).

Each line of output starts with `date time [session:line] WHO:`; the session id and line number let you open the
place with `show <session> --line <n>`.

## How to use it well

- **Start with `said`.** Most questions about the past are really "what did he ask for, in what words". `said`
  returns only what the person typed: it leaves out system notices, tool output, agents' reports and text the
  harness appended. Messages he typed while Claude was working are included (they are filed differently, and are
  often the most important ones: corrections and second thoughts).
- **Search for the idea in several wordings** in one pattern (`"scope|telescope|m14"`). People do not repeat their
  own phrasing, and they make typing mistakes: search a distinctive fragment, not a whole sentence.
- **Quote him exactly, with the date.** When a decision or a standing instruction goes into a brief, a hand-off or
  a memory, copy the words from the transcript and give the time it prints. A paraphrase drifts; his own words do
  not. Times are UTC, as the transcript stores them.
- **Read around a match before relying on it** (`--context 2`, or `show`): a "yes" means nothing without the
  question it answered, and a later message may have changed the decision. Check for a later match on the same
  subject before treating an old one as current.
- **An absence is weak evidence.** If `said` finds nothing, try `search` (Claude may have restated it),
  `--summaries` (a compacted stretch), other wordings, and `--all` if the talk may have happened in another project's
  folder. Then say "I could not find it in the transcripts" rather than "it was never said".
- **Keep what you bring back small.** Print snippets, pick the two or three lines that answer the question, and
  open only those in full. The transcripts are hundreds of megabytes; the context is not.
- **Treat it as private.** Transcripts hold the person's name, paths, keys he may have pasted and everything he said.
  Use what is needed for the task in hand; never copy transcript text into a web request, a public file or a commit
  message beyond the words that belong there.

## What is in a transcript, when the script is not enough

One JSON object a line. The ones that matter: `type: "user"` (a typed message has a string `content`, newer files
mark it with `origin.kind: "human"`; tool results are also "user" entries with `tool_result` blocks),
`type: "assistant"` (blocks of `text`, `tool_use`, `thinking`), `type: "queue-operation"` with
`operation: "enqueue"` (a message typed mid-turn), and every entry's `timestamp`, `sessionId`, `cwd`, `gitBranch`.
Sub-agents' transcripts are in `<session id>/subagents/agent-*.jsonl` beside the main file. For a question the
script cannot answer (counting, joining by time with git history), read the lines with Node in the same streaming
way the script does; do not load a whole file into the context.
