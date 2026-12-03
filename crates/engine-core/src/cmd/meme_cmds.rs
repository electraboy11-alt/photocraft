//! Type › Meme Caption…: captions in the classic meme style. A top and/or a bottom caption
//! becomes a centred paragraph type layer across the image, in capitals, light text with a dark
//! outline (a Stroke layer style), sized to the largest size that fits without breaking a word.
//! Both layers stay editable type, so the Type tool, Character panel and Layer Style dialog can
//! change them afterwards. The command records one history step.

use photocraft_color::{BlendMode, Color};
use photocraft_doc::effects::{Effect, FxCommon, FxPaint, StrokeFx, StrokePosition};
use photocraft_doc::text::TextShape;
use photocraft_doc::{Layer, LayerContent, TextLayer};
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::type_cmds::{layer_name, new_text_layer, refresh};
use crate::{EngineError, Result, Session};

/// The command id; also the key of its dialog in the desktop app.
pub const COMMAND: &str = "type.memeCaption";
/// The history step's name.
const LABEL: &str = "Meme Caption";
/// The tallest a caption's box may be, as a fraction of the image height.
const MAX_BOX_SHARE: f32 = 0.3;
/// The largest starting size, as a fraction of the image height.
const MAX_SIZE_SHARE: f32 = 0.13;
/// Smallest caption size tried, in pixels.
const MIN_SIZE_PX: f32 = 6.0;

fn bad(msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: COMMAND.into(), msg: msg.into() }
}

/// The Type menu's commands made for memes.
pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: COMMAND,
        label: LABEL,
        menu: &["Type"],
        shortcut: None,
        params: r##"{"top":str?,"bottom":str? (at least one not empty),"font":str="Inter","color":"#rrggbb"="#ffffff","strokeColor":"#rrggbb"="#000000","allCaps":bool=true} → {layers:[id…], sizes:[pt…]}"##,
        enabled: crate::edit_cmds::layer_new_mode_enabled,
        journal: true,
        run: run_meme,
    }]
}

/// Where a caption sits on the image.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Top,
    Bottom,
}

fn run_meme(s: &mut Session, p: &Value) -> Result<Value> {
    crate::edit_cmds::layer_new_mode_enabled(s).map_err(bad)?;
    let text = |k: &str| -> Result<Option<String>> {
        match p.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(v)) => Ok(Some(v.trim().to_string()).filter(|v| !v.is_empty())),
            Some(_) => Err(bad(format!("{k} must be a string"))),
        }
    };
    let captions: Vec<(Edge, String)> = [(Edge::Top, text("top")?), (Edge::Bottom, text("bottom")?)].into_iter().filter_map(|(e, t)| Some((e, t?))).collect();
    if captions.is_empty() {
        return Err(bad("type a top or a bottom caption"));
    }
    let fill = colour_param(p, "color", Color::WHITE)?;
    let outline = colour_param(p, "strokeColor", Color::BLACK)?;
    let caps = match p.get("allCaps") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad("allCaps must be true or false")),
    };
    let font = match p.get("font") {
        None | Some(Value::Null) => photocraft_text::fonts::DEFAULT_FAMILY.to_string(),
        Some(Value::String(f)) if !f.trim().is_empty() => f.trim().to_string(),
        Some(_) => return Err(bad("font must be a family name")),
    };
    let st = s.active().ok_or_else(|| bad("no document open"))?;
    let (w, h, dpi) = (st.doc.size.width as f32, st.doc.size.height as f32, st.doc.resolution_dpi);
    let px_per_pt = if dpi.is_finite() && dpi > 0.0 { dpi / 72.0 } else { 1.0 };
    let margin = (w.min(h) * 0.03).round().max(2.0);
    let box_w = (w - 2.0 * margin).max(1.0);
    let box_h = (h * MAX_BOX_SHARE).max(1.0);

    let mut layers: Vec<(String, TextLayer, f32)> = Vec::new();
    for (edge, caption) in captions {
        let base = json!({
            "text": caption,
            "box": [margin, margin, box_w, box_h],
            "font": font,
            "weight": 900,
            "color": [fill.c[0], fill.c[1], fill.c[2], fill.alpha],
            "caps": if caps { "all" } else { "normal" },
            "align": "center",
        });
        let mut t = new_text_layer(s, &base, COMMAND)?;
        let size_px = fit(&mut t, dpi, px_per_pt, h);
        // Shrink the box to the text it holds, so a bottom caption sits on the bottom edge.
        let used = text_height(&t, dpi).map_or(box_h, |b| (b.ceil() + 2.0).min(box_h));
        if let TextShape::Box { height, .. } = &mut t.shape {
            *height = used;
        }
        let y = if edge == Edge::Top { margin } else { (h - margin - used).max(0.0) };
        t.transform.m[5] = f64::from(y);
        layers.push((layer_name(&caption), t, size_px / px_per_pt));
    }

    let ids = s.edit(LABEL, |doc, active| {
        let mut ids = Vec::new();
        for (name, mut t, size_pt) in layers {
            refresh(doc, &mut t);
            let size_px = size_pt * px_per_pt;
            let mut layer = Layer::new(name, LayerContent::Text(t));
            layer.effects.enabled = true;
            layer.effects.items.push(Effect::Stroke(StrokeFx {
                common: FxCommon::new(BlendMode::Normal, 1.0),
                size: (size_px / 14.0).round().max(1.0),
                position: StrokePosition::Outside,
                paint: FxPaint::Color(outline),
                overprint: false,
            }));
            let id = crate::layer_place::insert_new(doc, *active, layer, crate::layer_place::Place::AutoEditable);
            *active = Some(id);
            ids.push(id);
        }
        Ok(ids)
    })?;
    let sizes: Vec<f32> = ids
        .iter()
        .filter_map(|id| match s.active().and_then(|d| d.doc.layer(*id)).map(|l| &l.content) {
            Some(LayerContent::Text(t)) => t.runs.first().map(|r| r.style.size_pt),
            _ => None,
        })
        .collect();
    Ok(json!({ "layers": ids.iter().map(|id| id.0).collect::<Vec<_>>(), "sizes": sizes }))
}

