"""Offline cross-checks for the Luma release. Python 3.11+, no third-party packages.
An unknown advisory range is reported for review, never assumed safe.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
args = argparse.ArgumentParser(description=__doc__)
args.add_argument("--vendor", type=Path, default=ROOT / "vendor")
args.add_argument("--cache", type=Path, help="Cargo registry/cache/<index> containing the original .crate archives")
args.add_argument("--rustsec", type=Path, help="local clone of RustSec/advisory-db")
opt = args.parse_args()


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def parsed(v):
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:\+.*)?", v)
    require(m, f"Review this version manually: {v}")
    return tuple(map(int, m.groups()))


def catalog(language):
    path = ROOT / "crates/core/src" / (language + ".txt")
    entries = {}
    for line in path.read_text("utf-8").splitlines():
        key, value = line.split(" = ", 1)
        require(key not in entries and value and key.count("{}") == value.count("{}"), line)
        entries[key] = value
    return entries


ru, pl = catalog("ru"), catalog("pl")
require(ru.keys() == pl.keys(), str(ru.keys() ^ pl.keys()))
print(f"Translation keys verified: {len(ru)}")
lock = tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))
packages = [p for p in lock["package"] if "source" in p]
for p in packages:
    crate = f"{p['name']}-{p['version']}"
    require(p["source"] == "registry+https://github.com/rust-lang/crates.io-index", crate)
    if opt.cache:
        require(digest(opt.cache / (crate + ".crate")) == p["checksum"], crate)
    folder = opt.vendor / crate
    checks = json.loads((folder / ".cargo-checksum.json").read_text("utf-8"))
    require(checks["package"] == p["checksum"], crate)
    for name, expected in checks["files"].items():
        f = folder / name
        require(f.resolve().is_relative_to(folder.resolve()) and digest(f) == expected, str(f))
print(f"Locked packages and vendored files verified: {len(packages)}")
if opt.rustsec:
    base = opt.rustsec / "crates"
    require((base / "windows").is_dir(), "Expected an unpacked RustSec database")
    for p in packages:
        for report in sorted((base / p["name"]).glob("RUSTSEC-*.md")):
            text = report.read_text("utf-8").split("```toml", 1)[1].split("```", 1)[0]
            r = tomllib.loads(text)
            if r["advisory"].get("withdrawn"):
                continue
            patched = r["versions"].get("patched", [])
            version = parsed(p["version"])
            ok = any(rule.startswith(">=") and version >= parsed(rule[2:].strip()) for rule in patched)
            print(p["name"], p["version"], r["advisory"]["id"], patched, "patched" if ok else "REVIEW")
            require(ok, f"Manual review required: {report}")
