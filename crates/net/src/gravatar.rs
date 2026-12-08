//! Promail: a sender's photo from Gravatar, for people with no contact photo (asked only while
//! File › Options › Personalize › "Photos from the internet" is on). Only the address's SHA-256
//! hash goes out, over HTTPS, to the public internet; Gravatar's default picture is refused
//! (`d=404`), so someone without one keeps their initials.

/// The largest photo taken.
const MAX: usize = 512 * 1024;

/// The address as Gravatar hashes it: trimmed, lower case, SHA-256 in hex.
pub fn hash(email: &str) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, email.trim().to_lowercase().as_bytes());
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Where the photo of `email` is asked for: 160 pixels, none rather than a made-up one.
pub fn url(email: &str) -> String {
    format!("https://gravatar.com/avatar/{}?s=160&d=404", hash(email))
}

/// The photo (`None`: they have none), or why it couldn't be asked.
pub fn photo(email: &str) -> (Option<Vec<u8>>, Option<String>) {
    if !email.contains('@') {
        return (None, None);
    }
    match crate::http::get_public(&url(email), MAX) {
        Ok(r) if r.ok() && !r.body.is_empty() && r.header("content-type").is_none_or(|t| t.starts_with("image/")) => (Some(r.body), None),
        Ok(_) => (None, None),
        Err(e) => {
            log::info!("gravatar: {e}");
            (None, Some(e.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_address_is_hashed_as_gravatar_asks() {
        // Gravatar's own example: trimmed and in lower case first.
        assert_eq!(super::hash(" MyEmailAddress@example.com "), "84059b07d4be67b806386c0aad8070a23f18836bbaae342275dc0a83414c32ee");
        assert!(super::url("a@b.example").ends_with("?s=160&d=404"));
    }
}
