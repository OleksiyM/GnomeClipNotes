#!/usr/bin/env python3
"""Portable CLI wrapper over `gnome-clip-notes --bridge` for AI agents and scripts."""

from __future__ import annotations

import argparse
import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any


def is_executable(path: str | None) -> bool:
    return bool(path) and os.path.isfile(path) and os.access(path, os.X_OK)


def discover_local_binaries() -> list[str]:
    env_bin = os.environ.get("GCN_BRIDGE_BIN", "").strip()
    if env_bin:
        expanded = os.path.expanduser(env_bin)
        if not is_executable(expanded):
            raise RuntimeError(f"GCN_BRIDGE_BIN is not an executable file: {expanded}")
        return [expanded]

    home = Path.home()
    candidates = [
        str(home / "Applications" / "GnomeClipNotes" / "gnome-clip-notes"),
        shutil.which("gnome-clip-notes") or "",
        str(home / ".local" / "bin" / "gnome-clip-notes"),
    ]
    seen: set[str] = set()
    resolved: list[str] = []
    for cand in candidates:
        if not cand:
            continue
        real = os.path.realpath(cand)
        if real not in seen and is_executable(cand):
            seen.add(real)
            resolved.append(cand)
    return resolved


def build_ssh_command(ssh_host: str, remote_bin: str = "") -> list[str]:
    host = ssh_host.strip()
    if not host or host.startswith("-") or any(c.isspace() for c in host) or "\0" in host:
        raise RuntimeError(f"Invalid SSH host: {ssh_host!r}")

    if any(ch in remote_bin for ch in ("\0", "\r", "\n")):
        raise RuntimeError("Invalid remote binary path: control characters are not allowed")

    dbus_init = (
        'if [ -z "$DBUS_SESSION_BUS_ADDRESS" ] && [ -S "/run/user/$(id -u)/bus" ]; then '
        'export DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"; fi'
    )
    if remote_bin:
        if remote_bin.startswith("~/"):
            remote_exec = f'"$HOME"/{shlex.quote(remote_bin[2:])}'
        else:
            remote_exec = shlex.quote(remote_bin)
        remote_cmd = f"{dbus_init}; exec {remote_exec} --bridge"
    else:
        remote_cmd = (
            f"{dbus_init}; "
            'if command -v gnome-clip-notes >/dev/null 2>&1; then exec gnome-clip-notes --bridge; '
            'elif [ -x "$HOME/Applications/GnomeClipNotes/gnome-clip-notes" ]; then exec "$HOME/Applications/GnomeClipNotes/gnome-clip-notes" --bridge; '
            'elif [ -x "$HOME/.local/bin/gnome-clip-notes" ]; then exec "$HOME/.local/bin/gnome-clip-notes" --bridge; '
            'else echo "gnome-clip-notes not found on remote host" >&2; exit 127; fi'
        )
    return [
        "ssh",
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ServerAliveInterval=30",
        "-o",
        "ServerAliveCountMax=3",
        "--",
        host,
        remote_cmd,
    ]


class BridgeError(RuntimeError):
    def __init__(self, code: str, message: str, details: Any = None) -> None:
        super().__init__(f"{code}: {message}")
        self.code = code
        self.message = message
        self.details = details or {}


def call_bridge_once(cmd: list[str], requests: list[tuple[str, dict[str, Any]]]) -> list[dict[str, Any]]:
    payload = "".join(
        json.dumps({"request_id": idx + 1, "method": method, "params": params}, ensure_ascii=False) + "\n"
        for idx, (method, params) in enumerate(requests)
    )
    proc = subprocess.run(
        cmd,
        input=payload,
        text=True,
        capture_output=True,
        timeout=30,
    )
    if proc.returncode != 0 and not proc.stdout.strip():
        err_msg = proc.stderr.strip() or f"exit code {proc.returncode}"
        raise RuntimeError(f"Bridge command failed ({' '.join(cmd[:2])}): {err_msg}")

    responses: dict[int, dict[str, Any]] = {}
    for raw_line in proc.stdout.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("type") == "response" and isinstance(msg.get("request_id"), int):
            responses[msg["request_id"]] = msg

    results: list[dict[str, Any]] = []
    for idx in range(len(requests)):
        req_id = idx + 1
        resp = responses.get(req_id)
        if resp is None:
            err_tail = proc.stderr.strip()
            raise RuntimeError(f"Missing response for request #{req_id}" + (f": {err_tail}" if err_tail else ""))
        if not resp.get("ok"):
            err = resp.get("error") or {}
            raise BridgeError(
                str(err.get("code", "UNKNOWN_ERROR")),
                str(err.get("message", "Unknown bridge error")),
                err.get("details"),
            )
        results.append(resp.get("result"))
    return results


