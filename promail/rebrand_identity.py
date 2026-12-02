# Promail as its own program: run by rebrand.py (exec), with its edit/lit/chain helpers.
# ── 5. Own identity ─────────────────────────────────────────────────────────────────────────
# Folders: new installs use Promail's own; a PC that already ran MailCraft/Promail 0.44 keeps its
# folders (nothing is moved, so no mail can be lost).
edit("crates/store/src/location.rs", chain(
    lit('return var("APPDATA").map(|d| d.join("MailCraft"));',
        'return var("APPDATA").map(|d| if !d.join("Promail").exists() && d.join("MailCraft").is_dir() { d.join("MailCraft") } else { d.join("Promail") });'),
    lit("    if let Some(docs) = dirs::document_dir() {\n        return docs.join(FILES_FOLDER);\n    }",
        "    if let Some(docs) = dirs::document_dir() {\n"
        "        // Promail: a PC that already has MailCraft's folder keeps using it.\n"
        "        if !docs.join(FILES_FOLDER).exists() && docs.join(\"MailCraft Files\").is_dir() {\n"
        "            return docs.join(\"MailCraft Files\");\n"
        "        }\n"
        "        return docs.join(FILES_FOLDER);\n"
        "    }"),
    lit('pub const FILES_FOLDER: &str = "MailCraft Files";', 'pub const FILES_FOLDER: &str = "Promail";'),
    lit('pub const PORTABLE_DATA: &str = "MailCraftData";', 'pub const PORTABLE_DATA: &str = "PromailData";'),
))

# The organisation profile: %ProgramData%\Promail\policies.json, else MailCraft's old place.
edit("crates/engine/src/policy/sources/windows.rs", lit(
    'let path = program_data().join("MailCraft").join(FILE_NAME);',
    'let path = [program_data().join("Promail").join(FILE_NAME), program_data().join("MailCraft").join(FILE_NAME)]'
    '.into_iter().find(|p| p.is_file()).unwrap_or_else(|| program_data().join("Promail").join(FILE_NAME));'))

# Procenter red instead of MailCraft's teal (dark mode: a lighter red).
edit("crates/ui-egui/src/look/theme.rs", chain(
    lit('pub const APP_COLOR: Color32 = Color32::from_rgb(0x0E, 0x7C, 0x86);', 'pub const APP_COLOR: Color32 = Color32::from_rgb(0xC8, 0x10, 0x1E);'),
    lit('accent_soft: Color32::from_rgb(0xD2, 0xEB, 0xEE),', 'accent_soft: Color32::from_rgb(0xFB, 0xDA, 0xDC),'),
    lit('hover_row: Color32::from_rgb(0xE8, 0xF5, 0xF6),', 'hover_row: Color32::from_rgb(0xFD, 0xEE, 0xEF),'),
    lit('accent: Color32::from_rgb(0x3F, 0xB8, 0xC4),', 'accent: Color32::from_rgb(0xF2, 0x6B, 0x74),'),
    lit('on_accent: Color32::from_rgb(0x0B, 0x1E, 0x21),', 'on_accent: Color32::from_rgb(0x21, 0x07, 0x09),'),
    lit('accent_soft: Color32::from_rgb(0x1D, 0x3B, 0x40),', 'accent_soft: Color32::from_rgb(0x4A, 0x1C, 0x20),'),
    lit('hover_row: Color32::from_rgb(0x27, 0x33, 0x36),', 'hover_row: Color32::from_rgb(0x36, 0x27, 0x29),'),
    lit('bar: Color32::from_rgb(0x0B, 0x5F, 0x67),', 'bar: Color32::from_rgb(0x9E, 0x0C, 0x18),'),
))


# The program file itself: promail.exe and promail-cli.exe (Start menu, App Paths, "Open with").
# The source still builds mailcraft.exe; the installer gives it Promail's name.
def _exe(s: str) -> str:
    s = s.replace('<File Id="MailcraftExe" Source=', '<File Id="MailcraftExe" Name="promail.exe" Source=')
    s = s.replace('<File Id="MailcraftCliExe" Source=', '<File Id="MailcraftCliExe" Name="promail-cli.exe" Source=')
    s = s.replace('App Paths\\mailcraft.exe"', 'App Paths\\promail.exe"')
    s = s.replace('Applications\\mailcraft.exe"', 'Applications\\promail.exe"')
    return s


edit("packaging/windows/mailcraft.wxs", _exe)
edit("apps/mailcraft/build.rs", lit('.set("OriginalFilename", "mailcraft.exe")', '.set("OriginalFilename", "promail.exe")'))

# File › About › Check for updates: Promail's own releases (tags promail-1.0.0), never MailCraft's.
edit("crates/net/src/updates.rs", chain(
    lit('pub const REPO: &str = "ZIDAN44/mailcraft";', 'pub const REPO: &str = "cabindaferreira/promail";'),
    lit("    let t = tag.trim().strip_prefix('v').unwrap_or(tag.trim());",
        "    let t = tag.trim().strip_prefix(\"promail-\").unwrap_or(tag.trim());\n    let t = t.strip_prefix('v').unwrap_or(t);"),
    lit("let pre = tag.trim().trim_start_matches('v').contains('-');",
        "let pre = tag.trim().trim_start_matches(\"promail-\").trim_start_matches('v').contains('-');"),
    # its tests' sample releases live on Promail's pages too
    lambda s: s.replace("https://github.com/ZIDAN44/mailcraft/releases", "https://github.com/cabindaferreira/promail/releases"),
))
