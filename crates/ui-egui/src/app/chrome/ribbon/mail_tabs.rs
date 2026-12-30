//! The ribbon's tabs in Mail: Home, Send / Receive, Search and View.

use super::quick_steps_menu;
use crate::*;

/// Whether a command can run now (its button is greyed out when it can't).
fn enabled(s: &Session, id: &str) -> bool {
    s.registry().get(id).is_some_and(|c| (c.enabled)(s).is_none()) && s.command_locked(id).is_none()
}

/// Home: new items, deleting, moving, responding, tags and finding.
pub(super) fn ribbon_home(ui: &mut Ui, s: &Session, t: Tokens, acts: &mut Vec<Action>) {
    if widgets::accent_button(ui, Icon::NewMail, "New mail", &t, enabled(s, "mail.new")).on_hover_text(tl!("New mail (Ctrl+N)")).clicked() {
        acts.push(Action::Run("mail.new", json!({})));
    }
    // New items of other kinds, as Outlook's New Email drop-down.
    let r = widgets::split_arrow(ui, "New items", &t);
    egui::Popup::menu(&r).show(|ui| {
        if ui.button(tl!("Email message")).clicked() {
            acts.push(Action::Run("mail.new", json!({})));
            ui.close();
        }
        if ui.button(tl!("Event")).clicked() {
            acts.push(Action::Dialog(Dialog::new_event(s, None)));
            ui.close();
        }
        if ui.button(tl!("Contact")).clicked() {
            acts.push(Action::Dialog(Dialog::new_contact()));
            ui.close();
        }
    });
    widgets::group(ui, &t, "New", false);
    if widgets::tool_button(ui, Icon::Delete, "Delete", &t, enabled(s, "mail.delete")).on_hover_text(tl!("Delete (Del)")).clicked() {
        // Asked first when it's for good (`act_run`).
        acts.push(Action::Run("mail.delete", json!({})));
    }
    // Ignore the conversation, as Outlook's Delete drop-down.
    let r = widgets::split_arrow(ui, "More delete options", &t);
    egui::Popup::menu(&r).show(|ui| {
        let ignoring = !s.selection.is_empty() && s.selected_iter().all(|m| s.is_ignored(m));
        let label = if ignoring { "Stop ignoring the conversation" } else { "Ignore the conversation" };
        if ui
            .add_enabled(enabled(s, "mail.ignore"), egui::Button::new(tl!(label)))
            .on_hover_text(tl!("Its messages, and replies that arrive later, go to Deleted Items"))
            .clicked()
        {
            acts.push(Action::Run("mail.ignore", json!({})));
            ui.close();
        }
        // Clean Up: what a later reply quotes in full goes to Deleted Items.
        ui.separator();
        let tip = tl!("Messages quoted in full by a later reply go to Deleted Items");
        if ui.add_enabled(enabled(s, "mail.cleanUp"), egui::Button::new(tl!("Clean up conversation"))).on_hover_text(tip).clicked() {
            acts.push(Action::Run("mail.cleanUp", json!({})));
            ui.close();
        }
        if ui.add_enabled(enabled(s, "folder.cleanUp"), egui::Button::new(tl!("Clean up folder"))).on_hover_text(tip).clicked() {
            acts.push(Action::Run("folder.cleanUp", json!({})));
            ui.close();
        }
    });
    if widgets::tool_button(ui, Icon::Archive, "Archive", &t, enabled(s, "mail.archive")).on_hover_text(tl!("Archive (Backspace)")).clicked() {
        acts.push(Action::Run("mail.archive", json!({})));
    }
    let in_junk = s.view_role() == Some(promail_engine::model::FolderRole::Junk);
    let (jid, jl) = if in_junk { ("mail.notJunk", "Not junk") } else { ("mail.junk", "Report junk") };
    if widgets::tool_button(ui, Icon::Junk, jl, &t, enabled(s, jid)).clicked() {
        acts.push(Action::Run(jid, json!({})));
    }
    // The Junk drop-down: the sender's lists, as Outlook's.
    let r = widgets::split_arrow(ui, "Junk options", &t);
    egui::Popup::menu(&r).show(|ui| junk_menu(ui, s, acts));
    widgets::group(ui, &t, "Delete", false);
    if widgets::tool_button(ui, Icon::Move, "Move to", &t, enabled(s, "mail.move")).on_hover_text(tl!("Move to a folder (Ctrl+Shift+V)")).clicked() {
        acts.push(Action::Dialog(Dialog::move_to()));
    }
    // Quick Steps: each done to the selection in one click (Ctrl+Shift+1…9).
    let r = widgets::menu_tool_button(ui, Icon::Steps, "Quick steps", &t, true);
    egui::Popup::menu(&r).show(|ui| quick_steps_menu(ui, s, acts));
    // Rules (issue #243: Home had no way to them): one made from the message, or all of them.
    let r = widgets::menu_tool_button(ui, Icon::Rules, "Rules", &t, true);
    egui::Popup::menu(&r).show(|ui| {
        let sender = s.first_selected().map(|m| m.from.email.clone()).filter(|e| !e.is_empty());
        if ui.add_enabled(sender.is_some(), egui::Button::new(tl!("Create rule…"))).clicked() {
            let account = s.first_selected().map(|m| m.key.account.as_str());
            acts.push(Action::Dialog(Dialog::rule_from(sender.as_deref().unwrap_or_default(), account)));
        }
        if ui.button(tl!("Manage rules")).clicked() {
            acts.push(Action::Dialog(Dialog::Rules));
        }
    });
    widgets::group(ui, &t, "Move", false);
    for (id, icon, label, tip) in [
        ("mail.reply", Icon::Reply, "Reply", "Reply (Ctrl+R)"),
        ("mail.replyAll", Icon::ReplyAll, "Reply all", "Reply all (Ctrl+Shift+R)"),
        ("mail.forward", Icon::Forward, "Forward", "Forward (Ctrl+F)"),
    ] {
        if widgets::tool_button(ui, icon, label, &t, enabled(s, id)).on_hover_text(tl!(tip)).clicked() {
            acts.push(Action::Run(id, json!({})));
        }
    }
    widgets::group(ui, &t, "Respond", false);
    let first = s.first_selected();
    let first_unread = first.is_some_and(|m| !m.flags.seen);
    let (ricon, rlabel) = if first_unread { (Icon::Read, "Mark read") } else { (Icon::Unread, "Mark unread") };
    if widgets::tool_button(ui, ricon, rlabel, &t, enabled(s, "mail.toggleRead")).on_hover_text(tl!("Read / Unread (Ctrl+Q / Ctrl+U)")).clicked() {
        acts.push(Action::Run("mail.toggleRead", json!({})));
    }
    // Mark All as Read for the folder on view (issue #197), as Outlook's Folder tab has it.
    let r = widgets::split_arrow(ui, "More ways to mark mail read", &t);
    egui::Popup::menu(&r).show(|ui| {
        let all = match &s.view {
            promail_engine::View::Folder { account, folder } => {
                let name = s.folder(account, folder).map_or_else(|| folder.clone(), crate::i18n::folder);
                tf!("Mark all in {folder} as read", folder = name)
            }
            _ => tl!("Mark all shown as read").to_string(),
        };
        if ui.add_enabled(enabled(s, "mail.markAllRead"), egui::Button::new(all)).clicked() {
            acts.push(Action::Run("mail.markAllRead", json!({})));
            ui.close();
        }
    });
    if widgets::tool_button(ui, Icon::Flag, "Flag", &t, enabled(s, "mail.flag")).on_hover_text(tl!("Flag / Unflag (Insert)")).clicked() {
        acts.push(Action::Run("mail.flag", json!({})));
    }
    // Follow Up: when it's due, as Outlook's flag drop-down.
    let r = widgets::split_arrow(ui, "Follow up", &t);
    egui::Popup::menu(&r).show(|ui| organize::follow_up_menu(ui, s, &t, acts));
    let sel = !s.selection.is_empty();
    let r = widgets::menu_tool_button(ui, Icon::Tag, "Categorize", &t, sel);
    egui::Popup::menu(&r).show(|ui| organize::categorize_menu(ui, s, &t, acts));
    let pinned = first.is_some_and(|m| m.flags.pinned());
    if widgets::tool_button(ui, Icon::Pin, if pinned { "Unpin" } else { "Pin" }, &t, sel).clicked() {
        acts.push(Action::Run("mail.pin", json!({"on": !pinned})));
    }
    let r = widgets::menu_tool_button(ui, Icon::Clock, "Snooze", &t, sel);
    egui::Popup::menu(&r).show(|ui| organize::snooze_menu(ui, s, &t, acts));
    widgets::group(ui, &t, "Tags", false);
    // Show only some mail, as Outlook's Filter Email.
    let r = widgets::menu_tool_button(ui, Icon::Funnel, "Filter", &t, true);
    egui::Popup::menu(&r).show(|ui| {
        for f in promail_engine::ListFilter::EVERY {
            if ui.selectable_label(s.filter == f, tl!(f.label())).clicked() {
                acts.push(Action::Run("list.filter", json!({"value": f.code()})));
                ui.close();
            }
        }
    });
    widgets::group(ui, &t, "Find", true);
}