def invoke(
    requests: list[tuple[str, dict[str, Any]]],
    bin_override: str | None = None,
    ssh_host: str | None = None,
) -> list[dict[str, Any]]:
    effective_ssh = (ssh_host if ssh_host is not None else os.environ.get("GCN_SSH_HOST", "")).strip()
    if effective_ssh:
        remote_bin = (
            bin_override
            if bin_override is not None
            else os.environ.get("GCN_REMOTE_BRIDGE_BIN", "")
        ).strip()
        cmd = build_ssh_command(effective_ssh, remote_bin)
        return call_bridge_once(cmd, requests)

    if bin_override:
        expanded = os.path.expanduser(bin_override.strip())
        if not is_executable(expanded):
            raise RuntimeError(f"Bridge binary is not executable: {expanded}")
        return call_bridge_once([expanded, "--bridge"], requests)

    binaries = discover_local_binaries()
    if not binaries:
        raise RuntimeError(
            "gnome-clip-notes binary not found. Set GCN_BRIDGE_BIN or install GnomeClipNotes."
        )

    last_unknown_err: BridgeError | None = None
    for binary in binaries:
        try:
            return call_bridge_once([binary, "--bridge"], requests)
        except BridgeError as err:
            if err.code == "INVALID_REQUEST" and "Unknown method" in err.message:
                last_unknown_err = err
                continue
            raise
    assert last_unknown_err is not None
    raise last_unknown_err


def read_content_arg(content: str | None, use_stdin: bool) -> str:
    if use_stdin:
        return sys.stdin.read()
    if content is None:
        raise RuntimeError("Either --content or --stdin is required.")
    return content


def print_human(cmd: str, result: Any) -> None:
    if cmd == "ping":
        print(f"GnomeClipNotes bridge v{result.get('version')} (max_content={result.get('max_content')} bytes)")
    elif cmd == "folders":
        for f in result.get("folders", []):
            print(f"[{f['id']}] {f['name']} ({f['item_count']} items)")
    elif cmd == "filters":
        print(f"classification_enabled={result.get('classification_enabled')} comments_enabled={result.get('comments_enabled')}")
        print("Sources:", ", ".join(result.get("sources") or []) or "(none)")
        for cat in result.get("categories") or []:
            children = ", ".join(f"{c['name']}#{c['id']}" for c in cat.get("children") or [])
            print(f"Category [{cat['id']}] {cat['name']}" + (f": {children}" if children else ""))
    elif cmd == "list":
        for it in result.get("items", []):
            pin = " [PINNED]" if (it.get("pinned_at") or 0) > 0 else ""
            title = it.get("title") or f"Note #{it['id']}"
            print(f"#{it['id']}{pin} {title} (rev={it['revision']})")
    elif cmd == "search":
        items = result.get("items", [])
        if not items:
            print("No matching items.")
            return
        for it in items:
            pin = " [PINNED]" if (it.get("pinned_at") or 0) > 0 else ""
            title = it.get("title") or f"Note #{it['id']}"
            src = f" · {it['source']}" if it.get("source") else ""
            print(f"#{it['id']} [{it['folder_name']}]{pin} {title} ({it['kind']}{src})")
            if it.get("snippet"):
                print(f"   {it['snippet']}")
    elif cmd in ("read", "create"):
        pin = " [PINNED]" if (result.get("pinned_at") or 0) > 0 else ""
        title = result.get("title") or f"Note #{result['id']}"
        print(f"#{result['id']} (folder={result.get('folder_id')}){pin} {title}")
        print(f"revision: {result.get('revision')}")
        print("---")
        print(result.get("content", ""))
    elif cmd == "details":
        print(json.dumps(result, ensure_ascii=False, indent=2))
    elif cmd == "save":
        print(f"Saved #{result['id']} (revision={result['revision']}, updated_at={result['updated_at']})")
    elif cmd == "rename":
        print(f"Renamed #{result['id']} -> {result['title']!r} (revision={result['revision']})")
    elif cmd == "move":
        print(f"Moved #{result['id']} -> folder {result['folder_id']} (pinned_at={result['pinned_at']}, revision={result['revision']})")


