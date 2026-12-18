//! Promail: the mail accounts the classic Outlook for Windows has set up on this computer, read
//! from its profiles (`HKCU\Software\Microsoft\Office\<version>\Outlook\Profiles\<profile>\
//! 9375CFF0413111d3B88A00104B2A6676\<n>`), to be brought into Promail as accounts of its own.
//!
//! Each account is a registry key whose values say its name, address and servers. Outlook keeps
//! most of them as `REG_BINARY` UTF-16 text with a closing NUL, some as `REG_SZ`, the ports and
//! security as `REG_DWORD`. A saved password is a `REG_BINARY` whose first byte is a marker
//! (`0x02`) followed by a Windows DPAPI blob, protected for the Windows user: only that user's
//! session can open it (the caller's `unprotect`), and it opens to UTF-16 text.
//!
//! Reading the registry and opening the blob are the desktop's (Windows only); what's here is the
//! reading of the values, the same everywhere and tested anywhere.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::Security;

/// A value as the registry keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegValue {
    Text(String),
    Number(u32),
    Bytes(Vec<u8>),
}

/// How the account reaches its mail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Imap,
    Pop,
    /// Exchange or Microsoft 365 (Outlook.com too, in recent Outlooks): signed in with Microsoft.
    Microsoft,
}

/// One server: name, port, security.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub security: Security,
}

/// An account found in Outlook's profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// The profile it's in (Outlook's "Outlook" by default).
    pub profile: String,
    pub kind: Kind,
    /// The name on mail sent from it.
    pub name: String,
    pub email: String,
    /// The user name the incoming server is signed in to with (the address, when Outlook kept none).
    pub username: String,
    /// IMAP or POP; `None` for Microsoft accounts.
    pub incoming: Option<Server>,
    pub smtp: Option<Server>,
    /// The password Outlook kept, when it could be opened.
    pub password: Option<String>,
}

/// What was found: whether Outlook is installed, and its accounts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub installed: bool,
    pub accounts: Vec<Account>,
}

/// Outlook's Exchange service, by the `clsid` of its account key.
const EXCHANGE_CLSID: &str = "{ED475414-B0D6-11D2-8C3B-00104B2A6676}";
/// Outlook 2016 and later's Microsoft 365 / Outlook.com accounts (the "HTTP" and "MAPI over HTTP" ones).
const MICROSOFT_CLSIDS: [&str; 2] = [EXCHANGE_CLSID, "{4DB5CBF0-3B77-4852-BC8E-BB81908861F3}"];

/// UTF-16LE text up to its first NUL.
fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|u| *u != 0).collect();
    String::from_utf16_lossy(&units)
}