/// Send / Receive: every folder, this one, the Outbox, its progress (`progress`: its window
/// open) and stopping it, and working offline (`has_files`: not in the browser).
pub(super) fn ribbon_send_receive(ui: &mut Ui, s: &Session, t: Tokens, has_files: bool, progress: &mut bool, acts: &mut Vec<Action>) {
    if widgets::tool_button(ui, Icon::Sync, "Send / Receive all folders", &t, enabled(s, "mail.sync")).on_hover_text("F9").clicked() {
        acts.push(Action::Run("mail.sync", json!({})));
    }
    if widgets::tool_button(ui, Icon::Folder, "Update folder", &t, enabled(s, "folder.sync")).on_hover_text("Shift+F9").clicked() {
        acts.push(Action::Run("folder.sync", json!({})));
    }
    if widgets::tool_button(ui, Icon::Send, "Send all", &t, enabled(s, "outbox.send") && !s.prefs.work_offline)
        .on_hover_text(tl!("Send what's waiting in the Outbox"))
        .clicked()
    {
        acts.push(Action::Run("outbox.send", json!({})));
    }
    if widgets::tool_button(ui, Icon::ListBullet, "Show progress", &t, true)
        .on_hover_text(tl!("How each account's sending and receiving goes"))
        .clicked()
    {
        *progress = true;
    }
    let going = s.send_receive.open().next().is_some();
    if widgets::tool_button(ui, Icon::Close, "Cancel all", &t, going).on_hover_text(tl!("Stop sending and receiving")).clicked() {
        acts.push(Action::Run("mail.cancelSync", json!({})));
    }
    widgets::group(ui, &t, "Send & Receive", !has_files);
    // Working offline: no connections; mail you send waits in the Outbox.
    if has_files {
        let off = s.prefs.work_offline;
        let mut r = ui
            .selectable_label(off, tl!("Work offline"))
            .on_hover_text(tl!("Close every connection: changes, mail you send and drafts wait on this computer"));
        crate::keytips::apply(ui, "Work offline", &mut r, true, &t);
        if r.clicked() {
            acts.push(Action::Run("mail.workOffline", json!({"on": !off})));
        }
        widgets::group(ui, &t, "Preferences", true);
    }
}

