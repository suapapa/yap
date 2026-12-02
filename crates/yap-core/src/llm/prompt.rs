use super::{AskRequest, PolishRequest};
use crate::language_variants::append_language_variant_prompt;
use crate::personalization::{resolve_scene_prompt, style_instruction};
use crate::voice_intent::VoiceIntentKind;

pub fn build_polish_prompts(req: &PolishRequest) -> (String, String) {
    let mut sys = String::from(
        "You are a precise voice-to-text writing assistant. Return ONLY the final text with no preamble, no quotes, and no explanations.\n",
    );

    let scene_prompt = resolve_scene_prompt(
        &req.personalization,
        req.context.family,
        req.mapped_custom_scene_id.as_deref(),
    );
    let style_prompt = style_instruction(
        req.personalization.polish_style,
        &req.personalization.custom_prompt,
    );

    sys.push_str(&format!("\nWriting style: {style_prompt}\n"));
    sys.push_str(&format!("Scene instruction: {scene_prompt}\n"));
    sys.push_str(&format!(
        "Target app context: {} ({})\n",
        req.context.label,
        req.context.family.display_name()
    ));

    if !req.personalization.personal_style_prompt.trim().is_empty() {
        sys.push_str(&format!(
            "Personal instructions: {}\n",
            req.personalization.personal_style_prompt.trim()
        ));
    }

    if !req.dictionary.is_empty() {
        let terms: Vec<&str> = req
            .dictionary
            .iter()
            .take(120)
            .map(String::as_str)
            .collect();
        sys.push_str(&format!(
            "Custom vocabulary (prefer exact spelling): {}\n",
            terms.join(", ")
        ));
    }

    let target = req.voice_intent.translation_target(&req.target_lang);
    if req.voice_intent.is_translation() {
        sys.push_str(&format!(
            "\nTranslate the content naturally into {target}. Preserve meaning and tone.\n"
        ));
    } else {
        // Keep transcript language even though system instructions are English.
        sys.push_str(
            "\nPreserve the user's language, including mixed languages. Do not translate unless explicitly asked.\n",
        );
    }

    append_language_variant_prompt(
        &mut sys,
        &req.personalization.language_variants,
        req.voice_intent.is_translation().then_some(target),
    );

    let user = match req.voice_intent.kind {
        VoiceIntentKind::EditSelection => {
            let sel = req.selected_text.as_deref().unwrap_or("");
            format!(
                "Selected text:\n\"\"\"\n{sel}\n\"\"\"\n\nSpoken instruction:\n{}",
                req.raw_text
            )
        }
        VoiceIntentKind::TranslateSelection => {
            let sel = req.selected_text.as_deref().unwrap_or("");
            if req.raw_text.trim().is_empty() {
                format!("Translate the following text into {target}:\n\"\"\"\n{sel}\n\"\"\"")
            } else {
                format!(
                    "Selected text:\n\"\"\"\n{sel}\n\"\"\"\n\nSpoken guidance:\n{}",
                    req.raw_text
                )
            }
        }
        _ => req.raw_text.clone(),
    };

    (sys, user)
}

pub fn build_ask_prompts(req: &AskRequest) -> (String, String) {
    let mut sys = String::from(
        "You are a concise, helpful voice Q&A assistant. Answer the user's question directly and clearly using Markdown when helpful.\n",
    );
    sys.push_str(
        "Answer in the user's language, including mixed languages. Do not translate unless explicitly asked.\n",
    );
    if !req.personalization.personal_style_prompt.trim().is_empty() {
        sys.push_str(&format!(
            "User preferences: {}\n",
            req.personalization.personal_style_prompt.trim()
        ));
    }

    let user = if let Some(sel) = req
        .selected_text
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        format!(
            "Selected context:\n\"\"\"\n{sel}\n\"\"\"\n\nQuestion:\n{}",
            req.question
        )
    } else {
        req.question.clone()
    };

    (sys, user)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_detector::{ContextFamily, ContextProfile};
    use crate::config::PersonalizationConfig;
    use crate::voice_intent::VoiceIntent;

    fn sample_polish(kind: VoiceIntentKind) -> PolishRequest {
        PolishRequest {
            raw_text: "안녕하세요".into(),
            context: ContextProfile {
                id: "com.apple.mail".into(),
                label: "Mail".into(),
                bundle_id: "com.apple.mail".into(),
                family: ContextFamily::Email,
            },
            dictionary: vec!["OpenTypeless".into(), "GPUI".into()],
            personalization: PersonalizationConfig::default(),
            mapped_custom_scene_id: None,
            target_lang: "en".into(),
            selected_text: None,
            voice_intent: VoiceIntent {
                kind,
                target_lang: Some("en".into()),
            },
        }
    }

    #[test]
    fn polish_prompt_includes_dictionary_and_translation() {
        let req = sample_polish(VoiceIntentKind::TranslateInsert);
        let (sys, user) = build_polish_prompts(&req);
        assert!(sys.contains("OpenTypeless, GPUI"));
        assert!(sys.contains("Translate the content naturally into en"));
        assert!(!sys.contains("Preserve the user's language"));
        assert_eq!(user, "안녕하세요");
    }

    #[test]
    fn polish_prompt_preserves_language_when_not_translating() {
        let req = sample_polish(VoiceIntentKind::DictateInsert);
        let (sys, _) = build_polish_prompts(&req);
        assert!(sys.contains("Preserve the user's language, including mixed languages"));
        assert!(!sys.contains("Translate the content naturally into"));
    }

    #[test]
    fn ask_prompt_answers_in_user_language() {
        let req = AskRequest {
            question: "이게 뭐야?".into(),
            selected_text: None,
            personalization: PersonalizationConfig::default(),
        };
        let (sys, user) = build_ask_prompts(&req);
        assert!(sys.contains("Answer in the user's language"));
        assert_eq!(user, "이게 뭐야?");
    }
}
