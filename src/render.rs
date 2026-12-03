use crate::model::{Answer, Placement, PlatformId, Question};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AnswerCard {
    pub index: usize,
    pub question: String,
    pub answer: String,
    pub anchor: Option<String>,
    pub elapsed_ms: u64,
    pub placement: Placement,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenderPlan {
    pub platform: String,
    pub placement: Placement,
    pub edge_side: String,
    pub edge_width: u32,
    pub cards: Vec<AnswerCard>,
}

pub fn build_plan(
    platform: PlatformId,
    placement: Placement,
    edge_side: &str,
    edge_width: u32,
    questions: &[Question],
    answers: &[Answer],
) -> RenderPlan {
    let cards = questions
        .iter()
        .zip(answers.iter())
        .enumerate()
        .map(|(i, (q, a))| AnswerCard {
            index: i + 1,
            question: q.text.clone(),
            answer: a.text.clone(),
            anchor: q.anchor.clone(),
            elapsed_ms: a.elapsed_ms,
            placement,
        })
        .collect();
    RenderPlan {
        platform: platform.label().into(),
        placement,
        edge_side: edge_side.into(),
        edge_width,
        cards,
    }
}