/// Search, while searching: where it looks, terms to narrow it, Close Search.
pub(super) fn ribbon_search(ui: &mut Ui, s: &Session, ust: &mut UiState, t: Tokens, acts: &mut Vec<Action>) {
    let query = s.search.as_ref().map(|(q, _)| q.clone()).unwrap_or_else(|| ust.search_text.clone());
    let current = s.search.as_ref().map_or(s.prefs.search_scope, |(_, scope)| *scope);
    ui.label(RichText::new(tl!("Look in")).color(t.dim));
    for scope in SearchScope::ALL {
        if ui.selectable_label(scope == current, scope_label(scope)).clicked() && scope != current {
            acts.push(Action::Run("search.run", json!({"query": query, "scope": scope.code()})));
        }
    }
    widgets::group(ui, &t, "Scope", false);
    // Terms to type a name after: put in the box, ready for it.
    for (icon, label, term) in [(Icon::Person, "From", "from:"), (Icon::Send, "Sent to", "to:"), (Icon::Read, "Subject", "subject:")] {
        if widgets::tool_button(ui, icon, label, &t, true).clicked() {
            let text = &mut ust.search_text;
            if !text.is_empty() && !text.ends_with(' ') {
                text.push(' ');
            }
            text.push_str(term);
            ust.focus_search = true;
            ust.search_cursor_end = true;
        }
    }
    // Terms that narrow at once: on, or off again.
    let words: Vec<&str> = query.split_whitespace().collect();
    for (icon, label, term) in [
        (Icon::Attach, "Has attachments", "has:attachment"),
        (Icon::Unread, "Unread", "is:unread"),
        (Icon::Tag, "Categorized", "is:categorized"),
        (Icon::Flag, "Flagged", "is:flagged"),
        (Icon::Warning, "Important", "is:important"),
        (Icon::Send, "Awaiting reply", "is:awaiting"),
    ] {
        let on = words.iter().any(|w| w.eq_ignore_ascii_case(term));
        if widgets::tool_toggle(ui, icon, label, &t, on).clicked() {
            let q = if on {
                words.iter().filter(|w| !w.eq_ignore_ascii_case(term)).copied().collect::<Vec<_>>().join(" ")
            } else if query.trim().is_empty() {
                term.to_string()
            } else {
                format!("{} {term}", query.trim_end())
            };
            ust.search_text = q.clone();
            if q.trim().is_empty() {
                acts.push(Action::Run("search.clear", json!({})));
            } else {
                acts.push(Action::Run("search.run", json!({"query": q, "scope": current.code()})));
            }
        }
    }
    widgets::group(ui, &t, "Refine", false);
    if widgets::tool_button(ui, Icon::Close, "Close search", &t, true).clicked() {
        acts.push(Action::Run("search.clear", json!({})));
        ust.search_text.clear();
        ust.tab = RibbonTab::Home;
    }
    widgets::group(ui, &t, "Close", true);
}

