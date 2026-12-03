use crate::model::{Placement, PlatformId};
use once_cell::sync::Lazy;
use regex::Regex;

static HOST_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[a-z0-9.-]+$").expect("valid host regex"));

#[derive(Debug, Clone)]
pub struct PlatformRule {
    pub id: PlatformId,
    pub hosts: &'static [&'static str],
    pub default_placement: Placement,
    pub question_selectors: &'static [&'static str],
    pub option_selectors: &'static [&'static str],
    pub anchor_selectors: &'static [&'static str],
}

pub static RULES: &[PlatformRule] = &[
    PlatformRule {
        id: PlatformId::Netacad,
        hosts: &["netacad.com"],
        default_placement: Placement::Inline,
        question_selectors: &[
            "mcq-view .question__text",
            "mcq-view .mcq__body-inner",
            "object-matching-view .objectMatching__prompt",
        ],
        option_selectors: &[
            "mcq-view .mcq__item-label.js-item-label",
            "object-matching-view .objectMatching-option-item",
        ],
        anchor_selectors: &[
            "app-root page-view article-view block-view mcq-view",
            "app-root page-view article-view block-view object-matching-view",
        ],
    },
    PlatformRule {
        id: PlatformId::Wayground,
        hosts: &["wayground.com", "quizizz.com"],
        default_placement: Placement::Inline,
        question_selectors: &[
            ".question-text", ".question__text", "[data-testid*=question]",
            "[class*=questionText]", "[class*=question-text]", ".q-text",
        ],
        option_selectors: &[
            "[role=radio]", "[role=checkbox]", "label",
            "[class*=answer]", "[class*=option]", "[class*=choice]",
        ],
        anchor_selectors: &[".question", "[data-testid*=question]", "main"],
    },
    PlatformRule {
        id: PlatformId::Googleform,
        hosts: &["docs.google.com"],
        default_placement: Placement::Inline,
        question_selectors: &[
            ".Qr7ZDa", "[role=group]", "[data-question-id]",
        ],
        option_selectors: &[
            "[role=radio]", "[role=checkbox]", "label",
            "[class*=docssharedWizToggleLabeled]", "textarea", "input[type=text]",
        ],
        anchor_selectors: &[".Qr7ZDa", "[role=group]", "form"],
    },
    PlatformRule {
        id: PlatformId::Custom,
        hosts: &[],
        default_placement: Placement::Edge,
        question_selectors: &[
            "[role=heading]", "h1", "h2", "h3", "h4", "h5", "h6",
            "[class*=question]", "[class*=prompt]", "p", "li",
        ],
        option_selectors: &[
            "label", "[role=radio]", "[role=checkbox]", "li",
            "[class*=option]", "[class*=answer]", "[class*=choice]",
        ],
        anchor_selectors: &["body", "main", "article", "section"],
    },
];

pub fn detect(hostname: &str) -> PlatformId {
    let host = hostname.trim().to_ascii_lowercase();
    if !HOST_RE.is_match(&host) {
        return PlatformId::Custom;
    }
    for rule in RULES {
        for suffix in rule.hosts {
            if host == *suffix || host.ends_with(&format!(".{suffix}")) {
                return rule.id;
            }
        }
    }
    PlatformId::Custom
}

pub fn rule_for(id: PlatformId) -> &'static PlatformRule {
    RULES.iter().find(|r| r.id == id).unwrap_or(&RULES[3])
}

pub fn effective_placement(id: PlatformId, configured: Option<Placement>) -> Placement {
    configured.unwrap_or_else(|| rule_for(id).default_placement)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_hosts() {
        assert_eq!(detect("www.netacad.com"), PlatformId::Netacad);
        assert_eq!(detect("docs.google.com"), PlatformId::Googleform);
        assert_eq!(detect("quizizz.com"), PlatformId::Wayground);
        assert_eq!(detect("wayground.com"), PlatformId::Wayground);
        assert_eq!(detect("example.com"), PlatformId::Custom);
    }

    #[test]
    fn placement_defaults_by_platform() {
        assert_eq!(effective_placement(PlatformId::Netacad, None), Placement::Inline);
        assert_eq!(effective_placement(PlatformId::Custom, None), Placement::Edge);
        assert_eq!(effective_placement(PlatformId::Custom, Some(Placement::Inline)), Placement::Inline);
    }
}
