#!/usr/bin/env python3
"""
Promail: build script (MIT OR Apache-2.0, see LICENSE-MIT / LICENSE-APACHE).

Run from the root of the source:  python3 /path/to/promail/rebrand.py
Promail is its own program: its name everywhere a person sees it (interface in every language,
messages, files it writes, headers of the mail it sends, installer, registry, notifications),
its own folders, policy place, icon and update feed (cabindaferreira/promail). The licence files
stay and are installed with it, as the licence requires. Idempotent: running it twice changes nothing more.
"""
import re
import shutil
import sys
import uuid
from pathlib import Path

NAME = "Promail"
COMPANY = "Procenter"
HERE = Path(__file__).resolve().parent
ROOT = Path.cwd()
# Fixed for Promail forever, so each Promail version replaces the previous one (and never MailCraft).
UPGRADE_CODE = str(uuid.uuid5(uuid.NAMESPACE_DNS, "promail.procenter.co.ao")).upper()

changed = []


def edit(rel: str, fn) -> None:
    p = ROOT / rel
    if not p.exists():
        sys.exit(f"rebrand: {rel} not found — is this a MailCraft checkout?")
    old = p.read_text(encoding="utf-8")
    new = fn(old)
    if new != old:
        p.write_text(new, encoding="utf-8")
        changed.append(rel)


def lit(old: str, new: str, count: int = 0):
    """Replace an exact literal (must be present unless already rebranded)."""
    def f(s: str) -> str:
        if old not in s and new in s:
            return s
        if old not in s:
            sys.exit(f"rebrand: expected text not found: {old[:70]!r}")
        return s.replace(old, new) if count == 0 else s.replace(old, new, count)
    return f


def chain(*fns):
    def f(s: str) -> str:
        for fn in fns:
            s = fn(s)
        return s
    return f


exec((HERE / "rebrand_version.py").read_text(encoding="utf-8"))

# Already done (the last pass turns the ISP lookups off): nothing more to change.
if "thunderbird: false" in (ROOT / "crates/engine/src/policy.rs").read_text(encoding="utf-8"):
    print("Promail: already rebranded")
    sys.exit(0)


# ── 1. Window, tray, notifications, Windows file properties ─────────────────────────────────
edit("crates/ui-egui/src/app.rs", lit('title_base: "MailCraft".into()', f'title_base: "{NAME}".into()'))
edit("crates/engine/src/session/mailboxes.rs", lit('View::Empty => "MailCraft".to_string()', f'View::Empty => "{NAME}".to_string()'))
edit("apps/mailcraft/src/main.rs", chain(lit('.set_title("MailCraft")', f'.set_title("{NAME}")'),
                                         lit('eframe::run_native(\n        "MailCraft",', f'eframe::run_native(\n        "{NAME}",')))
edit("apps/mailcraft/src/desktop/launch.rs",
     lit('"MailCraft – Sample mailbox" } else { "MailCraft" }', f'"{NAME} – Caixa de exemplo" }} else {{ "{NAME}" }}'))
edit("apps/mailcraft/src/desktop/tray.rs", chain(
    lit('if title.trim().is_empty() { "MailCraft" } else { title }', f'if title.trim().is_empty() {{ "{NAME}" }} else {{ title }}'),
    lit('"MailCraft".to_string()', f'"{NAME}".to_string()')))
edit("apps/mailcraft/src/desktop/notified.rs", lit('.appname("MailCraft")', f'.appname("{NAME}")'))
edit("apps/mailcraft/src/platform/toast.rs", lit('set_string("DisplayName", "MailCraft")', f'set_string("DisplayName", "{NAME}")'))
edit("crates/ui-egui/src/app/actions/printing.rs", lit('{ "MailCraft".to_string() }', f'{{ "{NAME}".to_string() }}'))
edit("apps/mailcraft/build.rs", chain(
    lit('.set("ProductName", "MailCraft")', f'.set("ProductName", "{NAME}")'),
    lit('.set("FileDescription", "MailCraft email")', f'.set("FileDescription", "{NAME} — email ({COMPANY}), baseado no MailCraft")'),
    lit('.set("CompanyName", "Zinadin Zidan")', f'.set("CompanyName", "{COMPANY}")'),
    # The copyright stays the MailCraft authors' (the licence asks for it).
))

