use crate::app_detector::ContextFamily;
use crate::config::{PersonalizationConfig, PolishStyle};
use yap_scenes::scenes::BUILTIN_SCENES;

pub fn resolve_scene_prompt(
    config: &PersonalizationConfig,
    family: ContextFamily,
    mapped_custom_scene_id: Option<&str>,
) -> String {
    let target_scene_id = mapped_custom_scene_id
        .or_else(|| {
            if config.context_adaptation_enabled {
                config
                    .family_assignments
                    .iter()
                    .find(|a| a.family == family)
                    .map(|a| a.scene_id.as_str())
            } else {
                None
            }
        })
        .unwrap_or(config.active_scene_id.as_str());

    if let Some(custom) = config
        .custom_scenes
        .iter()
        .find(|s| s.id == target_scene_id)
    {
        return custom.prompt_template.clone();
    }
    if let Some(builtin) = BUILTIN_SCENES.iter().find(|s| s.id == target_scene_id) {
        return builtin.prompt_template.to_string();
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
