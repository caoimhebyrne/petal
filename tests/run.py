#!/usr/bin/env python3

import os
import subprocess
import sys
import tempfile
from datetime import datetime
from pathlib import Path

PETAL_CLI = Path("target/debug/petal-cli")
TIMEOUT_SECONDS = 10

COLOR_ENABLED = sys.stderr.isatty() and not os.environ.get("NO_COLOR")


def error(message: str, output: str = "") -> None:
    label = "\x1b[1;31merror\x1b[0m\x1b[1m:\x1b[0m" if COLOR_ENABLED else "error:"
    print(label, message, file=sys.stderr)
    if output:
        print(output, file=sys.stderr)


def run_cli(*args: str | Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [PETAL_CLI, *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        check=False,
        text=True,
    )


def read_comments(source: str, prefix: str) -> list[str]:
    return [
        line.removeprefix(prefix)
        for line in source.splitlines()
        if line.startswith(prefix)
    ]


def read_reported_errors(output: str) -> list[str]:
    messages = []
    for line in output.splitlines():
        # error(tests/errors/foo.petal:1:2): message
        if line.startswith("error("):
            _location, message = line.split("): ", maxsplit=1)
            messages.append(message)

    return messages


def run_success_test(path: Path, output_directory: Path) -> bool:
    source = path.read_text()
    exit_codes = read_comments(source, "// exit: ")
    has_main = any(line.startswith("func main(") for line in source.splitlines())

    if has_main and not exit_codes:
        error(f"`{path}` is missing an `// exit: <code>` comment")
        return False

    executable = output_directory / path.stem
    # Tests without a main function can't be linked, so they only need to compile.
    if has_main:
        result = run_cli(path, "-o", executable)
    else:
        result = run_cli(path)

    if result.returncode != 0:
        error(f"`{path}` failed to compile", result.stdout)
        return False

    if not has_main:
        return True

    try:
        result = subprocess.run(
            [executable], capture_output=True, check=False, timeout=TIMEOUT_SECONDS
        )
    except subprocess.TimeoutExpired:
        error(f"`{path}` did not finish within {TIMEOUT_SECONDS} seconds")
        return False

    if str(result.returncode) != exit_codes[0]:
        error(f"`{path}` exited with {result.returncode}, expected {exit_codes[0]}")
        return False

    return True


def run_error_test(path: Path) -> bool:
    expected = read_comments(path.read_text(), "// error: ")
    if not expected:
        error(f"`{path}` is missing an `// error: <message>` comment")
        return False

    # petal-cli exits with 1 when it reports an error, anything else is either a success or a panic.
    result = run_cli(path)
    if result.returncode != 1:
        error(
            f"`{path}` should have failed to compile, but petal-cli exited with {result.returncode}",
            result.stdout,
        )
        return False

    if read_reported_errors(result.stdout) != expected:
        error(
            f"`{path}` did not report the errors that it expects, got:", result.stdout
        )
        return False

    return True


def main() -> int:
    os.chdir(Path(__file__).parent.parent)

    if not PETAL_CLI.is_file():
        error(f"could not find `{PETAL_CLI}`, run `cargo build` first")
        return 1

    last_modified = datetime.fromtimestamp(PETAL_CLI.stat().st_mtime)
    print(f"Using `{PETAL_CLI}`, last modified {last_modified:%Y-%m-%d %H:%M:%S}")

    results = []

    with tempfile.TemporaryDirectory() as output_directory:
        for path in sorted(Path("tests/success").rglob("*.petal")):
            results.append(run_success_test(path, Path(output_directory)))

    for path in sorted(Path("tests/error").rglob("*.petal")):
        results.append(run_error_test(path))

    passed = results.count(True)
    failed = results.count(False)
    print(f"{passed} tests passed, {failed} tests failed")

    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
