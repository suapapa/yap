use std::collections::BTreeMap;

pub fn append_language_variant_prompt(
    prompt: &mut String,
    variants: &BTreeMap<String, String>,
    target_lang: Option<&str>,
) {
    if variants.is_empty() {
        return;
    }
    let mut lines = Vec::new();
    for (lang, variant) in variants {
        let v = variant.trim();
        if v.is_empty() {
            continue;
        }
        if let Some(target) = target_lang {
            if !target.eq_ignore_ascii_case(lang)
                && !target
                    .to_ascii_lowercase()
                    .starts_with(&lang.to_ascii_lowercase())
            {
                continue;
            }
        }
        lines.push(format!("- For {lang}, use {v}."));
    }
    if !lines.is_empty() {
        prompt.push_str("\nLanguage variant preferences:\n");
        prompt.push_str(&lines.join("\n"));
    }
}
