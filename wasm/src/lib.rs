use serde_wasm_bindgen::from_value;
use wasm_bindgen::prelude::*;


use screen_answerer::model::{Answer, Config, Placement, Question};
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