def build_parser() -> argparse.ArgumentParser:
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--json", action="store_true", help="Print raw JSON result")
    common.add_argument("--bin", dest="bin_path", default=None, help="Override gnome-clip-notes binary path")
    common.add_argument("--ssh", dest="ssh_host", default=None, help="Run bridge over SSH on user@host")

    parser = argparse.ArgumentParser(
        description="CLI client for gnome-clip-notes --bridge",
        parents=[common],
    )
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("ping", parents=[common], help="Check bridge version and limits")

    p_folders = sub.add_parser("folders", parents=[common], help="List folders")
    p_folders.add_argument("--include-history", action="store_true", help="Include History (id=0)")

    sub.add_parser("filters", parents=[common], help="List available sources and classification categories")

    p_list = sub.add_parser("list", parents=[common], help="List items in a folder")
    p_list.add_argument("folder_id", type=int, help="Folder ID (0=History, 1=Notes, >=2=custom)")
    p_list.add_argument("--limit", type=int, default=None, help="Maximum items to return")
    p_list.add_argument("--offset", type=int, default=None, help="Pagination offset")

    p_search = sub.add_parser("search", parents=[common], help="Search items with filters")
    p_search.add_argument("query", nargs="?", default="", help="Case-insensitive substring query")
    p_search.add_argument("--folder", type=int, default=None, help="Restrict to folder ID")
    p_search.add_argument("--include-history", action="store_true", help="Include History when searching all folders")
    p_search.add_argument("--kind", choices=["text", "link"], default="", help="Filter by kind")
    p_search.add_argument("--source", default="", help="Exact source app name")
    p_search.add_argument("--since", type=int, default=0, help="Created at >= unix seconds")
    p_search.add_argument("--until", type=int, default=0, help="Created at <= unix seconds")
    p_search.add_argument("--category", type=int, default=None, help="Category ID (0=unclassified)")
    p_search.add_argument("--subcategory", type=int, default=None, help="Subcategory ID")
    p_search.add_argument("--comment", default="", help="Substring match in annotation comment")
    pin_group = p_search.add_mutually_exclusive_group()
    pin_group.add_argument("--pinned", action="store_true", help="Only pinned items")
    pin_group.add_argument("--unpinned", action="store_true", help="Only unpinned items")
    p_search.add_argument("--limit", type=int, default=50, help="Limit (1..=200, default 50)")
    p_search.add_argument("--offset", type=int, default=0, help="Offset (default 0)")

    p_read = sub.add_parser("read", parents=[common], help="Read full item content")
    p_read.add_argument("id", type=int, help="Item ID")

    p_details = sub.add_parser("details", parents=[common], help="Read item metadata & annotations")
    p_details.add_argument("id", type=int, help="Item ID")

    p_create = sub.add_parser("create", parents=[common], help="Create a new note in Notes (folder_id=1)")
    p_create.add_argument("--title", default=None, help="Optional note title")
    c_src = p_create.add_mutually_exclusive_group(required=True)
    c_src.add_argument("--content", default=None, help="Note Markdown/text content")
    c_src.add_argument("--stdin", action="store_true", help="Read content from stdin")

    p_save = sub.add_parser("save", parents=[common], help="Save edits to an existing note (not History)")
    p_save.add_argument("id", type=int, help="Note ID")
    p_save.add_argument("--title", default=None, help="Optional new title")
    p_save.add_argument("--revision", default=None, help="Expected revision token (auto-fetched if omitted)")
    s_src = p_save.add_mutually_exclusive_group(required=True)
    s_src.add_argument("--content", default=None, help="Updated content")
    s_src.add_argument("--stdin", action="store_true", help="Read updated content from stdin")

    p_rename = sub.add_parser("rename", parents=[common], help="Rename an existing note (not History)")
    p_rename.add_argument("id", type=int, help="Note ID")
    p_rename.add_argument("title", help="New title (empty string clears title)")
    p_rename.add_argument("--revision", default=None, help="Optional expected revision token")

    p_move = sub.add_parser("move", parents=[common], help="Move a note to another folder (not History)")
    p_move.add_argument("id", type=int, help="Note ID")
    p_move.add_argument("folder_id", type=int, help="Destination folder ID (>= 1)")
    p_move.add_argument("--revision", default=None, help="Optional expected revision token")

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    cmd = args.command

    try:
        if cmd == "ping":
            result = invoke([("ping", {})], args.bin_path, args.ssh_host)[0]
        elif cmd == "folders":
            result = invoke(
                [("list_folders", {"include_history": bool(args.include_history)})],
                args.bin_path,
                args.ssh_host,
            )[0]
        elif cmd == "filters":
            result = invoke([("list_filters", {})], args.bin_path, args.ssh_host)[0]
        elif cmd == "list":
            params: dict[str, Any] = {"folder_id": args.folder_id}
            if args.limit is not None:
                params["limit"] = args.limit
            if args.offset is not None:
                params["offset"] = args.offset
            result = invoke([("list_items", params)], args.bin_path, args.ssh_host)[0]
        elif cmd == "search":
            pinned = True if args.pinned else (False if args.unpinned else None)
            params = {
                "query": args.query,
                "folder_id": args.folder,
                "include_history": bool(args.include_history),
                "kind": args.kind,
                "source": args.source,
                "since": args.since,
                "until": args.until,
                "category_id": args.category,
                "subcategory_id": args.subcategory,
                "comment": args.comment,
                "pinned": pinned,
                "limit": args.limit,
                "offset": args.offset,
            }
            result = invoke([("search_items", params)], args.bin_path, args.ssh_host)[0]
        elif cmd == "read":
            result = invoke([("read_item", {"id": args.id})], args.bin_path, args.ssh_host)[0]
        elif cmd == "details":
            result = invoke([("read_item_details", {"id": args.id})], args.bin_path, args.ssh_host)[0]
        elif cmd == "create":
            content = read_content_arg(args.content, args.stdin)
            params = {"content": content}
            if args.title is not None:
                params["title"] = args.title
            result = invoke([("create_item", params)], args.bin_path, args.ssh_host)[0]
        elif cmd == "save":
            content = read_content_arg(args.content, args.stdin)
            rev = args.revision
            if not rev:
                item = invoke([("read_item", {"id": args.id})], args.bin_path, args.ssh_host)[0]
                rev = item["revision"]
            params = {"id": args.id, "content": content, "expected_revision": rev}
            if args.title is not None:
                params["title"] = args.title
            result = invoke([("save_item", params)], args.bin_path, args.ssh_host)[0]
        elif cmd == "rename":
            params = {"id": args.id, "title": args.title}
            if args.revision is not None:
                params["expected_revision"] = args.revision
            result = invoke([("rename_item", params)], args.bin_path, args.ssh_host)[0]
        elif cmd == "move":
            params = {"id": args.id, "folder_id": args.folder_id}
            if args.revision is not None:
                params["expected_revision"] = args.revision
            result = invoke([("move_item", params)], args.bin_path, args.ssh_host)[0]
        else:
            parser.error(f"Unknown command: {cmd}")
            return 2

        if args.json:
            print(json.dumps(result, ensure_ascii=False, indent=2))
        else:
            print_human(cmd, result)
        return 0
    except Exception as exc:
        print(f"Error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