fn text(v: Option<&RegValue>) -> Option<String> {
    let s = match v? {
        RegValue::Text(s) => s.trim_end_matches('\0').to_string(),
        // Outlook keeps text as UTF-16 in REG_BINARY; an odd length isn't that.
        RegValue::Bytes(b) if b.len() >= 2 && b.len() % 2 == 0 => utf16(b),
        _ => return None,
    };
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn number(v: Option<&RegValue>) -> Option<u32> {
    match v? {
        RegValue::Number(n) => Some(*n),
        RegValue::Bytes(b) if b.len() == 4 => Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        RegValue::Text(s) => s.trim().parse().ok(),
        RegValue::Bytes(_) => None,
    }
}

/// A server of the account: `prefix` is "IMAP", "POP3" or "SMTP". Outlook says its security as
/// `<prefix> Secure Connection` (0 none, 1 SSL/TLS, 2 STARTTLS, 3 automatic) or, older ones,
/// `<prefix> Use SSL` (1: SSL/TLS); a missing port is the usual one for that security.
fn server(values: &BTreeMap<String, RegValue>, prefix: &str) -> Option<Server> {
    let host = text(values.get(&format!("{prefix} Server")))?;
    if host.contains(char::is_whitespace) || host.contains('/') {
        return None;
    }
    let port = number(values.get(&format!("{prefix} Port"))).and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
    let (tls_port, start_port) = match prefix {
        "IMAP" => (993, 143),
        "POP3" => (995, 110),
        _ => (465, 587),
    };
    let secure = number(values.get(&format!("{prefix} Secure Connection")));
    let ssl = number(values.get(&format!("{prefix} Use SSL")));
    let security = match (secure, ssl) {
        (Some(1), _) => Security::Tls,
        (Some(2), _) => Security::StartTls,
        (Some(0), _) => Security::None,
        (None, Some(1)) => Security::Tls,
        (None, Some(0)) if prefix != "SMTP" => Security::None,
        // Automatic, or nothing said: by the port, encrypted either way.
        _ => match port {
            Some(p) if p == tls_port || p == 993 || p == 995 || p == 465 => Security::Tls,
            Some(_) => Security::StartTls,
            None => Security::Tls,
        },
    };
    // Plain text with no port named on a submission server: Outlook's own default is port 25 then,
    // which most networks block; STARTTLS on 587 is what such servers take.
    let port = port.unwrap_or(match security {
        Security::Tls => tls_port,
        _ => start_port,
    });
    Some(Server { host, port, security })
}

/// The account a profile's key describes (`values`, by name), or `None` when it isn't a mail
/// account (Outlook keeps address books and calendars beside them) or says no address.
/// `unprotect` opens a DPAPI blob (Windows only; `None` elsewhere or when it can't).
pub fn account(profile: &str, values: &BTreeMap<String, RegValue>, unprotect: &dyn Fn(&[u8]) -> Option<Vec<u8>>) -> Option<Account> {
    let email = text(values.get("Email")).or_else(|| text(values.get("SMTP Email Address")))?;
    if !email.contains('@') || email.contains(char::is_whitespace) {
        return None;
    }
    let clsid = text(values.get("clsid")).unwrap_or_default().to_ascii_uppercase();
    let name = text(values.get("Display Name")).unwrap_or_default();
    let password = |key: &str| -> Option<String> {
        let RegValue::Bytes(b) = values.get(key)? else { return None };
        // The marker byte, then the blob.
        let blob = b.strip_prefix(&[2u8]).unwrap_or(b);
        let open = unprotect(blob)?;
        let p = utf16(&open);
        (!p.is_empty()).then_some(p)
    };
    let (kind, incoming, user_key, pass_key) = if let Some(imap) = server(values, "IMAP") {
        (Kind::Imap, Some(imap), "IMAP User", "IMAP Password")
    } else if let Some(pop) = server(values, "POP3") {
        (Kind::Pop, Some(pop), "POP3 User", "POP3 Password")
    } else if MICROSOFT_CLSIDS.iter().any(|c| *c == clsid)
        || values.contains_key("Service UID") && values.contains_key("Account Name") && email_is_microsoft(&email)
    {
        (Kind::Microsoft, None, "", "")
    } else {
        return None;
    };
    let smtp = if kind == Kind::Microsoft { None } else { server(values, "SMTP") };
    let username = text(values.get(user_key)).unwrap_or_else(|| email.clone());
    let password = if pass_key.is_empty() { None } else { password(pass_key) };
    Some(Account { profile: profile.to_string(), kind, name, email, username, incoming, smtp, password })
}

/// Addresses Microsoft keeps the mail of (Outlook.com and its older names).
pub fn email_is_microsoft(email: &str) -> bool {
    let domain = email.rsplit('@').next().unwrap_or("").to_ascii_lowercase();
    ["outlook.com", "hotmail.com", "live.com", "msn.com", "outlook.pt", "hotmail.pt", "live.com.pt"].contains(&domain.as_str())
}

/// The accounts found, each address once (Outlook may have it in two profiles), in the order found.
pub fn dedup(accounts: Vec<Account>) -> Vec<Account> {
    let mut seen = std::collections::BTreeSet::new();
    accounts.into_iter().filter(|a| seen.insert(a.email.to_ascii_lowercase())).collect()
}

fn security_code(s: Security) -> &'static str {
    match s {
        Security::Tls => "tls",
        Security::StartTls => "starttls",
        Security::None => "none",
    }
}

impl Account {
    /// The parameters of `account.add` that make it a Promail account.
    pub fn add_params(&self) -> Value {
        let mut v = json!({"email": self.email});
        let set = |v: &mut Value, k: &str, x: Value| {
            if let Some(o) = v.as_object_mut() {
                o.insert(k.to_string(), x);
            }
        };
        if !self.name.is_empty() {
            set(&mut v, "name", json!(self.name));
        }
        match self.kind {
            Kind::Microsoft => set(&mut v, "graph", json!(true)),
            Kind::Imap | Kind::Pop => {
                let prefix = if self.kind == Kind::Pop {
                    set(&mut v, "pop", json!(true));
                    "pop"
                } else {
                    "imap"
                };
                set(&mut v, "username", json!(self.username));
                if let Some(s) = &self.incoming {
                    set(&mut v, &format!("{prefix}Host"), json!(s.host));
                    set(&mut v, &format!("{prefix}Port"), json!(s.port));
                    set(&mut v, &format!("{prefix}Security"), json!(security_code(s.security)));
                }
                if let Some(s) = &self.smtp {
                    set(&mut v, "smtpHost", json!(s.host));
                    set(&mut v, "smtpPort", json!(s.port));
                    set(&mut v, "smtpSecurity", json!(security_code(s.security)));
                }
                if let Some(p) = &self.password {
                    set(&mut v, "password", json!(p));
                }
            }
        }
        v
    }

