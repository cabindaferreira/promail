# Promail's own version number (promail/VERSAO), shown in About, the installer, Windows' app list
# and compared with the release tags (promail-X.Y.Z) by the update check. Runs on every build
# (also on an already rebranded tree); idempotent. Exec'd by rebrand.py (uses ROOT, HERE, changed).
import re as _re

_v = (HERE / "VERSAO").read_text(encoding="utf-8").strip()
if not _re.fullmatch(r"\d+\.\d+\.\d+", _v):
    sys.exit(f"rebrand: promail/VERSAO must be X.Y.Z, got {_v!r}")

_toml = ROOT / "Cargo.toml"
_s = _toml.read_text(encoding="utf-8")
_n = _re.sub(r'(\[workspace\.package\]\s*\nversion = ")[^"]+(")', lambda m: m.group(1) + _v + m.group(2), _s, count=1)
if _n != _s:
    _toml.write_text(_n, encoding="utf-8"); changed.append("Cargo.toml")

# Cargo.lock: only the workspace's own packages (blocks with no `source` line).
_lock = ROOT / "Cargo.lock"
_s = _lock.read_text(encoding="utf-8")
_blocks = _s.split("\n[[package]]\n")
for _i, _b in enumerate(_blocks):
    if _i and "\nsource = " not in _b and _re.match(r'name = "(mailcraft[\w-]*|promail[\w-]*|xtask)"\n', _b):
        _blocks[_i] = _re.sub(r'^version = "[^"]+"$', f'version = "{_v}"', _b, count=1, flags=_re.M)
_n = "\n[[package]]\n".join(_blocks)
if _n != _s:
    _lock.write_text(_n, encoding="utf-8"); changed.append("Cargo.lock")
print(f"Promail version {_v}")
