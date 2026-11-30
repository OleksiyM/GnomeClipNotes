---
name: gnome-clip-notes
description: Search, read, create, edit, rename, and organize local notes and read clipboard history in GnomeClipNotes via its headless `--bridge` protocol. Use when the user asks to find or look up notes or clipboard snippets, save a new note (including from dictated/spoken thoughts), update an existing note, rename a note, or move a note between folders.
---

# GnomeClipNotes Bridge Skill

Use the bundled helper script `scripts/gcn_bridge.py` located inside the same
directory as this `SKILL.md` file to interact with **GnomeClipNotes** over
`gnome-clip-notes --bridge`.

Resolve the helper path relative to this skill directory (for example,
`~/.gemini/config/skills/gnome-clip-notes/scripts/gcn_bridge.py`,
`~/.codex/skills/gnome-clip-notes/scripts/gcn_bridge.py`,
`~/.claude/skills/gnome-clip-notes/scripts/gcn_bridge.py`, or
`~/.openclaw/skills/gnome-clip-notes/scripts/gcn_bridge.py`).

## Rules & Safety

1. **Never open or modify `data.db` directly.** Always use `scripts/gcn_bridge.py`
   so revision tokens, bounds (`1 MiB`), and D-Bus UI refresh signals stay intact.
2. **`History` (`folder_id=0`) is strictly read-only.** Never try to edit,
   rename, or move items in `History`, or move notes into `History`.
3. **Search smartly before reading full bodies.** Clipboard history can contain
   thousands of entries. Prefer `search` (with `--limit` and filters) or
   `list --limit` rather than dumping whole folders.
4. **Read before modifying.** When updating an existing note, `read` it first so
   you do not overwrite newer edits. Only create, edit, rename, or move notes
   when the user asked for it.
5. **Creation lands in `Notes` (`folder_id=1`).** To file a new note into a
   custom folder, run `create` first and then `move <id> <folder_id>` (moving a
   pinned note to a different folder unpins it).
6. **Respect feature switches.** Categories/subcategories and comments returned
   by `filters` and `details` obey `classification_enabled` and
   `comments_enabled` in GnomeClipNotes settings.

## Commands

All commands accept `--json` for structured output, `--bin PATH` (or
`GCN_BRIDGE_BIN`) to pick a specific binary, and `--ssh user@host` (or
`GCN_SSH_HOST`) to talk to a remote Linux host over SSH (with optional
`GCN_REMOTE_BRIDGE_BIN`).

```sh
GCN="<skill-dir>/scripts/gcn_bridge.py"

# 1. Inspect bridge & collections
python3 "$GCN" ping
python3 "$GCN" folders                    # Notes + custom folders
python3 "$GCN" folders --include-history  # Include History (id=0)
python3 "$GCN" filters                    # Available sources & categories

# 2. Search across notes (excludes History unless --include-history is passed)
python3 "$GCN" search "docker compose" --limit 20
python3 "$GCN" search --folder 1 --pinned
python3 "$GCN" search "token" --include-history --kind text --source Firefox --limit 10
python3 "$GCN" list 0 --limit 15 --offset 0

# 3. Read a note or clipboard item
python3 "$GCN" read 42
python3 "$GCN" details 42

# 4. Create a new note in Notes (folder_id=1), save edits, rename, move
python3 "$GCN" create --title "Release checklist" --content "- Run tests"
printf "# Title\n\nBody\n" | python3 "$GCN" create --title "Piped note" --stdin
python3 "$GCN" save 42 --content "Updated Markdown body"
python3 "$GCN" rename 42 "New title"
python3 "$GCN" move 42 10
```

## User Customization (Optional)

Add personal rules below after installing the skill (do not commit personal
preferences back to the public repository):

<!-- Examples:
- Default SSH target when running from macOS: use `--ssh user@linux-box` (or set `GCN_SSH_HOST`).
- Voice dictation workflow: clean up filler words, structure spoken thoughts into concise Markdown with a clear title, preserve factual meaning, and ask before filing into a custom folder if ambiguous.
- Folder routing: save work tasks to folder ID 10, reading notes to folder ID 14.
- Preferred note language: Russian / English.
-->
