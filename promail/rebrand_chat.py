# Promail: the Chat module's program in the Windows installer (exec'd by rebrand.py, which
# defines ROOT, HERE, edit and lit). Delta Chat's deltachat-rpc-server.exe, at the version pinned in
# promail/CHAT_SERVER_VERSION (downloaded and checked against promail/chat/*.sha256 by the
# "Promail Windows" workflow into promail/chat/), goes beside promail.exe with its licence
# (MPL 2.0, LICENSE-DELTACHAT.txt). Idempotent.

_chat_version = (HERE / "CHAT_SERVER_VERSION").read_text(encoding="utf-8").strip()
if f"/tree/v{_chat_version}" not in (HERE / "chat" / "LICENSE-DELTACHAT.txt").read_text(encoding="utf-8"):
    sys.exit(f"rebrand: promail/chat/LICENSE-DELTACHAT.txt doesn't name chatmail/core v{_chat_version} (promail/CHAT_SERVER_VERSION)")

# Staged with the program: the server (not signed again: it's Delta Chat's, as released) and its licence.
edit("packaging/windows/package.ps1", lambda s: s if "deltachat-rpc-server.exe" in s else s.replace(
    "\n# ---- MSI ---",
    "\n# Promail's Chat: Delta Chat's program beside promail.exe, with its licence (MPL 2.0).\n"
    "$ChatServer = Join-Path $Root 'promail\\chat\\deltachat-rpc-server.exe'\n"
    "if (-not (Test-Path $ChatServer)) { throw \"$ChatServer is missing: the workflow downloads it (promail/CHAT_SERVER_VERSION)\" }\n"
    "Copy-Item $ChatServer $Stage\n"
    "Copy-Item (Join-Path $Root 'promail\\chat\\LICENSE-DELTACHAT.txt') $Stage\n"
    "\n# ---- MSI ---", 1))
# The portable zip too (it takes the staged .exe files).
edit("packaging/windows/package.ps1", lambda s: s if "'LICENSE-DELTACHAT.txt') $Portable" in s else s.replace(
    "Copy-Item (Join-Path $Stage '*.exe') $Portable\n",
    "Copy-Item (Join-Path $Stage '*.exe') $Portable\n"
    "Copy-Item (Join-Path $Stage 'LICENSE-DELTACHAT.txt') $Portable\n", 1))

# One component a file, as WiX wants (each its own key path).
edit("packaging/windows/mailcraft.wxs", lambda s: s if 'Id="PromailChatServer"' in s else re.sub(
    r'(<File Id="MailcraftCliExe"[^\n]*\n\s*</Component>\n)',
    lambda m: m.group(1)
    + '      <Component Id="PromailChatServer">\n'
    + '        <File Id="ChatServerExe" Source="$(var.BinDir)\\deltachat-rpc-server.exe" KeyPath="yes" />\n'
    + '      </Component>\n'
    + '      <Component Id="PromailChatLicence">\n'
    + '        <File Id="LicenceDeltaChat" Source="$(var.BinDir)\\LICENSE-DELTACHAT.txt" KeyPath="yes" />\n'
    + '      </Component>\n', s, count=1))
if 'Id="PromailChatServer"' not in (ROOT / "packaging/windows/mailcraft.wxs").read_text(encoding="utf-8"):
    sys.exit("rebrand: the chat server's component couldn't be added to mailcraft.wxs")
