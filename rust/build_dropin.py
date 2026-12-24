"""Build the newspaper3k distribution with the EM Alpha Rust engine bundled."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

RUST = Path(__file__).resolve().parent
ROOT = RUST.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=RUST / "target/dropin")
    parser.add_argument("--maturin", default="maturin")
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    requirements = [s for line in (ROOT / "requirements.txt").read_text().splitlines()
                    if (s := line.partition("#")[0].strip())]
    # lxml 5.2 moved the cleaner imported by newspaper.parsers to a separate project.
    requirements.append("lxml-html-clean>=0.1.1")
    # Stage only distributable source and resources. The native crate and its
    # standalone Python wheel retain their own name and default behavior.
    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp)
        for name in ("Cargo.toml", "Cargo.lock", "build.rs"):
            shutil.copyfile(RUST / name, stage / name)
        for name in ("src", "stopwords"):
            shutil.copytree(RUST / name, stage / name)
        shutil.copyfile(ROOT / "LICENSE", stage / "LICENSE")
        package = stage / "python/newspaper"
        shutil.copytree(ROOT / "newspaper", package,
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "*.so", "*.pyd", ".DS_Store"))
        (stage / "pyproject.toml").write_text(f"""
[build-system]
requires = ["maturin>=1.7,<2"]
build-backend = "maturin"

[project]
name = "newspaper3k"
version = "0.3.0+emalpha.rust.1"
requires-python = ">=3.11"
dependencies = {json.dumps(requirements)}

[tool.maturin]
features = ["python"]
python-source = "python"
module-name = "newspaper.emalpha_newspaper"
""")
        env = os.environ.copy()
        env.setdefault("CARGO_TARGET_DIR", str(RUST / "target/dropin-build"))
        cmd = [args.maturin, "build", "--release", "--locked", "-i", sys.executable,
               "--out", str(args.out.resolve())]
        if args.offline:
            cmd.append("--offline")
        subprocess.run(cmd, cwd=stage, env=env, check=True)


if __name__ == "__main__":
    main()
