# gtd

GTD task and key date manager. Rust CLI, minimal dependencies.

Built for LLM assistant workspaces — but works standalone.

## Install

```bash
cargo install --path . --root ~/.local
```

Set `GTD_DATA` env var to point at your data file, e.g. `export GTD_DATA=~/.gtd/tasks.json`. Creates the file on first use.

## Tasks

```bash
gtd add "Buy groceries"                          # → inbox
gtd add "Deploy v2" --status next --project work --due 2026-04-01
gtd done t003
gtd drop t004                                    # mark done with [dropped] note
gtd edit t002 --status waiting --waiting-on "PR review"
gtd show t002
gtd list                                         # active tasks (excludes done)
gtd list --status next --project work
gtd inbox                                        # inbox items only
gtd triage t007 --status next
```

## Key Dates

```bash
gtd add-date "D&D night" --next 2026-03-24 --recurrence weekly:monday
gtd add-date "Dentist" --next 2026-04-15        # one-time
gtd advance-date d001                            # bump by recurrence interval
gtd list-dates                                   # within 14 days
gtd list-dates --within 30
```

Recurrence patterns: `weekly:monday`, `biweekly`, `6w`, `monthly:1`.

## Views

Three modes optimized for different LLM context budgets:

### `gtd view --mode heartbeat`

Minimal. Only surfaces items needing immediate attention. Returns `GTD_OK` if nothing is due — a single token for quiet heartbeats.

```
## GTD Pulse
OVERDUE: t003 Book dentist appointment (due 2026-03-20)
DUE: t005 Submit expense report (due 2026-03-23)
UPCOMING: d001 Team standup (2026-03-24)
INBOX(2): 2 items need triage
```

### `gtd view` (session mode, default)

Working context. Active tasks, upcoming dates, hidden counts for someday/inbox.

```
## GTD Status
ACTIVE:
  t002 Migrate auth service [work]
NEXT:
  t004 Set up CI pipeline [infra]
  t005 Submit expense report [personal] (due 2026-03-23)
WAITING:
  t006 Budget approval [work] — waiting on: finance team
SOMEDAY(3 hidden — use `gtd list --status someday`)

UPCOMING DATES (14d):
  d001 Team standup (2026-03-24) weekly:monday
  d002 1:1 with manager (2026-03-30) biweekly
  d003 Sprint retro (2026-04-06) biweekly
```

### `gtd view --mode full`

Everything. For weekly GTD reviews.

```
## GTD Full Review

### Next
- t004 Set up CI pipeline [infra]
- t005 Submit expense report [personal] (due 2026-03-23)

### Waiting
- t006 Budget approval [work] — waiting on: finance team
  Notes: Submitted 2026-03-17, pending VP sign-off

### Someday
- t007 Evaluate new ORM [infra]
- t008 Home server project [hobby]

### Recently Done (7d)
- t001 Initial workspace setup [infra] (done 2026-03-20)

### All Dates
- d001 Team standup — weekly:monday — next: 2026-03-24
- d002 1:1 with manager — biweekly — next: 2026-03-30
- d003 Sprint retro — biweekly — next: 2026-04-06
- d004 Dentist — 6w — next: 2026-04-21
  Notes: Dr. Smith, downtown office
```

Recurring dates auto-advance past today on each `view` call.

## Testing

```bash
cargo test                  # full test suite
gtd --self-test             # quick smoke test against temp file
```

## Data Format

`tasks.json` — structured JSON with auto-incrementing IDs (`t001`, `d001`).

Task statuses: `inbox` → `next` / `active` / `waiting` / `someday` → `done`.
