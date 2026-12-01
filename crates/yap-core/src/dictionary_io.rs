use crate::error::AppError;
use crate::storage::CorrectionRule;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionaryExport {
    pub version: u32,
    pub words: Vec<String>,
    pub correction_rules: Vec<CorrectionRuleExport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorrectionRuleExport {
    pub pattern: String,
    pub replacement: String,
    pub enabled: bool,
}

pub fn export_dictionary_json(
    words: &[String],
    rules: &[CorrectionRule],
) -> Result<String, AppError> {
    let payload = DictionaryExport {
        version: 1,
        words: words.to_vec(),
        correction_rules: rules
            .iter()
            .map(|r| CorrectionRuleExport {
                pattern: r.pattern.clone(),
                replacement: r.replacement.clone(),
                enabled: r.enabled,
            })
            .collect(),
    };
    Ok(serde_json::to_string_pretty(&payload)?)
}

pub fn parse_dictionary_import(
    raw: &str,
) -> Result<(Vec<String>, Vec<CorrectionRuleExport>), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    if trimmed.starts_with('{') {
        let parsed: DictionaryExport = serde_json::from_str(trimmed)?;
        return Ok((dedup_words(parsed.words), parsed.correction_rules));
    }
    if trimmed.starts_with('[') {
        let words: Vec<String> = serde_json::from_str(trimmed)?;
        return Ok((dedup_words(words), Vec::new()));
    }
    // Plain text / CSV: one word per line (or first CSV column)
    let mut words = Vec::new();
    for line in trimmed.lines() {
        let w = line.split(',').next().unwrap_or("").trim();
        if !w.is_empty() && !w.eq_ignore_ascii_case("word") {
            words.push(w.to_string());
        }
    }
    Ok((dedup_words(words), Vec::new()))
}

fn dedup_words(words: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for w in words {
        let t = w.trim();
        if !t.is_empty() && seen.insert(t.to_string()) {
            out.push(t.to_string());
        }
    }
    out
}

pub fn apply_correction_rules(text: &str, rules: &[CorrectionRule]) -> String {
    let mut result = text.to_string();
    for rule in rules.iter().filter(|r| r.enabled && !r.pattern.is_empty()) {
        result = result.replace(&rule.pattern, &rule.replacement);
    }
    result
}
