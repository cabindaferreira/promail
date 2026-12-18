//! Promail: the classic Outlook's accounts on this computer (Windows), read from its profiles in
//! the registry, their saved passwords opened for this Windows user (DPAPI). Read only when the
//! welcome screen asks, and kept in this process only.

use promail_engine::model::outlook::Found;

/// The profiles' keys: Outlook 2013 to 365 (15.0, 16.0), and 2010's place.
#[cfg(windows)]
const PROFILES: [&str; 3] = [
    r"Software\Microsoft\Office\16.0\Outlook\Profiles",
    r"Software\Microsoft\Office\15.0\Outlook\Profiles",
    r"Software\Microsoft\Windows NT\CurrentVersion\Windows Messaging Subsystem\Profiles",
];
/// The key under a profile that holds its mail accounts.
#[cfg(windows)]
const ACCOUNTS: &str = "9375CFF0413111d3B88A00104B2A6676";
/// At most this many profiles and accounts are looked at.
#[cfg(windows)]
const MOST: usize = 64;

#[cfg(windows)]
pub fn found() -> Found {
    use std::collections::BTreeMap;

    use promail_engine::model::outlook::{self, RegValue};
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE, Type};
    let installed = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\OUTLOOK.EXE",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\OUTLOOK.EXE",
    ]
    .iter()
    .any(|k| LOCAL_MACHINE.open(k).is_ok());
    let unprotect = |b: &[u8]| promail_keys::windows::unprotect(b);
    let mut accounts = Vec::new();
    for root in PROFILES {
        let Ok(profiles) = CURRENT_USER.open(root) else { continue };
        let Ok(names) = profiles.keys() else { continue };
        for profile in names.take(MOST) {
            let Ok(list) = profiles.open(format!(r"{profile}\{ACCOUNTS}")) else { continue };
            let Ok(keys) = list.keys() else { continue };
            for k in keys.take(MOST) {
                let Ok(key) = list.open(&k) else { continue };
                let Ok(vals) = key.values() else { continue };
                let mut values = BTreeMap::new();
                for (name, v) in vals.take(256) {
                    let value = match v.ty() {
                        Type::U32 => v.get(..4).map(|b| RegValue::Number(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
                        Type::String | Type::ExpandString => Some(RegValue::Text(String::from_utf16_lossy(v.as_wide()))),
                        Type::Bytes => Some(RegValue::Bytes(v.to_vec())),
                        _ => None,
                    };
                    if let Some(value) = value {
                        values.insert(name, value);
                    }
                }
                if let Some(a) = outlook::account(&profile, &values, &unprotect) {
                    accounts.push(a);
                }
            }
        }
    }
    let accounts = outlook::dedup(accounts);
    Found { installed: installed || !accounts.is_empty(), accounts }
}

#[cfg(not(windows))]
pub fn found() -> Found {
    Found::default()
}
