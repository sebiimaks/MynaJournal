#!/usr/bin/env python3
"""Exercise migration against real failed directory-sync syscalls, without production hooks."""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parent.parent
TESTS = [
    "journal::durability_tests::failed_stage_directory_flush_preserves_legacy_journals",
    "journal::durability_tests::failed_recovery_flush_preserves_the_original_until_retry",
    "journal::durability_tests::failed_published_store_flush_preserves_the_original_key_header",
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--features", help="Additional Cargo features, e.g. git2/vendored-libgit2")
    parser.add_argument("--offline", action="store_true")
    arguments = parser.parse_args()
    system = platform.system()
    if system not in ("Darwin", "Linux"):
        parser.error("This syscall regression supports macOS and Linux")

    command = ["cargo", "test", "--locked", "--lib", "--no-run", "--message-format=json"]
    if arguments.features:
        command.extend(["--features", arguments.features])
    if arguments.offline:
        command.append("--offline")
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    sys.stderr.write(build.stderr)
    executables = []
    for line in build.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-message":
            sys.stderr.write(message["message"].get("rendered") or "")
        if (message.get("reason") == "compiler-artifact"
                and message.get("profile", {}).get("test")
                and message.get("target", {}).get("name") == "backend"
                and message.get("executable")):
            executables.append(message["executable"])
    if build.returncode:
        return build.returncode
    if len(executables) != 1:
        raise RuntimeError(f"Expected one backend test executable, found {executables}")

    with tempfile.TemporaryDirectory(prefix="myna-durability-") as temporary:
        directory = Path(temporary)
        library = directory / ("fault.dylib" if system == "Darwin" else "fault.so")
        compiler = shlex.split(os.environ.get("CC", "cc"))
        command = compiler + ["-std=c11", "-Wall", "-Wextra", "-Werror", "-fPIC"]
        command += ["-dynamiclib" if system == "Darwin" else "-shared",
                    str(ROOT / "scripts/journal-durability-fault.c"), "-o", str(library)]
        if system == "Linux":
            command.append("-ldl")
        subprocess.run(command, cwd=ROOT, check=True)
        environment = os.environ.copy()
        environment["MYNA_JOURNAL_DURABILITY_FAULT"] = str(directory / "enable-fault")
        environment["DYLD_INSERT_LIBRARIES" if system == "Darwin" else "LD_PRELOAD"] = str(library)
        for test in TESTS:
            run = subprocess.run(
                [executables[0], test, "--exact", "--ignored", "--nocapture", "--test-threads=1"],
                cwd=ROOT, env=environment, capture_output=True, text=True,
            )
            sys.stdout.write(run.stdout)
            sys.stderr.write(run.stderr)
            if run.returncode:
                return run.returncode
            failures = re.findall(r"MYNA_DURABILITY_INJECTED_TOTAL=(\d+)", run.stderr)
            if len(failures) != 1 or int(failures[0]) == 0:
                raise RuntimeError("The fault injector did not report any failed directory flushes")
            if "1 passed" not in run.stdout:
                raise RuntimeError("The required durability regression did not run")
    return 0


if __name__ == "__main__":
    sys.exit(main())
