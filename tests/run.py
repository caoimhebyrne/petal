#!/usr/bin/env python3

import os
import re
import subprocess
import sys
import tempfile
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

# How long a compiled test can run for, so that a broken loop does not hang the runner.
TIMEOUT_SECONDS: int = 10

# A test declares the exit code that it expects with a comment, e.g. `// exit: 5`.
EXIT_CODE_PATTERN: re.Pattern[str] = re.compile(r"^// exit: (\d+)$", re.MULTILINE)
MAIN_PATTERN: re.Pattern[str] = re.compile(r"^func main\(", re.MULTILINE)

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


def run_test(file: str, output_directory: str) -> bool:
    """Compiles a test, and runs it if it has a `main` function. Returns whether it passed."""
    path: str = os.path.join(TESTS_DIRECTORY, file)

    with open(path, encoding="utf-8") as source_file:
        source: str = source_file.read()

    has_main: bool = MAIN_PATTERN.search(source) is not None
    expected = EXIT_CODE_PATTERN.search(source)

    if has_main and expected is None:
        error(f"`{file}` has a `main` function, but no `// exit: <code>` comment")
        return False

    # Without a `main` function, the test cannot be linked into an executable, so it is only compiled.
    command: list[str] = [PETAL_CLI_EXECUTABLE, path]
    executable: str = os.path.join(output_directory, os.path.splitext(file)[0])
    if has_main:
        command += ["-o", executable]

    result = subprocess.run(command, capture_output=True, check=False, text=True)

    if result.returncode != 0:
        error(f"`{file}` failed to compile, see the output below for more information")
        if len(result.stdout):
            print(result.stdout)

        if len(result.stderr):
            print(result.stderr)

        return False

    if expected is None:
        return True

    try:
        exit_code: int = subprocess.run(
            [executable], capture_output=True, check=False, timeout=TIMEOUT_SECONDS
        ).returncode
    except subprocess.TimeoutExpired:
        error(f"`{file}` did not finish within {TIMEOUT_SECONDS} seconds")
        return False

    expected_exit_code: int = int(expected.group(1))
    if exit_code != expected_exit_code:
        # A negative exit code means that the program was killed by a signal.
        actual: str = (
            f"was killed by signal {-exit_code}"
            if exit_code < 0
            else f"exited with {exit_code}"
        )
        error(f"`{file}` {actual}, but expected it to exit with {expected_exit_code}")
        return False

    return True


passed: int = 0
failed: int = 0

with tempfile.TemporaryDirectory() as output_directory:
    for file in sorted(os.listdir(TESTS_DIRECTORY)):
        if not file.endswith(".petal"):
            continue

        if run_test(file, output_directory):
            passed += 1
        else:
            failed += 1

print(f"{passed} tests passed, {failed} tests failed")
if failed:
    sys.exit(1)
