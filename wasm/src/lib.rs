use js_sys::Promise;
use serde_wasm_bindgen::from_value;
use wasm_bindgen::prelude::*;


use screen_answerer::model::{AiSettings, Answer, Config, Placement, Question};
use screen_answerer::render;
use screen_answerer::scrape::PageSnapshot;
use screen_answerer::scrape::{DomScraper, Scraper};

#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
}

/// Extract questions from a JS snapshot object using the Rust core.
#[wasm_bindgen]
pub async fn extract(snapshot: JsValue) -> Result<JsValue, JsValue> {
    let snap: PageSnapshot = from_value(snapshot).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let cfg = Config::default();
    let scraper = DomScraper::new(cfg);
    let questions = scraper
        .scrape(&snap)
        .await
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_wasm_bindgen::to_value(&questions).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Ask the OpenAI-compatible endpoint via browser fetch (no Rust HTTP stack in wasm).
#[wasm_bindgen]
pub async fn ask(
    questions_js: JsValue,
    settings_js: JsValue,
    platform_label: String,
) -> Result<JsValue, JsValue> {
    let questions: Vec<Question> = from_value(questions_js).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let ai: AiSettings = from_value(settings_js).map_err(|e| JsValue::from_str(&e.to_string()))?;

    let items: Vec<serde_json::Value> = questions
        .iter()
        .map(|q| serde_json::json!({
            "id": q.id,
            "question": q.text,
            "options": q.options,
            "type": format!("{:?}", q.kind).to_ascii_lowercase(),
        }))
        .collect();

    let system = format!(
        "You answer quiz/exam questions. Platform: {platform_label}. \
Return ONLY JSON: {{\"answers\":[\"text\", ...]}} with one entry per question in order. \
Multiple choice: copy exact option text(s), include all correct ones. \
Matching: 'A: option /// B: option'. Open-ended: one short direct answer. No explanation."
    );
    let body = serde_json::json!({
        "model": ai.model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": serde_json::to_string_pretty(&serde_json::Value::Array(items)).unwrap_or_default()}
        ],
        "temperature": ai.temperature,
        "max_tokens": ai.max_tokens,
    });

    let endpoint = format!("{}/chat/completions", ai.base_url.trim_end_matches('/'));
    let response = fetch_post(&endpoint, &ai.api_key, &body.to_string()).await?;
    let text = extract_content(&response)?;
    let answers = parse_answers(&text, questions.len());
    serde_wasm_bindgen::to_value(&answers).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn fetch_post(url: &str, api_key: &str, body: &str) -> Promise {
    let window = web_sys_window();
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    let headers = web_sys::Headers::new().expect("Headers");
    headers.set("Content-Type", "application/json").ok();
    if !api_key.is_empty() {
        headers.set("Authorization", &format!("Bearer {api_key}")).ok();
    }
    init.set_headers(&headers);
    init.set_body(&JsValue::from_str(body));
    window.fetch_with_str_and_init(url, &init)
}

fn web_sys_window() -> web_sys::Window {
    // js-sys Reflect + globalThis approach; web_sys::Window via unchecked conversion.
    let global = js_sys::global();
    let w: web_sys::Window = global.unchecked_into();
    w
}

fn extract_content(js: &JsValue) -> Result<String, JsValue> {
    let obj: serde_json::Value = serde_wasm_bindgen::from_value(js.clone())
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    obj.get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| JsValue::from_str("no choices[0].message.content in response"))
}

fn parse_answers(raw: &str, expected: usize) -> Vec<Answer> {
    // Answers need ids; caller supplies via order — use index ids here.
    // The extension shim maps them back onto extracted question ids.
    let t = raw.trim();
    let json_part = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(t)
        .trim();
    let texts: Vec<String> = if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_part) {
        if let Some(a) = v.get("answers").and_then(|x| x.as_array()) {
            a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()
        } else if let Some(a) = v.as_array() {
            a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()
        } else {
            vec![]
        }
    } else {
        t.lines()
            .map(|l| l.trim().trim_start_matches(|c: char| c == '-' || c.is_ascii_digit()).trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    };
    (0..expected)
        .map(|i| Answer {
            question_id: format!("q{}", i + 1),
            text: texts.get(i).cloned().unwrap_or_else(|| "(no answer)".into()),
            elapsed_ms: 0,
        })
        .collect()
}

/// Build the answer plan JSON from questions + answers using Rust renderer.
#[wasm_bindgen]
pub fn plan(
    platform_id: String,
    placement: String,
    edge_side: String,
    edge_width: u32,
    questions_js: JsValue,
    answers_js: JsValue,
) -> Result<JsValue, JsValue> {
    use screen_answerer::model::PlatformId;
    let questions: Vec<Question> = from_value(questions_js).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let answers: Vec<Answer> = from_value(answers_js).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let pid = match platform_id.as_str() {
        "netacad" => PlatformId::Netacad,
        "wayground" => PlatformId::Wayground,
        "googleform" => PlatformId::Googleform,
        _ => PlatformId::Custom,
    };
    let place = if placement == "inline" { Placement::Inline } else { Placement::Edge };
    let p = render::build_plan(pid, place, &edge_side, edge_width, &questions, &answers);
    serde_wasm_bindgen::to_value(&p).map_err(|e| JsValue::from_str(&e.to_string()))
}