/// View: the reading pane, the list's look and arrangement, the message, the theme (`dark`: the
/// one chosen, `None` the system's).
pub(super) fn ribbon_view(ui: &mut Ui, s: &Session, t: Tokens, dark: Option<bool>, acts: &mut Vec<Action>) {
    // Buttons as Home's are, so the row folds as Home's does in a narrow
    // window (labels go from the end) instead of scrolling: the reading pane's
    // place and the theme in a menu each, the rest turned on or off.
    let r = widgets::menu_tool_button(ui, Icon::Layout, "Reading pane", &t, true);
    egui::Popup::menu(&r).show(|ui| {
        for (v, label, code) in [(ReadingPane::Right, "Right", "right"), (ReadingPane::Bottom, "Bottom", "bottom"), (ReadingPane::Off, "Off", "off")]
        {
            if ui.selectable_label(s.prefs.reading_pane == v, tl!(label)).clicked() {
                acts.push(Action::Run("view.readingPane", json!({"value": code})));
                ui.close();
            }
        }
    });
    widgets::group(ui, &t, "Reading pane", false);
    for (on, icon, label, tip, id) in [
        (s.prefs.focused_inbox, Icon::Inbox, "Focused Inbox", "Put newsletters and automatic mail in Other", "view.focused"),
        (s.prefs.conversations, Icon::Conversation, "Conversations", "Group messages by conversation", "view.conversations"),
        (s.prefs.show_preview, Icon::Preview, "Message preview", "", "view.preview"),
        (s.prefs.compact, Icon::Compact, "Compact", "", "view.compact"),
        (s.prefs.single_line, Icon::ListBullet, "Single line", "One line a message: the sender, the subject and the time", "view.singleLine"),
        (!s.prefs.folder_pane_minimized, Icon::Folder, "Folder pane", "", "view.folderPane"),
        (s.prefs.show_favorites, Icon::Star, "Favorites", "Show Favorites at the top of the folder pane", "view.favorites"),
    ] {
        let r = widgets::tool_toggle(ui, icon, label, &t, on);
        let r = if tip.is_empty() { r } else { r.on_hover_text(tl!(tip)) };
        if r.clicked() {
            acts.push(Action::Run(id, json!({})));
        }
    }
    // The To-Do Bar beside the mail: its parts, each on or off, as Outlook's menu.
    let bar = s.prefs.todo_bar;
    let r = widgets::menu_tool_button(ui, Icon::Task, "To-Do Bar", &t, true)
        .on_hover_text(tl!("Show the calendar, what's coming up and your tasks beside the mail"));
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for (on, label, part) in
            [(bar.calendar, "Calendar", "calendar"), (bar.appointments, "Appointments", "appointments"), (bar.tasks, "Tasks", "tasks")]
        {
            let mut now = on;
            if ui.checkbox(&mut now, tl!(label)).changed() {
                acts.push(Action::Run("view.todoBar", json!({"part": part, "on": now})));
            }
        }
        ui.separator();
        if ui.selectable_label(!bar.shown(), tl!("Off")).clicked() {
            acts.push(Action::Run("view.todoBar", json!({"off": true})));
            ui.close();
        }
    });
    // The folder pane's text size, row height and indent (issue #184).
    let r = widgets::menu_tool_button(ui, Icon::Compact, "Folder density", &t, true).on_hover_text(tl!("How tightly the folder pane's folders sit"));
    egui::Popup::menu(&r).show(|ui| {
        for (d, label) in [
            (promail_engine::FolderDensity::Spacious, "Spacious"),
            (promail_engine::FolderDensity::Medium, "Medium"),
            (promail_engine::FolderDensity::Compact, "Compact"),
        ] {
            if ui.selectable_label(s.prefs.folder_density == d, tl!(label)).clicked() {
                acts.push(Action::Run("view.folderDensity", json!({"value": d.code()})));
                ui.close();
            }
        }
    });
    widgets::group(ui, &t, "Layout", false);
    let arrange = tf!("Arrange by: {field}", field = tl!(s.prefs.arrange.label()));
    let r = widgets::menu_tool_button(ui, Icon::Sort, widgets::Label::shown("Arrange by", &arrange), &t, true);
    egui::Popup::menu(&r).show(|ui| list::arrange_menu(ui, s, acts));
    if widgets::tool_toggle(ui, Icon::Sort, "Reverse sort", &t, s.prefs.reverse_sort).clicked() {
        acts.push(Action::Run("view.reverseSort", json!({})));
    }
    widgets::group(ui, &t, "Arrangement", false);
    // The message's source, headers and all, in a window of its own (issue #27).
    let one = s.reading.is_some() || s.focus.is_some() || !s.selection.is_empty();
    if widgets::tool_button(ui, Icon::Source, "Message source", &t, one).on_hover_text(tl!("View the message as it came, headers and all")).clicked()
        && one
    {
        acts.push(Action::Run("message.source", json!({})));
    }
    if widgets::tool_toggle(ui, Icon::ClearFormat, "Plain text", &t, !s.prefs.show_html)
        .on_hover_text(tl!("Show mail without its formatting"))
        .clicked()
    {
        acts.push(Action::Run("view.html", json!({})));
    }
    widgets::group(ui, &t, "Message", false);
    let theme_icon = if dark == Some(true) { Icon::Moon } else { Icon::Sun };
    let r = widgets::menu_tool_button(ui, theme_icon, "Theme", &t, true);
    egui::Popup::menu(&r).show(|ui| {
        for (v, label) in [(None, "System"), (Some(false), "Light"), (Some(true), "Dark")] {
            if ui.selectable_label(dark == v, tl!(label)).clicked() {
                acts.push(Action::SetDark(v));
                ui.close();
            }
        }
    });
    // Big icons over their labels, in named groups (Outlook's classic
    // ribbon), or one row of small ones.
    if widgets::tool_toggle(ui, Icon::Ribbon, "Classic ribbon", &t, s.prefs.classic_ribbon)
        .on_hover_text(tl!("Big buttons with their names under them, in named groups"))
        .clicked()
    {
        acts.push(Action::Run("view.classicRibbon", json!({})));
    }
    widgets::group(ui, &t, "Appearance", true);
}