    /// How it reads in a list: "IMAP · mail.procenter.co.ao".
    pub fn how(&self) -> String {
        match (&self.kind, &self.incoming) {
            (Kind::Microsoft, _) => "Microsoft 365 / Exchange".to_string(),
            (Kind::Imap, Some(s)) => format!("IMAP · {}", s.host),
            (Kind::Pop, Some(s)) => format!("POP3 · {}", s.host),
            (_, None) => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(s: &str) -> RegValue {
        let mut b: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
        b.extend([0, 0]);
        RegValue::Bytes(b)
    }

    fn values(list: &[(&str, RegValue)]) -> BTreeMap<String, RegValue> {
        list.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    /// An IMAP account as Outlook 2016 keeps it: text in UTF-16 binaries, the password a DPAPI blob
    /// behind its marker byte, opened by the caller.
    #[test]
    fn an_imap_account_with_its_password() {
        let secret: Vec<u8> = "s3gredo!".encode_utf16().flat_map(u16::to_le_bytes).chain([0, 0]).collect();
        let v = values(&[
            ("Account Name", wide("eduardo@procenter.co.ao")),
            ("Display Name", wide("Eduardo Romeu")),
            ("Email", wide("eduardo@procenter.co.ao")),
            ("IMAP Server", wide("mail.procenter.co.ao")),
            ("IMAP Port", RegValue::Number(993)),
            ("IMAP Use SSL", RegValue::Number(1)),
            ("IMAP User", wide("eduardo@procenter.co.ao")),
            ("IMAP Password", RegValue::Bytes([vec![2u8], b"BLOB".to_vec()].concat())),
            ("SMTP Server", wide("mail.procenter.co.ao")),
            ("SMTP Port", RegValue::Number(465)),
            ("SMTP Secure Connection", RegValue::Number(1)),
        ]);
        let opened = secret.clone();
        let a = account("Outlook", &v, &move |b| (b == b"BLOB").then(|| opened.clone())).unwrap();
        assert_eq!(a.kind, Kind::Imap);
        assert_eq!(a.name, "Eduardo Romeu");
        assert_eq!(a.incoming, Some(Server { host: "mail.procenter.co.ao".into(), port: 993, security: Security::Tls }));
        assert_eq!(a.smtp, Some(Server { host: "mail.procenter.co.ao".into(), port: 465, security: Security::Tls }));
        assert_eq!(a.password.as_deref(), Some("s3gredo!"));
        let p = a.add_params();
        assert_eq!(p["imapHost"], "mail.procenter.co.ao");
        assert_eq!(p["imapSecurity"], "tls");
        assert_eq!(p["smtpPort"], 465);
        assert_eq!(p["password"], "s3gredo!");
        assert_eq!(a.how(), "IMAP · mail.procenter.co.ao");
        // A password that can't be opened: the account still, asked for at sign-in.
        let a = account("Outlook", &v, &|_| None).unwrap();
        assert!(a.password.is_none() && a.add_params().get("password").is_none());
    }

    /// POP with STARTTLS and plain-text values (REG_SZ), ports left out: the usual ones.
    #[test]
    fn a_pop_account_and_its_defaults() {
        let v = values(&[
            ("Email", RegValue::Text("loja@braleza.com".into())),
            ("POP3 Server", RegValue::Text("mail.braleza.com".into())),
            ("POP3 Secure Connection", RegValue::Number(2)),
            ("SMTP Server", RegValue::Text("mail.braleza.com".into())),
            ("SMTP Secure Connection", RegValue::Number(2)),
        ]);
        let a = account("Outlook", &v, &|_| None).unwrap();
        assert_eq!(a.kind, Kind::Pop);
        assert_eq!(a.username, "loja@braleza.com");
        assert_eq!(a.incoming.as_ref().map(|s| (s.port, s.security)), Some((110, Security::StartTls)));
        assert_eq!(a.smtp.as_ref().map(|s| (s.port, s.security)), Some((587, Security::StartTls)));
        let p = a.add_params();
        assert_eq!((p["pop"].as_bool(), p["popHost"].as_str()), (Some(true), Some("mail.braleza.com")));
    }

    /// Exchange / Microsoft 365: signed in with Microsoft; address books and calendars aren't accounts.
    #[test]
    fn microsoft_accounts_and_what_isnt_an_account() {
        let v = values(&[("Email", wide("ana@empresa.onmicrosoft.com")), ("clsid", wide(EXCHANGE_CLSID))]);
        let a = account("Outlook", &v, &|_| None).unwrap();
        assert_eq!(a.kind, Kind::Microsoft);
        assert_eq!(a.add_params(), json!({"email": "ana@empresa.onmicrosoft.com", "graph": true}));
        assert!(account("Outlook", &values(&[("Account Name", wide("Livro de Endereços"))]), &|_| None).is_none());
        assert!(account("Outlook", &values(&[("Email", wide("not an address"))]), &|_| None).is_none());
        let twice = vec![a.clone(), Account { profile: "Outro".into(), ..a.clone() }];
        assert_eq!(dedup(twice).len(), 1);
    }
}
