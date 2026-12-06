#!/usr/bin/env python3

import os
import subprocess
import sys
from datetime import datetime

COLOR_ENABLED: bool = sys.stderr.isatty() and not os.environ.get("NO_COLOR")


def _label(text: str, code: str) -> str:
    return (
        f"\x1b[1;{code}m{text}\x1b[0m\x1b[1m:\x1b[0m" if COLOR_ENABLED else f"{text}:"
    )


def warn(message: str) -> None:
    print(_label("warning", "33"), message, file=sys.stderr)


def error(message: str) -> None:
    print(_label("error", "31"), message, file=sys.stderr)


TESTS_DIRECTORY: str = os.path.join("tests")
PETAL_CLI_EXECUTABLE: str = os.path.join("target", "debug", "petal-cli")

if not os.path.exists(PETAL_CLI_EXECUTABLE) or not os.path.isfile(PETAL_CLI_EXECUTABLE):
    error(f"Could not find `petal-cli` executable at `{PETAL_CLI_EXECUTABLE}`")
    sys.exit(1)

if not os.path.exists(TESTS_DIRECTORY):
    error("Could not find `tests` directory, run this script from the repository root!")
    sys.exit(1)

cli_last_modified: float = os.path.getmtime(PETAL_CLI_EXECUTABLE)
cli_last_modified_str: datetime = datetime.fromtimestamp(cli_last_modified)

print(
    f"Using `petal-cli` from `{PETAL_CLI_EXECUTABLE}`, last modified {cli_last_modified_str:%Y-%m-%d %H:%M:%S}"
)

passed: int = 0
failed: int = 0

for file in os.listdir(TESTS_DIRECTORY):
    if not file.endswith(".petal"):
        continue

    result = subprocess.run(
        [PETAL_CLI_EXECUTABLE, os.path.join(TESTS_DIRECTORY, file)],
        capture_output=True,
        check=False,
        text=True,
    )

    if result.returncode == 0:
        passed += 1
    else:
        failed += 1

        error(f"`{file}` failed to compile, see the output below for more information")
        if len(result.stdout):
            print(result.stdout)

        if len(result.stderr):
            print(result.stderr)

print(f"{passed} tests passed, {failed} tests failed")
if failed:
    sys.exit(1)