/// The width the ribbon's row is seen in (kept by `ribbon`).
pub(super) const HOME_ROOM: &str = "promail-home-room";

/// Home, simplified (the ribbon as a toolbar, the classic ribbon off). Promail: no "New mail"
/// here, the bar above has it. At the row's start its own functions (`promail_funcoes`); at its
/// far end one group of buttons in the order a message is dealt with (answer it, put it away,
/// mark it, then how the list and the pane are shown). A narrow window takes the names off, those
/// less used first; where not even the icons fit, Promail's functions go in one menu.
pub(super) fn ribbon_home_simple(ui: &mut Ui, s: &Session, t: Tokens, acts: &mut Vec<Action>) {
    use crate::promail_funcoes::{self as own, NAMES};
    use crate::promail_style::{button_width, row_button};
    // Placed by widths worked out here, before anything is drawn: by the last frame's, the row
    // moved a frame late and, with the ribbon's own fit answering it, never came to rest.
    let room = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique(HOME_ROOM))).unwrap_or(0.0);
    let space = ui.spacing().item_spacing.x;
    let font = theme::regular(crate::sizes::BODY);
    // The far end's named buttons, in the order they stand, after Promail's own eight.
    const END: [(&str, Icon, &str, &str); 7] = [
        ("mail.reply", Icon::Reply, "Reply", "Reply (Ctrl+R)"),
        ("mail.replyAll", Icon::ReplyAll, "Reply all", "Reply all (Ctrl+Shift+R)"),
        ("mail.forward", Icon::Forward, "Forward", "Forward (Ctrl+F)"),
        ("mail.archive", Icon::Archive, "Archive", "Archive (Backspace)"),
        ("mail.move", Icon::Move, "Move to", "Move to a folder (Ctrl+Shift+V)"),
        ("mail.delete", Icon::Delete, "Delete", "Delete (Del)"),
        ("", Icon::Funnel, "Filter", ""),
    ];
    let first_end = NAMES.len();
    let has_menu = |i: usize| i == 6 || i == first_end + 6;
    let labels: Vec<&str> = NAMES.into_iter().chain(END.iter().map(|b| tl!(b.2))).collect();
    let names: Vec<f32> = labels.iter().map(|n| ui.painter().layout_no_wrap((*n).to_string(), font.clone(), t.text).size().x).collect();
    let extra = |i: usize| names.get(i).map_or(0.0, |w| button_width(Some(*w), false) - button_width(None, false));
    // The names that are kept longest first.
    const KEPT: [usize; 15] = [8, 10, 11, 13, 0, 1, 9, 12, 3, 5, 4, 2, 6, 7, 14];
    // Buttons without a name (read, flag, more, the contact), the lines 9 wide, a gap after each.
    let bare = |i: usize| button_width(None, has_menu(i)) + space;
    let line = 9.0 + space;
    let end_bare: f32 = (first_end..first_end + END.len()).map(bare).sum::<f32>() + 4.0 * (32.0 + space) + 3.0 * line;
    let own_bare: f32 = (0..first_end).map(bare).sum::<f32>() + line;
    // Between the two groups, so they read as two.
    const BETWEEN: f32 = 18.0;
    let folded = own_bare + end_bare + BETWEEN > room;
    let own_least = if folded { button_width(None, true) + space } else { own_bare };
    let mut left = room - own_least - end_bare - BETWEEN;
    let mut named = [false; 15];
    for i in KEPT.into_iter().filter(|i| !folded || *i >= first_end) {
        if extra(i) > left {
            break;
        }
        left -= extra(i);
        if let Some(n) = named.get_mut(i) {
            *n = true;
        }
    }
    let is_named = |i: usize| named.get(i).copied().unwrap_or(false);

    // Promail's own.
    if folded {
        own::menu(ui, s, &t, acts);
    } else {
        for i in 0..first_end {
            if i == 3 {
                widgets::group_sep(ui, &t);
            }
            own::button(ui, s, &t, i, is_named(i), acts);
        }
    }
    ui.add_space((BETWEEN + left).max(0.0).floor());

    // Under a page of Promail's the message selected is out of sight: nothing's done to it.
    let away = own::page_open(ui.ctx());
    for (n, (id, icon, label, tip)) in END.into_iter().enumerate() {
        let i = first_end + n;
        if n == 6 {
            break;
        }
        // Answer it; put it away: kept, moved, then thrown out (not undone by a look, last).
        if n == 3 {
            widgets::group_sep(ui, &t);
        }
        let on = enabled(s, id) && !away;
        let mut r = row_button(ui, &t, icon, tl!(label), is_named(i), false, on, false);
        crate::keytips::apply(ui, label, &mut r, on, &t);
        if r.on_hover_text(tl!(tip)).clicked() {
            acts.push(if id == "mail.move" { Action::Dialog(Dialog::move_to()) } else { Action::Run(id, json!({})) });
        }
    }
    widgets::group_sep(ui, &t);

    // Mark it, and the rest of Home under "⋯".
    let first = s.first_selected();
    let first_unread = first.is_some_and(|m| !m.flags.seen);
    let (ricon, rtip) = if first_unread { (Icon::Read, "Mark read") } else { (Icon::Unread, "Mark unread") };
    // Icons alone: "Mark read" and "Mark unread" aren't as wide as each other, and the row moved
    // with every message selected.
    if ui.add_enabled_ui(!away, |ui| widgets::icon_action(ui, ricon, rtip, &t).clicked()).inner && enabled(s, "mail.toggleRead") {
        acts.push(Action::Run("mail.toggleRead", json!({})));
    }
    if ui.add_enabled_ui(!away, |ui| widgets::icon_action(ui, Icon::Flag, "Flag", &t).clicked()).inner && enabled(s, "mail.flag") {
        acts.push(Action::Run("mail.flag", json!({})));
    }
    let r = widgets::icon_more(ui, "More actions", &t);
    egui::Popup::menu(&r).show(|ui| ui.add_enabled_ui(!away, |ui| home_more_menu(ui, s, &t, acts)));
    widgets::group_sep(ui, &t);

    // How it's shown: the list filtered, the person beside the message.
    let mut r = row_button(ui, &t, Icon::Funnel, tl!("Filter"), is_named(first_end + 6), true, !away, false);
    crate::keytips::apply(ui, "Filter", &mut r, !away, &t);
    egui::Popup::menu(&r).show(|ui| {
        for f in promail_engine::ListFilter::EVERY {
            if ui.selectable_label(s.filter == f, tl!(f.label())).clicked() {
                acts.push(Action::Run("list.filter", json!({"value": f.code()})));
                ui.close();
            }
        }
    });
    crate::promail_contact::toolbar_toggle(ui, &t, away);
    ui.ctx().data_mut(|d| {
        let f = d.get_temp_mut_or_default::<widgets::RibbonFit>(widgets::ribbon_fit_id());
        f.labels.clear();
        f.count = 0;
    });
}

