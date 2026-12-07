# Promail with no MailCraft name anywhere a person sees it: run last by rebrand.py (exec), with its
# edit/lit/chain helpers. It renames the program everywhere in the source (interface in every
# language, messages, errors, files it writes, headers of the mail it sends, installer, registry),
# not only the Portuguese strings. The licence files (LICENSE-MIT / LICENSE-APACHE) are kept
# untouched and installed beside promail.exe: the licence requires its notice to travel with copies.
import os

REPO_URL = "https://github.com/cabindaferreira/promail"
APP_ID_NEW = "io.github.cabindaferreira.Promail"

# Crates whose names appear in strings (log targets, cargo -p): left alone.
_CRATES = "net|store|engine|model|mime|ui|ui-egui|keys|print|web|xtask|i18n|test"
_LOWER = re.compile(r"(?<![A-Za-z0-9_])mailcraft(?!_|::|-(?:" + _CRATES + r")\b)")
_UPPER = re.compile(r"(?<![A-Za-z0-9_])MAILCRAFT(?=[-:])")
# starts_with("mailcraft"): log targets, the crates' module paths (mailcraft_net::…).
_SKIP_LINE = ("assets/", "packaging/", "fuzz/", "starts_with(\"mailcraft", "include_bytes!", "include_str!", "CARGO_BIN_EXE_", "#[path", "CARGO_MANIFEST_DIR", "env!(\"CARGO_PKG_NAME")


def _names(s: str, lower: bool = True) -> str:
    out = []
    for line in s.split("\n"):
        if any(k in line for k in _SKIP_LINE):
            out.append(line)
            continue
        line = line.replace("https://github.com/ZIDAN44/mailcraft", REPO_URL)
        line = line.replace("io.github.zidan44.MailCraft", APP_ID_NEW)
        line = line.replace("MailCraft", NAME)
        if lower:
            line = _LOWER.sub("promail", line)
            line = _UPPER.sub("PROMAIL", line)  # X-MAILCRAFT-… properties, MAILCRAFT-BACKUP
        out.append(line)
    return "\n".join(out)


# The About line and the file properties: Promail's own words (the licence files carry the notice).
edit("crates/ui-egui/src/i18n/pt-pt.tsv", lambda s: re.sub(
    r"(\t)[^\t\n]*baseado no MailCraft \(ArtCraft\)[^\t\n]*$",
    lambda m: m.group(1) + f"{NAME} {{version}} · MIT OR Apache-2.0", s, flags=re.M))
edit("apps/mailcraft/build.rs", lambda s: s
     .replace(f"{NAME} — email ({COMPANY}), baseado no MailCraft", f"{NAME} — email")
     .replace("Copyright (c) the MailCraft authors. MIT OR Apache-2.0.", "MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE)"))

# The organisation profile only in Promail's place; ISP database lookups off (no third party is asked).
edit("crates/engine/src/policy/sources/windows.rs", lambda s: s.replace(
    '[program_data().join("Promail").join(FILE_NAME), program_data().join("MailCraft").join(FILE_NAME)]',
    '[program_data().join("Promail").join(FILE_NAME)]'))
edit("crates/engine/src/policy.rs", lit(
    "Lookups { domain: true, thunderbird: true, mx: true, dns: true }",
    "Lookups { domain: true, thunderbird: false, mx: true, dns: true }"))

# Every Rust source and translation catalogue.
for top in ("crates", "apps"):
    for dirpath, _dirs, files in os.walk(ROOT / top):
        for fn in files:
            if fn.endswith((".rs", ".tsv")) or fn == "help.txt":
                rel = os.path.relpath(os.path.join(dirpath, fn), ROOT).replace(os.sep, "/")
                edit(rel, _names)

# Installer: names, registry, the promail: link scheme the app now registers; licences installed.
def _wxs(s: str) -> str:
    s = _names(s, lower=False)
    s = s.replace(r'Key="Software\Classes\mailcraft"', r'Key="Software\Classes\promail"')
    return s
edit("packaging/windows/mailcraft.wxs", _wxs)
edit("packaging/windows/setup-ui.wxs", _wxs)
edit("packaging/windows/package.ps1", lambda s: s.replace("MailCraft", NAME))
edit("packaging/windows/sign.ps1", lambda s: s.replace("'/d', 'MailCraft', '/du', 'https://github.com/ZIDAN44/mailcraft'", f"'/d', '{NAME}', '/du', '{REPO_URL}'"))

# The licence files go into the install folder (Program Files\Promail) with the program.
edit("packaging/windows/package.ps1", lit(
    "Copy-Item (Join-Path $Bin 'mailcraft.exe'), (Join-Path $Bin 'mailcraft-cli.exe') $Stage\n",
    "Copy-Item (Join-Path $Bin 'mailcraft.exe'), (Join-Path $Bin 'mailcraft-cli.exe') $Stage\n"
    "Copy-Item (Join-Path $Root 'LICENSE-MIT'), (Join-Path $Root 'LICENSE-APACHE') $Stage\n"
    "Copy-Item (Join-Path $Root 'promail\\icons\\LICENSE-LUCIDE.txt') (Join-Path $Stage 'LICENSE-LUCIDE')\n"))
edit("packaging/windows/mailcraft.wxs", lambda s: s if 'Id="PromailLicences"' in s else re.sub(
    r'(<File Id="MailcraftCliExe"[^\n]*\n\s*</Component>\n)',
    lambda m: m.group(1)
    + '      <Component Id="PromailLicences">\n'
    + '        <File Id="LicenceMit" Source="$(var.BinDir)\\LICENSE-MIT" Name="LICENSE-MIT.txt" KeyPath="yes" />\n'
    + '      </Component>\n'
    + '      <Component Id="PromailLicenceApache">\n'
    + '        <File Id="LicenceApache" Source="$(var.BinDir)\\LICENSE-APACHE" Name="LICENSE-APACHE.txt" KeyPath="yes" />\n'
    + '      </Component>\n'
    + '      <Component Id="PromailLicenceLucide">\n'
    + '        <File Id="LicenceLucide" Source="$(var.BinDir)\\LICENSE-LUCIDE" Name="LICENSE-LUCIDE.txt" KeyPath="yes" />\n'
    + '      </Component>\n', s, count=1))
