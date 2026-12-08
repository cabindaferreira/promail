//! Options' AI agents card: connecting an assistant to MailCraft's MCP server. Claude Desktop in
//! one click, its settings file changed only once the user confirms (and everything else in it
//! kept); for Cursor, VS Code, Claude Code and the others, what to paste copied. The program
//! they start (`mailcraft-cli mcp`) is shown. Nothing here asks the network.

use mailcraft_engine::agents::setup;

use super::*;

/// What the rows say after a click: Claude Desktop asked to be connected, what came of it, and
/// what was copied.
#[derive(Clone, Default)]
struct Connecting {
    confirming: bool,
    said: Option<Result<String, String>>,
    copied: Option<&'static str>,
}

fn state_id() -> egui::Id {
    egui::Id::unique("agents-connect")
}

pub(super) fn connect(t: &Tokens, ui: &mut Ui) {
    // The app itself, beside which the command-line program is installed (none on the web).
    let Some(cli) = std::env::current_exe().ok().map(|exe| setup::cli_beside(&exe)) else { return };
    let mut st: Connecting = ui.data(|d| d.get_temp(state_id())).unwrap_or_default();
    let shown = cli.display().to_string();
    if let Some(config) = setup::claude_desktop_config() {
        let about = tf!(
            "Adds MailCraft to Claude Desktop's settings ({path}), keeping everything else in them. Restart Claude Desktop afterwards.",
            path = config.display()
        );
        setting(ui, t, false, tl!("Connect to Claude Desktop"), Some(&about), |ui| {
            if st.confirming {
                ui.horizontal(|ui| {
                    ui.label(tl!("Add MailCraft to Claude Desktop?"));
                    if ui.button(tl!("Connect")).clicked() {
                        st.confirming = false;
                        st.said = Some(match setup::connect_claude_desktop(&config, &cli) {
                            Ok(()) => Ok(tl!("Claude Desktop is connected: restart it to use MailCraft").to_string()),
                            Err(e) => Err(tf!("Claude Desktop's settings weren't changed: {why}", why = e)),
                        });
                    }
                    if ui.button(tl!("Cancel")).clicked() {
                        st.confirming = false;
                    }
                });
            } else if setup::connected(&config, &cli) && st.said.is_none() {
                ui.label(RichText::new(tl!("Connected")).color(t.dim));
            } else if ui.button(tl!("Connect…")).clicked() {
                st.confirming = true;
                st.said = None;
            }
        });
        match &st.said {
            Some(Ok(said)) => {
                ui.label(RichText::new(said.as_str()).color(t.text));
            }
            Some(Err(said)) => {
                ui.add(egui::Label::new(RichText::new(said.as_str()).color(t.danger)).wrap());
            }
            None => {}
        }
    }
    let about = tl!("Cursor, VS Code and others: paste the configuration in their MCP settings. Claude Code: run the command.");
    setting(ui, t, false, tl!("Other assistants"), Some(about), |ui| {
        ui.horizontal(|ui| {
            if ui.button(tl!("Copy configuration")).clicked() {
                ui.ctx().copy_text(setup::config_snippet(&cli));
                st.copied = Some("config");
            }
            if ui.button(tl!("Copy the Claude Code command")).clicked() {
                ui.ctx().copy_text(setup::claude_code_command(&cli));
                st.copied = Some("command");
            }
            if st.copied.is_some() {
                ui.label(RichText::new(tl!("Copied")).color(t.dim));
            }
        });
    });
    ui.add(egui::Label::new(RichText::new(tf!("The program assistants start: {path} mcp", path = shown)).color(t.dim).small()).wrap());
    ui.data_mut(|d| d.insert_temp(state_id(), st));
}