# ── 2. Portuguese (Portugal/Angola) interface: the name in every translated string ───────────
def tsv(s: str) -> str:
    out = []
    for line in s.split("\n"):
        if line.startswith("#") or line.count("\t") < 2:
            out.append(line)
            continue
        ctx, en, tr = line.split("\t", 2)
        if en.startswith("MailCraft {version} · an ArtCraft app"):
            tr = f"{NAME} {{version}} · {COMPANY} · baseado no MailCraft (ArtCraft) · MIT OR Apache-2.0"
        else:
            tr = tr.replace("MailCraft", NAME)
        out.append("\t".join((ctx, en, tr)))
    return "\n".join(out)
edit("crates/ui-egui/src/i18n/pt-pt.tsv", tsv)

# ── 3. Icon: Promail's red P (speech bubble) ───────────────────────────────────────────────────────────────
icon = HERE / "icon"
app_icon = ROOT / "assets/app-icon"
shutil.copyfile(icon / "promail.ico", app_icon / "mailcraft.ico")
shutil.copyfile(icon / "promail-1024.png", app_icon / "mailcraft-1024.png")
for svg in (app_icon / "hicolor/scalable/apps").glob("*.svg"):
    shutil.copyfile(icon / "promail-logo.svg", svg)
try:
    from PIL import Image
    big = Image.open(icon / "promail-1024.png").convert("RGBA")
    for d in (app_icon / "hicolor").iterdir():
        m = re.fullmatch(r"(\d+)x\1", d.name)
        if m:
            s = int(m.group(1))
            for png in (d / "apps").glob("*.png"):
                big.resize((s, s), Image.LANCZOS).save(png)
except ImportError:
    sys.exit("rebrand: needs Pillow (pip install pillow) for the icon sizes")
changed.append("assets/app-icon/*")

# ── 4. Windows installer: what the person sees; registry ProgIDs stay ───────────────────────
VISIBLE_ATTR = re.compile(r'\b(Name|Title|Description|Message|DowngradeErrorMessage|Text)="([^"]*)"')
def wxs(s: str) -> str:
    s = re.sub(r'UpgradeCode="[0-9A-F-]+"', f'UpgradeCode="{UPGRADE_CODE}"', s)
    s = s.replace('Manufacturer="Zinadin Zidan"', f'Manufacturer="{COMPANY}"')
    s = s.replace('Value="https://github.com/ZIDAN44/mailcraft"', 'Value="https://www.procenter.co.ao"')
    def vis(m):
        if m.group(1) == "Name" and re.fullmatch(r"MailCraft\.\w+", m.group(2)):
            return m.group(0)  # a ProgID name
        return f'{m.group(1)}="{m.group(2).replace("MailCraft", NAME)}"'
    lines = []
    for line in s.split("\n"):
        if "<RegistryValue" in line and ('Name="ApplicationName"' in line or 'Name="FriendlyAppName"' in line
                                         or 'Name="FriendlyTypeName"' in line or 'Value="URL:' in line):
            line = re.sub(r'Value="([^"]*)"', lambda m: f'Value="{m.group(1).replace("MailCraft", NAME)}"', line)
        elif "<RegistryValue" in line or "<RegistryKey" in line or "<ShortcutProperty" in line:
            lines.append(line)
            continue
        lines.append(VISIBLE_ATTR.sub(vis, line))
    return "\n".join(lines)
edit("packaging/windows/mailcraft.wxs", wxs)
edit("packaging/windows/setup-ui.wxs", wxs)

exec((HERE / "rebrand_identity.py").read_text(encoding="utf-8"))
exec((HERE / "rebrand_names.py").read_text(encoding="utf-8"))
exec((HERE / "rebrand_chat.py").read_text(encoding="utf-8"))

print("Promail: rebranded", len(changed), "files")
for c in changed:
    print("  ", c)
