//! Promail: a photo chosen for an account, shown on its mailbox in the folder pane and at the
//! top bar in place of its initials. Kept as a PNG in the data folder (`photos/accounts`),
//! named in the account's settings ([`AccountConfig::photo`]); read once, then from memory.
//! It's the account's own address's photo everywhere else too (a message it sent).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::*;

/// The most pixels across an account's photo is kept at (the window makes it so first).
pub const ACCOUNT_PHOTO_SIDE: u32 = 256;
/// The largest account photo taken.
const MAX_BYTES: usize = 512 * 1024;

/// The account photos read, by account id: the file each was read from, and its bytes (`None`:
/// it couldn't be read).
#[derive(Debug, Default)]
pub struct AccountPhotos(Mutex<HashMap<String, (String, Option<Arc<[u8]>>)>>);

/// Whether `name` is a file name an account photo can have: no folder in it, nothing hidden.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 80 && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The file an account's photo is written to: its id, made safe as a file name.
fn file_for(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(60).collect();
    format!("{}.png", if safe.is_empty() { "account" } else { &safe })
}

/// Whether `png` is a PNG the window can show as an account's photo: not too large, its
/// header a PNG's of at most twice [`ACCOUNT_PHOTO_SIDE`] across (the window decodes it).
fn usable(png: &[u8]) -> bool {
    let dim = |at: usize| png.get(at..at + 4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(u32::from_be_bytes);
    png.len() <= MAX_BYTES
        && png.starts_with(b"\x89PNG\r\n\x1a\n")
        && png.get(12..16) == Some(b"IHDR")
        && [dim(16), dim(20)].iter().all(|d| d.is_some_and(|d| (1..=ACCOUNT_PHOTO_SIDE * 2).contains(&d)))
}

impl Session {
    /// Where account photos are kept: the data folder's `photos/accounts`.
    fn account_photo_dir(&self) -> Option<PathBuf> {
        self.store.as_ref().map(|s| s.root().join("photos").join("accounts"))
    }

    /// The photo chosen for account `id`, when it has one that can be read.
    pub fn account_photo(&self, id: &str) -> Option<Arc<[u8]>> {
        let name = self.account(id)?.config.photo.clone().filter(|n| plain_name(n))?;
        let mut read = self.photos.accounts.0.lock().ok()?;
        if let Some((was, photo)) = read.get(id)
            && *was == name
        {
            return photo.clone();
        }
        let photo = self.account_photo_dir().and_then(|d| std::fs::read(d.join(&name)).ok()).filter(|b| usable(b)).map(Arc::from);
        read.insert(id.to_string(), (name, photo.clone()));
        photo
    }

    /// The photo chosen for the account whose own address is `email`, when there's one.
    pub(crate) fn own_account_photo(&self, email: &str) -> Option<Arc<[u8]>> {
        let email = email.trim();
        let a = self.accounts.iter().find(|a| a.config.photo.is_some() && a.config.email.eq_ignore_ascii_case(email))?;
        self.account_photo(&a.config.id)
    }

    /// Account `id`'s photo chosen (`png`: a PNG at most [`ACCOUNT_PHOTO_SIDE`] pixels across,
    /// as the window makes it), or taken away (`None`: its address's photo from the internet,
    /// else its initials, are shown again).
    pub fn set_account_photo(&mut self, id: &str, png: Option<&[u8]>) -> CmdResult {
        let mut c = self.config_of(id)?;
        let dir = self.account_photo_dir().ok_or_else(|| CmdError::Failed("there's no data folder to keep the photo in".into()))?;
        let old = c.photo.take().filter(|n| plain_name(n));
        match png {
            Some(png) => {
                if !usable(png) {
                    return Err(CmdError::Params("not a PNG picture of up to 512 pixels across".into()));
                }
                let name = file_for(id);
                std::fs::create_dir_all(&dir).map_err(|e| CmdError::Failed(e.to_string()))?;
                let part = dir.join(format!("{name}.part"));
                std::fs::write(&part, png).and_then(|()| std::fs::rename(&part, dir.join(&name))).map_err(|e| {
                    let _ = std::fs::remove_file(&part);
                    CmdError::Failed(e.to_string())
                })?;
                if let Ok(mut read) = self.photos.accounts.0.lock() {
                    read.insert(id.to_string(), (name.clone(), Some(Arc::from(png))));
                }
                c.photo = Some(name);
            }
            None => {
                if let Some(old) = &old {
                    let _ = std::fs::remove_file(dir.join(old));
                }
                if let Ok(mut read) = self.photos.accounts.0.lock() {
                    read.remove(id);
                }
            }
        }
        let has = c.photo.is_some();
        self.update_account(c, None)?;
        self.photos.rev += 1;
        Ok(json!({"account": id, "photo": has}))
    }

    /// Account `id`'s photo file gone with it.
    pub(super) fn forget_account_photo(&mut self, id: &str) {
        let name = self.account(id).and_then(|a| a.config.photo.clone()).filter(|n| plain_name(n));
        if let (Some(name), Some(dir)) = (name, self.account_photo_dir()) {
            let _ = std::fs::remove_file(dir.join(name));
        }
        if let Ok(mut read) = self.photos.accounts.0.lock() {
            read.remove(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{file_for, plain_name};

    #[test]
    fn photo_file_names_stay_in_their_folder() {
        assert!(plain_name("a1.png"));
        assert!(!plain_name("../a1.png") && !plain_name("x/a1.png") && !plain_name(".png") && !plain_name(""));
        assert_eq!(file_for("a1"), "a1.png");
        assert_eq!(file_for("../x"), "___x.png");
        assert!(plain_name(&file_for("a b/c")));
    }
}
