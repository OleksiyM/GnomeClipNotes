#!/usr/bin/env python3
"""Build deterministic release archives for GnomeClipNotes Companion."""

from __future__ import annotations

import argparse
import gzip
import json
import os
from pathlib import Path
import platform
import re
import shutil
import tarfile
import tempfile
import tomllib

APP_ID = "io.github.OleksiyM.GnomeClipNotes.Companion"
BINARY_REL = "target/release/gnome-clip-notes-companion"
DATA_FILES = (
    f"{APP_ID}.svg",
    f"{APP_ID}.desktop.in",
)
ROOT_FILES = (
    "LICENSE",
    "README.md",
    "install-companion.sh",
    "uninstall-companion.sh",
)
NAME = re.compile(r"^[A-Za-z0-9._-]+$")


def os_release(path: Path = Path("/etc/os-release")) -> dict[str, str]:
    values: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if "=" not in line or line.startswith(("#", " ")):
            continue
        key, value = line.split("=", 1)
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
            value = value[1:-1]
        values[key] = value
    return values


def checked_label(value: str, label: str) -> str:
    if not value or not NAME.fullmatch(value):
        raise ValueError(f"invalid {label}: {value!r}")
    return value


def platform_labels() -> tuple[str, str, str]:
    release = os_release()
    actual = (release.get("ID", ""), release.get("VERSION_ID", ""), platform.machine())
    requested = tuple(
        os.environ.get(name, actual[index])
        for index, name in enumerate(("GCN_PACKAGE_OS_ID", "GCN_PACKAGE_OS_VERSION", "GCN_PACKAGE_ARCH"))
    )
    labels = (
        checked_label(requested[0], "OS ID"),
        checked_label(requested[1], "OS version"),
        checked_label(requested[2], "architecture"),
    )
    for label, wanted, host in zip(("OS ID", "OS version", "architecture"), labels, actual):
        if wanted != host:
            raise ValueError(f"{label} override {wanted!r} does not match build host {host!r}")
    return labels


def safe_copy(source: Path, destination: Path, mode: int | None = None) -> None:
    if source.is_symlink() or not source.is_file():
        raise ValueError(f"required package file is not a regular file: {source}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    os.chmod(destination, mode if mode is not None else 0o644)


def package(project: Path, output: Path) -> Path:
    with (project / "Cargo.toml").open("rb") as stream:
        version = tomllib.load(stream)["package"]["version"]
    os_id, version_id, arch = platform_labels()
    package_name = f"gnome-clip-notes-companion-{version}-{arch}"
    required = [
        project / BINARY_REL,
        *(project / "data" / path for path in DATA_FILES),
        *(project / path for path in ROOT_FILES),
    ]
    missing = [str(path.relative_to(project)) for path in required if not path.exists()]
    if missing:
        raise ValueError("missing package inputs: " + ", ".join(missing))
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gcn-companion-release-") as raw:
        stage = Path(raw) / package_name
        safe_copy(project / BINARY_REL, stage / BINARY_REL, 0o755)
        for data_file in DATA_FILES:
            safe_copy(project / "data" / data_file, stage / "data" / data_file, 0o644)
        for root_file in ROOT_FILES:
            safe_copy(
                project / root_file,
                stage / root_file,
                0o755 if root_file.endswith(".sh") else 0o644,
            )
        manifest = {
            "format": 1,
            "version": version,
            "platform": {"id": os_id, "version_id": version_id, "arch": arch},
            "app_id": APP_ID,
        }
        manifest["files"] = sorted(
            [*(path.relative_to(stage).as_posix() for path in stage.rglob("*") if path.is_file()), "release.json"]
        )
        (stage / "release.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        archive = output / f"{package_name}.tar.gz"
        with archive.open("wb") as raw_out, gzip.GzipFile(
            fileobj=raw_out, mode="wb", mtime=0, compresslevel=9
        ) as compressed:
            with tarfile.open(fileobj=compressed, mode="w", format=tarfile.PAX_FORMAT) as tar:
                for path in sorted(stage.rglob("*")):
                    relative = path.relative_to(stage.parent).as_posix()
                    info = tar.gettarinfo(path, arcname=relative)
                    if info.issym() or info.islnk() or not (info.isdir() or info.isfile()):
                        raise ValueError(f"unsupported package entry: {relative}")
                    info.uid = info.gid = 0
                    info.uname = info.gname = ""
                    info.mtime = 0
                    info.mode = 0o755 if info.isdir() or os.access(path, os.X_OK) else 0o644
                    with path.open("rb") if info.isfile() else tempfile.TemporaryFile() as stream:
                        tar.addfile(info, stream if info.isfile() else None)
    return archive


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--project-dir", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--output-dir", type=Path, default=None)
    args = parser.parse_args()
    output = args.output_dir or args.project_dir / "dist"
    try:
        archive = package(args.project_dir.resolve(), output.resolve())
    except (OSError, ValueError, json.JSONDecodeError, tomllib.TOMLDecodeError) as error:
        parser.error(str(error))
    print(f"Created {archive}")


if __name__ == "__main__":
    main()
