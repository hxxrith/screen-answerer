use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PlatformId {
    Netacad,
    Wayground,
    Googleform,
    #[default]
    Custom,
}

impl PlatformId {
    pub fn label(self) -> &'static str {
        match self {
            Self::Netacad => "NetAcad",
            Self::Wayground => "Wayground",
            Self::Googleform => "Google Forms",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    Inline,
    #[default]
    Edge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub text: String,
    pub options: Vec<String>,
    pub source: String,
    pub anchor: Option<String>,
    pub kind: QuestionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum QuestionKind {
    #[default]
    Choice,
    Open,
    Matching,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub question_id: String,
    pub text: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettings {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    pub concurrency: usize,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:20128/v1".into(),
            api_key: String::new(),
            model: "local-model".into(),
            temperature: 0.1,
            max_tokens: 1024,
            timeout_secs: 30,
            concurrency: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub platform: PlatformId,
    pub override_platform: Option<PlatformId>,
    pub placement: Option<Placement>,
    pub edge_side: String,
    pub edge_width: u32,
    pub auto_process: bool,
    pub max_questions: usize,
    pub ai: AiSettings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            platform: PlatformId::Custom,
            override_platform: None,
            placement: None,
            edge_side: "right".into(),
            edge_width: 360,
            auto_process: true,
            max_questions: 60,
            ai: AiSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: f32,
    pub max_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub choices: Vec<ChatChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChoice {
    pub message: ChatMessage,
}
