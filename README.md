# gtd

GTD task and key date manager. Rust CLI, minimal dependencies.

Built for LLM assistant workspaces — but works standalone.

## Why this exists

LLM assistants pay for every token of context. Stale task lists in markdown files waste context on information that isn't actionable, and there's no structured way to update them. `gtd` solves this with **right-sized context views** — the same task data rendered at three detail levels depending on what's needed:

- **Heartbeat** (~50 tokens or `GTD_OK`): "Is anything on fire?"
- **Session** (~500 tokens): "What am I working on?"
- **Full** (~1000+ tokens): "Let me review everything"

Think of it as a responsive layout for context windows instead of screen sizes.

## Install

```bash
git clone https://github.com/wn-mitch/gtd.git
cd gtd
cargo install --path . --root ~/.local
```

Set `GTD_DATA` env var to point at your data file:

```bash
export GTD_DATA=~/.gtd/tasks.json
```

Creates the file on first use. Defaults to `~/.gtd/tasks.json` if unset.

## Quick Start

```bash
gtd add "Buy groceries"                                    # → inbox
gtd add "Deploy v2" --status next --project work --due 2026-04-01
gtd done t001
gtd add-date "Team standup" --next 2026-03-24 --recurrence weekly:monday
gtd view                                                   # show current task context
```

## Views

All examples below use the same dataset so you can compare how each mode filters the same tasks:

> **Tasks:** t001 "Write API docs" [work] done, t002 "Migrate auth service" [work] active, t003 "Review PR #847" [work] next due 2026-03-24, t004 "Set up CI pipeline" [infra] next, t005 "Book dentist" [personal] inbox, t006 "Budget approval" [work] waiting on finance team, t007 "Evaluate new ORM" [infra] someday
>
> **Dates:** d001 "Team standup" weekly:monday 2026-03-24, d002 "1:1 with manager" biweekly 2026-03-28, d003 "Sprint retro" biweekly 2026-04-04, d004 "Dentist" one-time 2026-04-21

### `gtd view --mode heartbeat`

Minimal. Only overdue/due-soon tasks, upcoming dates within 2 days, and inbox count. Returns `GTD_OK` if nothing needs attention — a single token.

```
## GTD Pulse
DUE: t003 Review PR #847 (due 2026-03-24)
UPCOMING: d001 Team standup (2026-03-24)
INBOX(1): 1 item needs triage
```

### `gtd view` (session mode, default)

Working context. Active/next/waiting tasks, hidden counts for inbox and someday, upcoming dates within 14 days.

```
## GTD Status
ACTIVE:
  t002 Migrate auth service [work]
NEXT:
  t003 Review PR #847 [work] (due 2026-03-24)
  t004 Set up CI pipeline [infra]
WAITING:
  t006 Budget approval [work] — waiting on: finance team
INBOX(1): t005
SOMEDAY(1 hidden — use `gtd list --status someday`)

UPCOMING DATES (14d):
  d001 Team standup (2026-03-24) weekly:monday
  d002 1:1 with manager (2026-03-28) biweekly
  d003 Sprint retro (2026-04-04) biweekly
```

### `gtd view --mode full`

Everything. For weekly GTD reviews — includes inbox, someday, recently completed, all dates with notes.

```
## GTD Full Review

### Inbox
- t005 Book dentist [personal]

### Active
- t002 Migrate auth service [work]

### Next
- t003 Review PR #847 [work] (due 2026-03-24)
- t004 Set up CI pipeline [infra]

### Waiting
- t006 Budget approval [work] — waiting on: finance team
  Notes: Submitted 2026-03-17, pending VP sign-off

### Someday
- t007 Evaluate new ORM [infra]

### Recently Done (7d)
- t001 Write API docs [work] (done 2026-03-22)

### All Dates
- d001 Team standup — weekly:monday — next: 2026-03-24
- d002 1:1 with manager — biweekly — next: 2026-03-28
- d003 Sprint retro — biweekly — next: 2026-04-04
- d004 Dentist — one-time — next: 2026-04-21
  Notes: Dr. Smith, downtown office
```

Recurring dates auto-advance past today on each `view` call.

## Command Reference

### Task commands

