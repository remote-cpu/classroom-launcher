"""Native release gate: install official Codex and exercise each role with synthetic inference."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile


def run_test(target, name, extra_env):
    args = ["cargo", "+1.95.0", "test", "--locked", "--target", target, name,
            "--", "--ignored", "--nocapture", "--test-threads=1"]
    result = subprocess.run(args, env={**os.environ, **extra_env}, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, errors="replace", timeout=900)
    print(result.stdout, flush=True)
    result.check_returncode()
    if "1 passed; 0 failed" not in result.stdout:
        raise RuntimeError(f"Native acceptance test did not run: {name}")


def check(target):
    with tempfile.TemporaryDirectory(prefix="classroom-onboarding-") as tmp:
        home = Path(tmp).resolve()
        run_test(target, "clean_install_official_codex", {"TTA_CI_CODEX_INSTALL_ROOT": str(home)})
        root = home / ".tta-ct183-classroom-build" / "codex-components"
        _, release_dir = (root / "active").read_text(encoding="utf-8").split()
        package = (root / release_dir).resolve()
        if package.parent != root:
            raise RuntimeError("Unexpected package directory")
        executable = package / "bin" / ("codex.exe" if os.name == "nt" else "codex")
        run_test(target, "stock_cli_creates_and_reads_a_real_file_for_both_classroom_roles",
                 {"TTA_FIXTURE_CODEX": str(executable)})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target")
    check(parser.parse_args().target)
