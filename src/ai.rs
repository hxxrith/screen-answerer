use crate::model::{
    Answer, ChatMessage, ChatRequest, ChatResponse, Question,
};
use crate::model::AiSettings;
use futures::stream::{self, StreamExt};
use serde_json::Value;
use std::time::Instant;

pub struct AiClient {
    cfg: AiSettings,
    http: reqwest::Client,
}

impl AiClient {
    pub fn new(cfg: AiSettings) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(cfg.timeout_secs))
            .build()?;
        Ok(Self { cfg, http })
    }

    pub fn endpoint(&self) -> String {
        format!(
            "{}/chat/completions",
            self.cfg.base_url.trim_end_matches('/')
        )
    }

    fn system_prompt(&self, platform_label: &str) -> String {
        format!(
            "You answer quiz/exam questions shown on screen. Platform: {platform_label}. \
For each input question return ONLY a JSON object: {{\"answers\":[\"answer text\", ...]}}. \
For multiple choice, copy the exact option text(s); include every correct option when several apply. \
For matching questions return one string per category like 'A: exact option /// B: exact option'. \
For open-ended questions return one short direct answer with no explanation. \
Keep the array length equal to the number of input questions. No markdown, no extra keys."
        )
    }

    fn user_prompt(questions: &[Question]) -> String {
        let items: Vec<Value> = questions
            .iter()
            .map(|q| {
                serde_json::json!({
                    "id": q.id,
                    "question": q.text,
                    "options": q.options,
                    "type": format!("{:?}", q.kind).to_ascii_lowercase(),
                })
            })
            .collect();
        format!(
            "Questions:\n{}",
            serde_json::to_string_pretty(&Value::Array(items)).unwrap_or_default()
        )
    }

    pub async fn answer_batch(
        &self,
        questions: &[Question],
        platform_label: &str,
    ) -> anyhow::Result<Vec<Answer>> {
        if questions.is_empty() {
            return Ok(Vec::new());
        }
        let started = Instant::now();
        let req = ChatRequest {
            model: self.cfg.model.clone(),
            messages: vec![
                ChatMessage { role: "system".into(), content: self.system_prompt(platform_label) },
                ChatMessage { role: "user".into(), content: Self::user_prompt(questions) },
            ],
            temperature: self.cfg.temperature,
            max_tokens: self.cfg.max_tokens,
        };

        let resp = self
            .http
            .post(self.endpoint())
            .header("Authorization", format!("Bearer {}", self.cfg.api_key))
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("AI endpoint returned {status}: {}", body.chars().take(300).collect::<String>());
        }

        let parsed: ChatResponse = resp.json().await?;
        let raw = parsed
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();

        let texts = Self::parse_answers(&raw, questions.len());
        let elapsed = started.elapsed().as_millis() as u64;
        Ok(questions
            .iter()
            .zip(texts)
            .map(|(q, text)| Answer {
                question_id: q.id.clone(),
                text,
                elapsed_ms: elapsed,
            })
            .collect())
    }

    /// Answers many independent batches concurrently, bounded by `concurrency`.
    pub async fn answer_batches_concurrently(
        &self,
        batches: Vec<(Vec<Question>, String)>,
    ) -> Vec<anyhow::Result<Vec<Answer>>> {
        let limit = self.cfg.concurrency.max(1);
        stream::iter(batches)
            .map(|(qs, label)| {
                let this = &self;
                async move { this.answer_batch(&qs, &label).await }
            })
            .buffer_unordered(limit)
            .collect()
            .await
    }

    fn parse_answers(raw: &str, expected: usize) -> Vec<String> {
        let trimmed = raw.trim();
        let json_part = trimmed
            .strip_prefix("```json")
            .or_else(|| trimmed.strip_prefix("```"))
            .and_then(|s| s.strip_suffix("```"))
            .unwrap_or(trimmed)
            .trim();

        if let Ok(v) = serde_json::from_str::<Value>(json_part) {
            if let Some(arr) = v.get("answers").and_then(|a| a.as_array()) {
                return Self::coerce(arr, expected);
            }
            if let Some(arr) = v.as_array() {
                return Self::coerce(arr, expected);
            }
        }
        // Fallback: one non-empty line per question.
        let lines: Vec<String> = trimmed
            .lines()
            .map(|l| l.trim().trim_start_matches(|c: char| c == '-' || c.is_ascii_digit()).trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        Self::coerce(&lines.into_iter().map(Value::String).collect::<Vec<_>>(), expected)
    }

    fn coerce(arr: &[Value], expected: usize) -> Vec<String> {
        let mut out: Vec<String> = arr
            .iter()
            .map(|v| {
                v.as_str()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| v.to_string())
            })
            .collect();
        out.truncate(expected);
        while out.len() < expected {
            out.push("(no answer returned)".into());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_object_answers() {
        let v = AiClient::parse_answers("{\"answers\":[\"A\",\"B\"]}", 2);
        assert_eq!(v, vec!["A", "B"]);
    }

    #[test]
    fn parses_fenced_array() {
        let v = AiClient::parse_answers("```json\n[\"A\", \"B\"]\n```", 2);
        assert_eq!(v, vec!["A", "B"]);
    }

    #[test]
    fn pads_missing_answers() {
        let v = AiClient::parse_answers("[\"A\"]", 3);
        assert_eq!(v.len(), 3);
        assert_eq!(v[1], "(no answer returned)");
    }
}
