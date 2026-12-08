use crate::app_detector::ContextFamily;
use crate::config::{PersonalizationConfig, PolishStyle};
use yap_scenes::scenes::{
    builtin_scene_prompt, system_scene_id_for_family, system_scene_prompt, BUILTIN_SCENES,
};

pub fn resolve_scene_prompt(
    config: &PersonalizationConfig,
    family: ContextFamily,
    mapped_custom_scene_id: Option<&str>,
) -> String {
    let target_scene_id = resolve_target_scene_id(config, family, mapped_custom_scene_id);
    prompt_for_scene_id(config, target_scene_id)
}

fn resolve_target_scene_id<'a>(
    config: &'a PersonalizationConfig,
    family: ContextFamily,
    mapped_custom_scene_id: Option<&'a str>,
) -> &'a str {
    if let Some(mapped) = mapped_custom_scene_id.filter(|id| !id.is_empty()) {
        return mapped;
    }

    if config.context_adaptation_enabled {
        return scene_id_for_context_family(config, family);
    }

    config.active_scene_id.as_str()
}

fn scene_id_for_context_family(config: &PersonalizationConfig, family: ContextFamily) -> &str {
    if let Some(assigned) = config
        .family_assignments
        .iter()
        .find(|a| a.family == family)
        .map(|a| a.scene_id.as_str())
        .filter(|id| !id.is_empty())
    {
        return assigned;
    }
    if let Some(system_id) = system_scene_id_for_family(family.as_str()) {
        return system_id;
    }
    config.active_scene_id.as_str()
}

/// Resolve the prompt template for a context family (explicit assignment → system → active scene).
pub fn prompt_for_context_family(config: &PersonalizationConfig, family: ContextFamily) -> String {
    prompt_for_scene_id(config, scene_id_for_context_family(config, family))
}

/// Resolve the prompt template for a scene id (custom → system → builtin fallback).
pub fn prompt_for_scene_id(config: &PersonalizationConfig, scene_id: &str) -> String {
    if let Some(custom) = config
        .custom_scenes
        .iter()
        .find(|s| s.id == scene_id)
        .map(|s| s.prompt_template.clone())
    {
        return custom;
    }
    if let Some(system) = system_scene_prompt(scene_id) {
        return system.to_string();
    }
    if let Some(builtin) = builtin_scene_prompt(scene_id) {
        return builtin.to_string();
    }
    BUILTIN_SCENES[0].prompt_template.to_string()
}

pub fn style_instruction(style: PolishStyle, custom_prompt: &str) -> String {
    match style {
        PolishStyle::Off => "Return the raw transcript with zero edits.".to_string(),
        PolishStyle::Minimal => {
            "Fix only obvious punctuation, capitalization, and filler words (um, uh). Preserve exact wording.".to_string()
        }
        PolishStyle::Clean => {
            "Clean up grammar, punctuation, and spoken disfluencies while keeping the speaker's natural voice and meaning.".to_string()
        }
        PolishStyle::Structured => {
            "Organize the transcript into clear paragraphs or concise bullet points when multiple ideas are spoken.".to_string()
        }
        PolishStyle::Professional => {
            "Polish into clear, concise, professional prose suitable for workplace communication.".to_string()
        }
        PolishStyle::Custom => {
            if custom_prompt.trim().is_empty() {
                "Clean up grammar and punctuation while preserving meaning.".to_string()
            } else {
                custom_prompt.trim().to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::FamilySceneAssignment;
    use yap_scenes::scenes::CustomScene;

    fn config_with_active(active: &str) -> PersonalizationConfig {
        PersonalizationConfig {
            active_scene_id: active.to_string(),
            ..PersonalizationConfig::default()
        }
    }

    #[test]
    fn adaptation_uses_system_family_preset() {
        let config = config_with_active("builtin_clean_dictation");
        let prompt = resolve_scene_prompt(&config, ContextFamily::Email, None);
        assert!(prompt.contains("Email system mode"));

        let chat = resolve_scene_prompt(&config, ContextFamily::WorkChat, None);
        assert!(chat.contains("Work chat system mode"));
    }

    #[test]
    fn general_family_falls_back_to_active_scene() {
        let config = config_with_active("builtin_meeting_notes");
        let prompt = resolve_scene_prompt(&config, ContextFamily::General, None);
        assert!(prompt.contains("meeting notes"));
    }

    #[test]
    fn adaptation_off_uses_active_scene() {
        let mut config = config_with_active("builtin_meeting_notes");
        config.context_adaptation_enabled = false;
        let prompt = resolve_scene_prompt(&config, ContextFamily::Email, None);
        assert!(prompt.contains("meeting notes"));
        assert!(!prompt.contains("Email system mode"));
    }

    #[test]
    fn explicit_family_assignment_beats_system_default() {
        let mut config = config_with_active("builtin_clean_dictation");
        config.family_assignments = vec![FamilySceneAssignment {
            family: ContextFamily::Email,
            scene_id: "builtin_professional_email".into(),
        }];
        let prompt = resolve_scene_prompt(&config, ContextFamily::Email, None);
        assert!(prompt.contains("professional email body"));
        assert!(!prompt.contains("Email system mode"));
    }

    #[test]
    fn app_mapping_beats_family_default() {
        let config = config_with_active("builtin_clean_dictation");
        let prompt =
            resolve_scene_prompt(&config, ContextFamily::Email, Some("builtin_support_reply"));
        assert!(prompt.contains("customer support reply"));
    }

    #[test]
    fn custom_scene_lookup_works_for_assigned_id() {
        let mut config = config_with_active("builtin_clean_dictation");
        config.custom_scenes = vec![CustomScene {
            id: "my_custom".into(),
            name: "Custom".into(),
            description: String::new(),
            prompt_template: "Custom voice rules.".into(),
            created_at: String::new(),
            updated_at: String::new(),
        }];
        config.family_assignments = vec![FamilySceneAssignment {
            family: ContextFamily::Document,
            scene_id: "my_custom".into(),
        }];
        let prompt = resolve_scene_prompt(&config, ContextFamily::Document, None);
        assert_eq!(prompt, "Custom voice rules.");
    }

    #[test]
    fn prompt_for_context_family_returns_system_prompt_even_when_adaptation_disabled() {
        let mut config = config_with_active("builtin_meeting_notes");
        config.context_adaptation_enabled = false;
        let prompt = prompt_for_context_family(&config, ContextFamily::WorkChat);
        assert!(prompt.contains("Work chat system mode"));
    }

    #[test]
    fn prompt_for_context_family_prefers_explicit_assignment_and_falls_back_for_general() {
        let mut config = config_with_active("builtin_meeting_notes");
        config.family_assignments = vec![FamilySceneAssignment {
            family: ContextFamily::Email,
            scene_id: "builtin_professional_email".into(),
        }];
        let email_prompt = prompt_for_context_family(&config, ContextFamily::Email);
        assert!(email_prompt.contains("professional email body"));

        let general_prompt = prompt_for_context_family(&config, ContextFamily::General);
        assert!(general_prompt.contains("meeting notes"));
    }
}
