use crate::model::PlatformId;
use crate::render::RenderPlan;
use std::path::PathBuf;

pub fn output_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("screen-answerer")
        .join("overlay")
}

/// Writes a self-contained HTML dock showing every answer at the screen edge.
/// This file can be opened directly or loaded by any browser/webview overlay.
pub fn write_edge_html(plan: &RenderPlan) -> anyhow::Result<PathBuf> {
    let dir = output_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("answers.html");
    let mut html = String::new();
    html.push_str("<!doctype html><html><head><meta charset=\"utf-8\">");
    html.push_str("<title>Screen Answerer</title><style>");
    html.push_str("*{box-sizing:border-box}body{margin:0;font:13px system-ui;background:#0f141c;color:#e8edf5}");
    html.push_str(&format!("#dock{{position:fixed;top:12px;{}:12px;width:{}px;max-height:calc(100vh - 24px);overflow:auto;background:#161d29;border:1px solid #35435a;border-radius:10px;z-index:2147483646}}", plan.edge_side, plan.edge_width));
    html.push_str(".h{padding:10px 12px;background:#1d2635;border-bottom:1px solid #35435a;font-weight:600;position:sticky;top:0}");
    html.push_str(".c{margin:10px 12px;padding:9px 10px;background:#222c3c;border:1px solid #35435a;border-radius:7px}");
    html.push_str(".q{color:#9fb3cf;font-size:12px;margin-bottom:6px}.a{color:#7ee2a8;font-weight:600;white-space:pre-wrap}");
    html.push_str("button{margin-left:8px;background:transparent;color:#9fb3cf;border:none;cursor:pointer}");
    html.push_str("</style></head><body><div id=\"dock\"><div class=\"h\">AI answers · ");
    html.push_str(&escape(&plan.platform));
    html.push_str(format!("<span id=\"n\">{} questions</span><button onclick=\"document.body.style.display='none'\">✕</button></div>", plan.cards.len()).as_str());
    for card in &plan.cards {
        html.push_str("<div class=\"c\"><div class=\"q\">");
        html.push_str(&escape(&format!("{}. {}", card.index, truncate(&card.question, 160))));
        html.push_str("</div><div class=\"a\">");
        html.push_str(&escape(&card.answer));
        html.push_str("</div></div>");
    }
    html.push_str("</div></body></html>");
    std::fs::write(&path, html)?;
    Ok(path)
}

/// Inline placement directives: a JSON list of anchors and answer text.
/// A thin host-side renderer can consume this to insert cards next to questions.
pub fn inline_directives(plan: &RenderPlan) -> String {
    let items: Vec<serde_json::Value> = plan
        .cards
        .iter()
        .map(|c| {
            serde_json::json!({
                "anchor": c.anchor,
                "question": c.question,
                "answer": c.answer,
                "placement": "inline",
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::Value::Array(items)).unwrap_or_default()
}

pub fn placement_label(platform: PlatformId, plan: &RenderPlan) -> String {
    format!("{} / {:?}", platform.label(), plan.placement)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    format!("{}…", s.chars().take(n).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Answer, Placement, Question};

    fn sample() -> RenderPlan {
        crate::render::build_plan(
            PlatformId::Custom,
            Placement::Edge,
            "right",
            360,
            &[Question {
                id: "q1".into(),
                text: "Which layer routes?".into(),
                options: vec!["Network".into()],
                source: "https://example.com".into(),
                anchor: Some("h2".into()),
                kind: crate::model::QuestionKind::Choice,
            }],
            &[Answer { question_id: "q1".into(), text: "Network".into(), elapsed_ms: 12 }],
        )
    }

    #[test]
    fn inline_directives_are_valid_json() {
        let v: serde_json::Value = serde_json::from_str(&inline_directives(&sample())).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 1);
    }
}