/// Home's "⋯": new items other than mail, junk, follow up, tags, pin, quick steps and rules,
/// the conversation's commands.
fn home_more_menu(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let first = s.first_selected();
    let sel = !s.selection.is_empty();
    ui.menu_button(tl!("New items"), |ui| {
        if ui.button(tl!("Event")).clicked() {
            acts.push(Action::Dialog(Dialog::new_event(s, None)));
            ui.close();
        }
        if ui.button(tl!("Contact")).clicked() {
            acts.push(Action::Dialog(Dialog::new_contact()));
            ui.close();
        }
    });
    ui.separator();
    let in_junk = s.view_role() == Some(promail_engine::model::FolderRole::Junk);
    let (jid, jl) = if in_junk { ("mail.notJunk", "Not junk") } else { ("mail.junk", "Report junk") };
    if ui.add_enabled(enabled(s, jid), egui::Button::new(tl!(jl))).clicked() {
        acts.push(Action::Run(jid, json!({})));
        ui.close();
    }
    ui.menu_button(tl!("Junk options"), |ui| junk_menu(ui, s, acts));
    ui.separator();
    ui.menu_button(tl!("Follow up"), |ui| organize::follow_up_menu(ui, s, t, acts));
    ui.add_enabled_ui(sel, |ui| {
        ui.menu_button(tl!("Categorize"), |ui| organize::categorize_menu(ui, s, t, acts));
        ui.menu_button(tl!("Snooze"), |ui| organize::snooze_menu(ui, s, t, acts));
    });
    let pinned = first.is_some_and(|m| m.flags.pinned());
    if ui.add_enabled(sel, egui::Button::new(tl!(if pinned { "Unpin" } else { "Pin" }))).clicked() {
        acts.push(Action::Run("mail.pin", json!({"on": !pinned})));
        ui.close();
    }
    ui.separator();
    ui.menu_button(tl!("Quick steps"), |ui| quick_steps_menu(ui, s, acts));
    ui.menu_button(tl!("Rules"), |ui| {
        let sender = s.first_selected().map(|m| m.from.email.clone()).filter(|e| !e.is_empty());
        if ui.add_enabled(sender.is_some(), egui::Button::new(tl!("Create rule…"))).clicked() {
            let account = s.first_selected().map(|m| m.key.account.as_str());
            acts.push(Action::Dialog(Dialog::rule_from(sender.as_deref().unwrap_or_default(), account)));
        }
        if ui.button(tl!("Manage rules")).clicked() {
            acts.push(Action::Dialog(Dialog::Rules));
        }
    });
    ui.separator();
    let ignoring = sel && s.selected_iter().all(|m| s.is_ignored(m));
    let label = if ignoring { "Stop ignoring the conversation" } else { "Ignore the conversation" };
    if ui.add_enabled(enabled(s, "mail.ignore"), egui::Button::new(tl!(label))).clicked() {
        acts.push(Action::Run("mail.ignore", json!({})));
        ui.close();
    }
    if ui.add_enabled(enabled(s, "mail.cleanUp"), egui::Button::new(tl!("Clean up conversation"))).clicked() {
        acts.push(Action::Run("mail.cleanUp", json!({})));
        ui.close();
    }
    if ui.add_enabled(enabled(s, "mail.markAllRead"), egui::Button::new(tl!("Mark all shown as read"))).clicked() {
        acts.push(Action::Run("mail.markAllRead", json!({})));
        ui.close();
    }
}
