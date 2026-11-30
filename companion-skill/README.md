# GnomeClipNotes Agent Skill (`companion-skill/`)

A portable, zero-dependency skill package (`SKILL.md` + `scripts/gcn_bridge.py`)
that lets AI agents search, read, create, edit, rename, and organize notes — and
search/read clipboard history — via `gnome-clip-notes --bridge`.

Compatible with **Antigravity**, **Codex**, **Claude Code**, **OpenClaw**, and
other `SKILL.md`-compatible agents.

- **Recommended host version:** GnomeClipNotes **`1.7.0+`** (supports `search`,
  `filters`, `create`, `rename`, `move`, and `list --limit/--offset`).
- **Minimum version:** `1.6.0+` (basic `ping`, `folders`, `list`, `read`, `save`).
- **Requirement:** Python 3 (standard library only, no `pip install` needed).

---

## Quick Install (for AI agents & humans)

Copy or symlink `companion-skill/gnome-clip-notes` into your agent's skills
directory and make `scripts/gcn_bridge.py` executable:

| Agent / Tool | Target skill directory |
| --- | --- |
| **Antigravity** | `~/.gemini/config/skills/gnome-clip-notes` |
| **Codex** | `~/.codex/skills/gnome-clip-notes` |
| **Claude Code** | `~/.claude/skills/gnome-clip-notes` |
| **OpenClaw** | `~/.openclaw/skills/gnome-clip-notes` |

Example (symlink from a local checkout):

```sh
chmod +x companion-skill/gnome-clip-notes/scripts/gcn_bridge.py
ln -sfn "$PWD/companion-skill/gnome-clip-notes" ~/.gemini/config/skills/gnome-clip-notes
```

### Prompt you can hand directly to your AI agent

> Install the `gnome-clip-notes` skill from `companion-skill/gnome-clip-notes`
> into your skills directory, ensure `scripts/gcn_bridge.py` is executable, and
> verify access by running `python3 <installed-skill-dir>/scripts/gcn_bridge.py ping`.

---

## Remote / macOS Setup (over SSH)

If your AI agent runs on macOS or another machine while **GnomeClipNotes** runs
on a Linux desktop, use SSH with key-based authentication (`BatchMode=yes`):

1. Export `GCN_SSH_HOST=user@linux-host` (or an alias from `~/.ssh/config`) in
   the agent environment, **or** pass `--ssh user@linux-host` to `gcn_bridge.py`.
2. Leave `GCN_REMOTE_BRIDGE_BIN` unset unless `gnome-clip-notes` is installed in
   a non-standard path (the remote command auto-detects `PATH`,
   `~/Applications/GnomeClipNotes/gnome-clip-notes`, and
   `~/.local/bin/gnome-clip-notes`, and sets `DBUS_SESSION_BUS_ADDRESS`).
3. Verify connectivity:

   ```sh
   python3 <skill-dir>/scripts/gcn_bridge.py --ssh user@linux-host ping
   python3 <skill-dir>/scripts/gcn_bridge.py --ssh user@linux-host folders
   ```

---

## Customizing for Your Workflow

After installing the skill (or copying `companion-skill/gnome-clip-notes/` so
you own your local copy), edit the **`## User Customization (Optional)`** section
at the bottom of your installed `SKILL.md` to teach the agent your habits.

### 1. Voice-to-Notes Cleanup (Dictation)

Tell the agent how to structure spoken thoughts without inventing details:

```markdown
- When I dictate a thought or voice note, remove filler words, format it as clean
  Markdown (short title, bullet points or paragraphs), preserve all concrete facts
  and names, and save it to `Notes` unless I specify another folder.
```

### 2. Automatic Folder Routing

Run `python3 <skill-dir>/scripts/gcn_bridge.py folders` once to see your folder
IDs, then list your routing rules in `SKILL.md`:

```markdown
- Folder routing:
  - Project ideas / product specs -> create in Notes, then `move <id> 10` (Projects)
  - Quick commands / snippets -> create in Notes, then `move <id> 20` (Snippets)
  - Anything else -> keep in `Notes` (folder ID `1`).
```

### 3. Language, Tone & Confirmation Rules

```markdown
- Default language for generated note titles and summaries: English (or Russian).
- Always ask for confirmation before overwriting an existing note with `save`;
  creating a brand-new note in `Notes` does not require extra confirmation.
- Default SSH target when running remotely: always pass `--ssh linux-desktop`.
```

---

## Command Reference

Run `python3 <skill-dir>/scripts/gcn_bridge.py --help` or `<subcommand> --help`
for all flags:

- `ping`, `folders [--include-history]`, `filters`
- `list <folder_id> [--limit N] [--offset M]`
- `search [QUERY] [--folder ID] [--include-history] [--kind text|link] [--source SRC] [--since TS] [--until TS] [--category ID] [--subcategory ID] [--comment TEXT] [--pinned | --unpinned] [--limit N] [--offset M]`
- `read <id>`, `details <id>`
- `create (--content TEXT | --stdin) [--title TITLE]`
- `save <id> (--content TEXT | --stdin) [--title TITLE] [--revision REV]`
- `rename <id> <title> [--revision REV]`
- `move <id> <folder_id> [--revision REV]`
