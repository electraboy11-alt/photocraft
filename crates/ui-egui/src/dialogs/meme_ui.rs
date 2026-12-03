//! Type › Meme Caption…: the dialog for `type.memeCaption`, with the top and bottom captions,
//! the font, the text and outline colours and whether the captions are in capitals. OK runs the
//! command as one history step; agents, Actions and the CLI call it directly with the same params.

use craft::ui::contract::Bind;
use craft::ui::dialog::DialogId;
use craft::ui::patterns::form_dialogs::{DialogFields, Param, ParamDialog, ParamKind, ParamResult};
use serde_json::{Map, Value, json};

use crate::PhotocraftApp;
use crate::dialogs::params;

/// The command the dialog runs; also the dialog's key.
pub const COMMAND: &str = photocraft_engine::meme_cmds::COMMAND;

/// Whether the hosted dialog with `key` is this one.
pub(crate) fn owns(key: &str) -> bool {
    key == COMMAND
}

/// Open the dialog on the active document: empty captions, white text with a black outline, in
/// capitals.
pub fn open(app: &mut PhotocraftApp) -> Option<DialogId> {
    app.session.active()?;
    Some(params::open_param(app, COMMAND, DialogFields::new(), Value::Null, |fields: &mut DialogFields| {
        let rows = vec![
            Param::new("top", tl!("Top text:"), ParamKind::text(String::new()).multiline(2)),
            Param::new("bottom", tl!("Bottom text:"), ParamKind::text(String::new()).multiline(2)),
            Param::new("font", tl!("Font:"), ParamKind::text(photocraft_text::fonts::DEFAULT_FAMILY)),
            Param::new("color", tl!("Text color:"), ParamKind::color(Some([1.0, 1.0, 1.0]))),
            Param::new("strokeColor", tl!("Outline color:"), ParamKind::color(Some([0.0, 0.0, 0.0]))),
            Param::new("allCaps", tl!("All capitals"), ParamKind::bool(true)),
        ];
        ParamDialog::command(COMMAND, tl!("Meme Caption"), rows).values(Bind::bound(fields))
    }))
}

/// Runs the command with the dialog's values; a refusal (no caption typed) is shown as an alert.
pub(crate) fn run(app: &mut PhotocraftApp, _ctx: &egui::Context, result: ParamResult) {
    let outcome = app.run(COMMAND, Value::Object(command_params(&result.fields)));
    super::alerts::report(app, outcome);
}

fn command_params(fields: &DialogFields) -> Map<String, Value> {
    let mut p = Map::new();
    for key in ["top", "bottom", "font"] {
        if let Some(v) = fields.text(key) {
            p.insert(key.into(), json!(v));
        }
    }
    for key in ["color", "strokeColor"] {
        if let Some([r, g, b]) = fields.color(key) {
            p.insert(key.into(), json!([r, g, b, 1.0]));
        }
    }
    if let Some(caps) = fields.bool("allCaps") {
        p.insert("allCaps".into(), json!(caps));
    }
    p
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::PhotocraftApp;
    use crate::new_layer_ui::testing::set;

    /// OK with typed captions adds the caption layers; the dialog needs an open document.
    #[test]
    fn ok_adds_the_captions() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), crate::Services::default());
        assert!(super::open(&mut app).is_none(), "no dialog without a document");
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        let before = app.session.active().unwrap().doc.layers.len();
        let ctx = app.ctx().clone();
        let id = super::open(&mut app).unwrap();
        set(&mut app, id, "top", json!("top text")).unwrap();
        set(&mut app, id, "bottom", json!("bottom text")).unwrap();
        crate::dialogs::confirm(&mut app, &ctx, id).unwrap();
        assert!(app.session.active().unwrap().doc.layers.len() > before);
    }
}
