use crate::model::{Question, QuestionKind};
use crate::platform::{effective_placement, rule_for};
use crate::Config;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSnapshot {
    pub url: String,
    pub title: String,
    pub text: String,
    pub nodes: Vec<ScrapedNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapedNode {
    pub selector: String,
    pub text: String,
    pub visible: bool,
}

#[async_trait]
pub trait Scraper: Send + Sync {
    async fn scrape(&self, snapshot: &PageSnapshot) -> anyhow::Result<Vec<Question>>;
}

pub struct DomScraper {
    config: Config,
}

impl DomScraper {
    pub fn new(config: Config) -> Self {
        Self { config }
    }
}

#[async_trait]
impl Scraper for DomScraper {
    async fn scrape(&self, snapshot: &PageSnapshot) -> anyhow::Result<Vec<Question>> {
        let platform = self
            .config
            .override_platform
            .unwrap_or_else(|| crate::platform::detect(&host_of(&snapshot.url)));
        let rule = rule_for(platform);
        let max = self.config.max_questions;

        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for node in &snapshot.nodes {
            if out.len() >= max {
                break;
            }
            if !node.visible || node.text.trim().is_empty() {
                continue;
            }
            let text = normalize(&node.text);
            if text.len() < 12 || text.len() > 600 || !seen.insert(text.clone()) {
                continue;
            }
            if !looks_like_question(&text) {
                continue;
            }

            let mut options = Vec::new();
            for cand in &snapshot.nodes {
                if !cand.visible || cand.text == node.text {
                    continue;
                }
                let t = normalize(&cand.text);
                if t.is_empty() || t.len() > 300 || options.contains(&t) {
                    continue;
                }
                if rule.option_selectors.iter().any(|s| cand.selector.contains(s)) {
                    options.push(t);
                }
            }

            let kind = if text.to_ascii_lowercase().contains("matching question") {
                QuestionKind::Matching
            } else if options.is_empty() {
                QuestionKind::Open
            } else {
                QuestionKind::Choice
            };

            out.push(Question {
                id: format!("q{}", out.len() + 1),
                text,
                options,
                source: snapshot.url.clone(),
                anchor: Some(node.selector.clone()),
                kind,
            });
        }

        // Cover questions present only in page text.
        if out.len() < max {
            for line in snapshot.text.lines() {
                if out.len() >= max {
                    break;
                }
                let t = normalize(line);
                if t.len() < 12 || t.len() > 600 || !seen.insert(t.clone()) {
                    continue;
                }
                if !looks_like_question(&t) {
                    continue;
                }
                out.push(Question {
                    id: format!("q{}", out.len() + 1),
                    text: t,
                    options: Vec::new(),
                    source: snapshot.url.clone(),
                    anchor: None,
                    kind: QuestionKind::Open,
                });
            }
        }
        Ok(out)
    }
}

fn host_of(url: &str) -> String {
    url.split("//")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_string()
}

fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn looks_like_question(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    t.contains('?')
        || l.contains("select ")
        || l.contains("choose ")
        || l.contains("which ")
        || l.contains("what ")
        || l.contains("matching question")
        || l.contains("true or false")
        || l.ends_with(':')
}

pub fn placement_for(config: &Config, platform: crate::model::PlatformId) -> crate::model::Placement {
    effective_placement(platform, config.placement)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_extraction() {
        assert_eq!(host_of("https://www.netacad.com/path?q=1"), "www.netacad.com");
    }

    #[test]
    fn question_detection() {
        assert!(looks_like_question("Which layer is responsible for routing?"));
        assert!(looks_like_question("Select all that apply:"));
        assert!(!looks_like_question("Welcome to the course"));
    }
}
