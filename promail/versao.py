#!/usr/bin/env python3
"""Puts promail/VERSAO (About, the installer, Windows' app list, the update check) in Cargo.toml
and Cargo.lock. Run from anywhere; every build runs it, and running it twice changes nothing."""
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
_v = (HERE / "VERSAO").read_text(encoding="utf-8").strip()
if not re.fullmatch(r"\d+\.\d+\.\d+", _v):
    sys.exit(f"versao: promail/VERSAO must be X.Y.Z, got {_v!r}")

_toml = ROOT / "Cargo.toml"
_s = _toml.read_text(encoding="utf-8")
_n = re.sub(r'(\[workspace\.package\]\s*\nversion = ")[^"]+(")', lambda m: m.group(1) + _v + m.group(2), _s, count=1)
if _n != _s:
    _toml.write_text(_n, encoding="utf-8")

# Cargo.lock: only the workspace's own packages (blocks with no `source` line).
for _lock in (ROOT / "Cargo.lock", ROOT / "fuzz" / "Cargo.lock"):
    _s = _lock.read_text(encoding="utf-8")
    _blocks = _s.split("\n[[package]]\n")
    for _i, _b in enumerate(_blocks):
        if _i and "\nsource = " not in _b and re.match(r'name = "(promail[\w-]*|xtask)"\n', _b):
            _blocks[_i] = re.sub(r'^version = "[^"]+"$', f'version = "{_v}"', _b, count=1, flags=re.M)
    _n = "\n[[package]]\n".join(_blocks)
    if _n != _s:
        _lock.write_text(_n, encoding="utf-8")
print(f"Promail version {_v}")
