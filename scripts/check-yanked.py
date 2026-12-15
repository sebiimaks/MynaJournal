#!/usr/bin/env python3
"""Check every crates.io version in Cargo.lock against the live sparse index."""

from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPException
import json
from pathlib import Path
import re
import sys
import time
import tomllib
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parent.parent
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def index_path(name):
    # https://doc.rust-lang.org/cargo/reference/registry-index.html#index-files
    if not re.fullmatch(r"[a-zA-Z0-9_-]+", name):
        raise ValueError(f"Invalid crate name: {name}")
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def fetch_index(name):
    request = Request(
        f"https://index.crates.io/{index_path(name)}",
        headers={"User-Agent": "MynaJournal dependency check"},
    )
    for attempt in range(3):
        try:
            with urlopen(request, timeout=20) as response:
                return response.read().splitlines()
        except (OSError, HTTPException) as error:
            if attempt == 2:
                raise ValueError(f"Failed to fetch index for {name}: {error}") from error
            time.sleep(2 ** attempt)


def check_locked(packages, fetch=fetch_index):
    locked = {}
    for package in packages:
        if package.get("source") == CRATES_IO:
            locked.setdefault(package["name"], {})[package["version"]] = package["checksum"]
    if not locked:
        raise ValueError("No locked crates.io dependencies")

    def check_crate(name):
        versions = locked[name]
        entries = {}
        for line in fetch(name):
            entry = json.loads(line)
            version = entry["vers"]
            if version in versions:
                if (
                    entry.get("name") != name
                    or entry.get("cksum") != versions[version]
                    or not isinstance(entry.get("yanked"), bool)
                    or version in entries
                ):
                    raise ValueError(f"Invalid index entry for {name} {version}")
                entries[version] = entry["yanked"]
        missing = versions.keys() - entries.keys()
        if missing:
            raise ValueError(f"Missing index entry for {name} {', '.join(sorted(missing))}")
        return [f"{name} {version}" for version, yanked in entries.items() if yanked]

    with ThreadPoolExecutor(max_workers=6) as pool:
        yanked = [item for batch in pool.map(check_crate, locked) for item in batch]
    if yanked:
        raise ValueError("Yanked crates.io versions:\n" + "\n".join(sorted(yanked)))
    return sum(map(len, locked.values()))


if __name__ == "__main__":
    try:
        lockfile = tomllib.loads((ROOT / "Cargo.lock").read_text())
        checked = check_locked(lockfile["package"])
        print(f"Checked {checked} locked crates.io versions. None are yanked.")
    except (ValueError, KeyError, TypeError, OSError) as error:
        print(f"Yanked dependency check failed: {error}", file=sys.stderr)
        sys.exit(1)
