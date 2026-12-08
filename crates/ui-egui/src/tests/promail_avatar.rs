//! Promail: each account's round picture (its mailbox in the folder pane, the top bar, File ›
//! Info): the photo chosen for it, else its address's photo, else its initials in its colour.

use super::*;
use crate::Action;
use crate::promail_avatar::{AccountAvatar, account_avatar_source};

/// Services whose picture picker hands over one file.
struct PicksPicture(std::path::PathBuf);

impl crate::Services for PicksPicture {
    stub_services!(clock, save_path, open_path);
    fn pick_files(&mut self) -> Vec<std::path::PathBuf> {
        vec![self.0.clone()]
    }
}

fn source(a: &MailApp) -> AccountAvatar {
    let c = a.session.account("sample").unwrap().config.clone();
    account_avatar_source(&a.session, &c)
}

/// The sample mailbox shows its initials in its colour; its address's photo (here its
/// contact's) once there's one; the photo chosen for it (made square and small, kept in the
/// data folder, read again at the next start) over both; taken away, its address's again.
#[test]
fn an_accounts_picture_is_its_photo_else_its_addresss_else_its_initials() {
    let (mut a, dir) = app("account-avatar");
    let ctx = egui::Context::default();
    let size = egui::vec2(1280.0, 900.0);
    frame(&ctx, &mut a, vec![]);
    let c = a.session.account("sample").unwrap().config.clone();
    let letters = crate::promail_topbar::initials(&c.name, &c.email);
    match source(&a) {
        AccountAvatar::Initials { letters: l, color } => {
            assert_eq!(l, letters);
            assert_eq!(color, crate::theme::account_color(c.color));
        }
        other => panic!("{other:?}"),
    }
    let texts = drawn_strings(&ctx, &mut a, size);
    assert!(texts.iter().any(|t| *t == letters), "its initials on its mailbox: {texts:?}");

    // Its address's photo: a contact's, as a sender's would be.
    let face = image::RgbaImage::from_pixel(40, 40, image::Rgba([10, 120, 200, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(face).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let png = png.into_inner();
    let uri = format!("data:image/png;base64,{}", mailcraft_engine::model::base64::encode(&png));
    a.run("contact.create", json!({"name": "Riley", "emails": [c.email], "photo": uri}));
    a.session.pim_revision += 1;
    a.session.want_photos(&[]);
    assert!(matches!(source(&a), AccountAvatar::Web(p) if *p == *png), "its address's photo");

    // One chosen: its middle square, 256 across.
    let file = dir.join("me.png");
    image::RgbaImage::from_fn(600, 400, |x, _| image::Rgba([if x < 300 { 200 } else { 20 }, 40, 40, 255])).save(&file).unwrap();
    a.services = Box::new(PicksPicture(file));
    a.act(Action::AccountPhoto { account: "sample".into(), remove: false });
    let c = a.session.account("sample").unwrap().config.clone();
    assert_eq!(c.photo.as_deref(), Some("sample.png"), "{:?}", a.session.notices);
    let kept = dir.join("photos").join("accounts").join("sample.png");
    let img = image::open(&kept).unwrap();
    assert_eq!((img.width(), img.height()), (256, 256));
    let AccountAvatar::Chosen(chosen) = source(&a) else { panic!("{:?}", source(&a)) };
    assert_eq!(*chosen, *std::fs::read(&kept).unwrap());
    assert_eq!(a.session.photo(&c.email).as_deref(), Some(&*chosen), "the account's own address shows it too");
    let texts = drawn_strings(&ctx, &mut a, size);
    assert!(!texts.iter().any(|t| *t == letters), "a photo, not its initials: {texts:?}");

    // Read again at the next start.
    let store = scratch_store(Store::open(&dir).unwrap());
    let again = Session::open(Some(store), Clock::new(NOW, 0));
    assert_eq!(again.account_photo("sample").as_deref(), Some(&*chosen));

    // Taken away: the file too, and its address's photo is shown again.
    a.act(Action::AccountPhoto { account: "sample".into(), remove: true });
    assert!(a.session.account("sample").unwrap().config.photo.is_none());
    assert!(!kept.exists());
    assert!(matches!(source(&a), AccountAvatar::Web(_)));

    // Not a picture: said, nothing chosen.
    let text = dir.join("not.png");
    std::fs::write(&text, b"hello").unwrap();
    a.services = Box::new(PicksPicture(text));
    a.act(Action::AccountPhoto { account: "sample".into(), remove: false });
    assert!(a.session.account("sample").unwrap().config.photo.is_none());
    assert!(!a.session.notices.is_empty());
}

/// The folder pane's mailboxes and the top bar's accounts draw their pictures in every
/// density and both layouts, without a panic, the account's address still named.
#[test]
fn mailboxes_are_drawn_with_their_pictures() {
    for classic in [true, false] {
        for density in ["compact", "medium", "spacious"] {
            let (mut a, _) = app(&format!("account-avatar-{classic}-{density}"));
            a.session.prefs.classic_layout = classic;
            a.run("view.folderDensity", json!({"value": density}));
            let ctx = egui::Context::default();
            frame(&ctx, &mut a, vec![]);
            let texts = drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
            let email = a.session.account("sample").unwrap().config.email.clone();
            assert!(has(&texts, &email), "{classic} {density}: {texts:?}");
        }
    }
}