| Command | Arguments | Description |
|---|---|---|
| `gtd add <title>` | `--status` (inbox\|next\|active\|waiting\|someday, default: inbox), `-p/--project`, `-d/--due YYYY-MM-DD`, `-n/--notes`, `-w/--waiting-on` | Create a task |
| `gtd done <id>` | | Mark task done, sets completion date |
| `gtd drop <id>` | | Mark task done with `[dropped]` note |
| `gtd edit <id>` | `--title`, `--status`, `-p/--project`, `-d/--due`, `-n/--notes`, `-w/--waiting-on` (use `"none"` to clear a field) | Update any task or date field |
| `gtd show <id>` | | Display all fields for a task or date |
| `gtd list` | `-s/--status`, `-p/--project`, `--due-before YYYY-MM-DD`, `--include-done` | List tasks (excludes done by default) |
| `gtd inbox` | | Shortcut for `list --status inbox` |
| `gtd triage <id>` | `-s/--status` (required) | Move an inbox item to a status |

### Date commands

| Command | Arguments | Description |
|---|---|---|
| `gtd add-date <title>` | `--next YYYY-MM-DD` (required), `-r/--recurrence PATTERN`, `-n/--notes` | Create a key date |
| `gtd advance-date <id>` | | Bump next occurrence by recurrence interval |
| `gtd list-dates` | `--within DAYS` (default: 14) | List dates within N days |

### View commands

| Command | Arguments | Description |
|---|---|---|
| `gtd view` | `-m/--mode` (heartbeat\|session\|full, default: session) | Generate context-optimized summary |

### Recurrence patterns

| Pattern | Example | Meaning |
|---|---|---|
| `weekly:<day>` | `weekly:monday` | Every week on that day |
| `biweekly` | `biweekly` | Every 2 weeks |
| `<N>w` | `6w` | Every N weeks |
| `monthly:<day>` | `monthly:1` | Monthly on day N (clamped to 28) |

### Task statuses

`inbox` → `next` / `active` / `waiting` / `someday` → `done`

### IDs

Tasks: `t001`, `t002`, ... Dates: `d001`, `d002`, ... Monotonic, never reused.

## LLM Integration Guide

### Claude Code / CLAUDE.md

Add this to your project's `CLAUDE.md`:

````markdown
## Task Management

Run `gtd view` at the start of each session for current task context.

- **Capture:** `gtd add "description"` (goes to inbox by default)
- **Complete:** `gtd done <id>`
- **Triage:** `gtd triage <id> --status next`
- **Key dates:** `gtd add-date "title" --next YYYY-MM-DD --recurrence biweekly`
- **Weekly review:** `gtd view --mode full`

Don't add tasks to markdown files — use `gtd` so tasks are structured and filtered.

Full command reference: https://github.com/wn-mitch/gtd#command-reference
````

Then set `GTD_DATA` in your shell profile so the tool knows where to store data.

### Always-on assistants (heartbeat integration)

If your assistant has periodic background checks, add a heartbeat instruction:

```
Run `gtd view --mode heartbeat` and surface any output that isn't GTD_OK.
```

The heartbeat view returns `GTD_OK` when nothing needs attention (~1 token). It only surfaces overdue tasks, items due within 2 days, upcoming dates, and untriaged inbox counts. Most heartbeats will return `GTD_OK`, keeping token costs near zero.

### Agentic frameworks (CrewAI, AutoGen, LangGraph, etc.)

The tool works as a subprocess — plain text to stdout, no API or server required.

```python
import subprocess

# Load task context at agent init
result = subprocess.run(["gtd", "view"], capture_output=True, text=True)
task_context = result.stdout

# Capture a task
subprocess.run(["gtd", "add", "Investigate flaky test", "--project", "infra"])

# Mark complete
subprocess.run(["gtd", "done", "t003"])
```

### Design choices for LLM usage

- **Short IDs** (`t001`, `d001`) — easy for models to reference without hallucinating
- **Structured statuses** — models can reason about transitions (inbox → next → done)
- **Auto-advancing dates** — recurring dates advance past today on each `view` call, one less thing to maintain
- **`GTD_OK` sentinel** — unambiguous "nothing to do" signal for background checks
- **Atomic JSON writes** — safe when heartbeats and main sessions share a data file
- **No interactivity** — every operation is a single command with deterministic output

## Data Format

`tasks.json` — structured JSON with auto-incrementing IDs. The tool creates it on first use.

```json
{
  "version": 1,
  "next_id": { "task": 8, "date": 5 },
  "tasks": [
    {
      "id": "t001",
      "title": "Write API docs",
      "status": "done",
      "project": "work",
      "due": null,
      "created": "2026-03-20",
      "completed": "2026-03-22",
      "notes": null,
      "waiting_on": null
    }
  ],
  "dates": [
    {
      "id": "d001",
      "title": "Team standup",
      "next_occurrence": "2026-03-24",
      "recurrence": "weekly:monday",
      "notes": null
    }
  ]
}
```

## Testing

```bash
cargo test                  # 75 tests (21 unit + 54 integration)
gtd --self-test             # quick smoke test against temp file
```