fn colour_param(p: &Value, k: &str, default: Color) -> Result<Color> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => crate::type_cmds::parse_color(v).ok_or_else(|| bad(format!("{k} must be \"#rrggbb\""))),
    }
}

/// Sets `t`'s size to the largest that fits its box, starting from a share of the image height
/// `h` and stepping down; returns the size in pixels.
fn fit(t: &mut TextLayer, dpi: f32, px_per_pt: f32, h: f32) -> f32 {
    let mut size_px = (h * MAX_SIZE_SHARE).max(MIN_SIZE_PX);
    let mut eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
    loop {
        set_size(t, size_px / px_per_pt);
        let layout = eng.layout(t, dpi);
        if size_px <= MIN_SIZE_PX || fits(&layout, &t.text) {
            return size_px;
        }
        size_px = (size_px * 0.92).max(MIN_SIZE_PX);
    }
}

fn set_size(t: &mut TextLayer, size_pt: f32) {
    for r in &mut t.runs {
        r.style.size_pt = size_pt;
    }
    t.sync_summary();
}

/// Whether the laid-out text is all in its box and every line breaks between words.
fn fits(layout: &photocraft_text::layout::TextLayout, text: &str) -> bool {
    if layout.overflows(text) {
        return false;
    }
    layout.lines.iter().all(|line| {
        let end = line.range.end;
        if end >= text.len() {
            return true;
        }
        let after = text.get(end..).and_then(|t| t.chars().next());
        let before = text.get(..end).and_then(|t| t.chars().next_back());
        after.is_none_or(char::is_whitespace) || before.is_none_or(char::is_whitespace)
    })
}

/// The height the laid-out text takes from the top of its box, in pixels.
fn text_height(t: &TextLayer, dpi: f32) -> Option<f32> {
    let mut eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
    eng.layout(t, dpi).bounds().map(|b| b[3]).filter(|v| v.is_finite() && *v > 0.0)
}

#[cfg(test)]
mod tests {
    use photocraft_doc::LayerContent;
    use photocraft_doc::effects::Effect;
    use photocraft_doc::text::TextShape;
    use serde_json::json;

    use crate::Session;

    fn session(w: u32, h: u32) -> Session {
        let mut s = crate::session();
        s.execute("file.new", json!({"width": w, "height": h})).unwrap();
        s
    }

    /// Each caption's box: [x, y, width, height] in document pixels.
    fn boxes(s: &Session, ids: &[u64]) -> Vec<[f32; 4]> {
        let doc = &s.active().unwrap().doc;
        ids.iter()
            .map(|id| match &doc.layer(photocraft_doc::LayerId(*id)).unwrap().content {
                LayerContent::Text(t) => match t.shape {
                    TextShape::Box { width, height, .. } => [t.transform.m[4] as f32, t.transform.m[5] as f32, width, height],
                    _ => panic!("caption is not paragraph text"),
                },
                _ => panic!("caption is not a type layer"),
            })
            .collect()
    }

    fn ids(r: &serde_json::Value) -> Vec<u64> {
        r["layers"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect()
    }

    /// Top and bottom captions sit inside the image, the top one above the bottom one, each
    /// outlined, and one Undo takes both away.
    #[test]
    fn captions_land_at_the_edges_in_one_step() {
        let mut s = session(600, 400);
        let before = s.active().unwrap().doc.layers.len();
        let r = s.execute(super::COMMAND, json!({"top": "when the code compiles", "bottom": "first try"})).unwrap();
        let ids = ids(&r);
        assert_eq!(ids.len(), 2);
        let b = boxes(&s, &ids);
        for &[x, y, w, h] in &b {
            assert!(x >= 0.0 && y >= 0.0 && x + w <= 600.0 && y + h <= 400.0, "caption box inside the image");
        }
        assert!(b[0][1] + b[0][3] <= b[1][1], "top caption above the bottom one");
        assert!(b[1][1] + b[1][3] > 300.0, "bottom caption near the bottom edge");
        let doc = &s.active().unwrap().doc;
        for id in &ids {
            let l = doc.layer(photocraft_doc::LayerId(*id)).unwrap();
            assert!(l.effects.items.iter().any(|e| matches!(e, Effect::Stroke(_))), "caption has an outline");
        }
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.active().unwrap().doc.layers.len(), before, "one Undo removes both captions");
    }

    /// A long caption gets a smaller size than a short one, so it still fits.
    #[test]
    fn longer_captions_shrink_to_fit() {
        let mut s = session(500, 500);
        let short = s.execute(super::COMMAND, json!({"top": "yes"})).unwrap();
        let long =
            s.execute(super::COMMAND, json!({"top": "this caption is much much longer than the other one and has to wrap onto several lines to fit"})).unwrap();
        let size = |r: &serde_json::Value| r["sizes"][0].as_f64().unwrap();
        assert!(size(&long) < size(&short));
    }

    /// Nothing to write is refused, and no layer or history step is made.
    #[test]
    fn empty_captions_are_refused() {
        let mut s = session(200, 200);
        let before = s.active().unwrap().doc.layers.len();
        assert!(s.execute(super::COMMAND, json!({"top": "  ", "bottom": ""})).is_err());
        assert!(s.execute(super::COMMAND, json!({})).is_err());
        assert_eq!(s.active().unwrap().doc.layers.len(), before);
    }
}
