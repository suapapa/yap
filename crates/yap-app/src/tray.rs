use async_channel::Sender;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use yap_core::config::PersonalizationConfig;
use yap_scenes::i18n::I18n;
use yap_scenes::scenes::BUILTIN_SCENES;

const SCENE_MENU_ID_PREFIX: &str = "scene:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ShowMainWindow,
    ToggleDictation,
    PasteLast,
    SelectScene(String),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySceneEntry {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenuModel {
    pub show_label: String,
    pub dictate_label: String,
    pub paste_last_label: String,
    pub quit_label: String,
    pub scenes_submenu_label: String,
    pub tooltip: String,
    pub active_scene_id: String,
    pub scenes: Vec<TraySceneEntry>,
}

pub struct TrayHandle {
    tray: TrayIcon,
}

impl TrayHandle {
    /// Rebuild the tray menu / tooltip so labels match the current language and scene.
    pub fn refresh_menu(&self, model: &TrayMenuModel) {
        match build_menu(model) {
            Ok(menu) => self.tray.set_menu(Some(Box::new(menu))),
            Err(err) => tracing::warn!("failed to refresh tray menu: {err:#}"),
        }
        if let Err(err) = self.tray.set_tooltip(Some(&model.tooltip)) {
            tracing::warn!("failed to refresh tray tooltip: {err:#}");
        }
    }
}

pub fn init_tray(tx: Sender<TrayAction>, model: &TrayMenuModel) -> anyhow::Result<TrayHandle> {
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev: MenuEvent| {
        if let Some(act) = action_from_menu_id(ev.id().0.as_str()) {
            let _ = tx.send_blocking(act);
        }
    })));

    let menu = build_menu(model)?;
    let icon = build_template_mic_icon()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon_templated(icon)
        .with_tooltip(&model.tooltip)
        .build()?;

    Ok(TrayHandle { tray })
}

pub fn tray_menu_model(personalization: &PersonalizationConfig, i18n: &I18n) -> TrayMenuModel {
    TrayMenuModel {
        show_label: i18n.t("tray.show"),
        dictate_label: i18n.t("tray.dictate"),
        paste_last_label: i18n.t("tray.pasteLast"),
        quit_label: i18n.t("tray.quit"),
        scenes_submenu_label: i18n.t("tray.scenes"),
        tooltip: i18n.t("tray.tooltip"),
        active_scene_id: personalization.active_scene_id.clone(),
        scenes: collect_tray_scenes(personalization, i18n),
    }
}

fn collect_tray_scenes(
    personalization: &PersonalizationConfig,
    i18n: &I18n,
) -> Vec<TraySceneEntry> {
    let mut scenes: Vec<TraySceneEntry> = BUILTIN_SCENES
        .iter()
        .map(|sc| TraySceneEntry {
            id: sc.id.to_string(),
            label: i18n.t(sc.name_key),
        })
        .collect();
    scenes.extend(
        personalization
            .custom_scenes
            .iter()
            .map(|sc| TraySceneEntry {
                id: sc.id.clone(),
                label: if sc.name.trim().is_empty() {
                    sc.id.clone()
                } else {
                    sc.name.clone()
                },
            }),
    );
    scenes
}

fn build_menu(model: &TrayMenuModel) -> anyhow::Result<Menu> {
    let menu = Menu::new();
    let show_item = MenuItem::with_id("show", &model.show_label, true, None);
    let dictate_item = MenuItem::with_id("dictate", &model.dictate_label, true, None);
    let paste_item = MenuItem::with_id("paste_last", &model.paste_last_label, true, None);
    let quit_item = MenuItem::with_id("quit", &model.quit_label, true, None);

    let scene_items: Vec<CheckMenuItem> = model
        .scenes
        .iter()
        .map(|scene| {
            CheckMenuItem::with_id(
                format!("{SCENE_MENU_ID_PREFIX}{}", scene.id),
                &scene.label,
                true,
                scene.id == model.active_scene_id,
                None,
            )
        })
        .collect();
    let scene_refs: Vec<&dyn tray_icon::menu::IsMenuItem> = scene_items
        .iter()
        .map(|item| item as &dyn tray_icon::menu::IsMenuItem)
        .collect();
    let scenes_submenu = Submenu::with_items(&model.scenes_submenu_label, true, &scene_refs)?;

    menu.append(&show_item)?;
    menu.append(&dictate_item)?;
    menu.append(&paste_item)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&scenes_submenu)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&quit_item)?;

    Ok(menu)
}

fn action_from_menu_id(id: &str) -> Option<TrayAction> {
    match id {
        "show" => Some(TrayAction::ShowMainWindow),
        "dictate" => Some(TrayAction::ToggleDictation),
        "paste_last" => Some(TrayAction::PasteLast),
        "quit" => Some(TrayAction::Quit),
        other => other
            .strip_prefix(SCENE_MENU_ID_PREFIX)
            .filter(|scene_id| !scene_id.is_empty())
            .map(|scene_id| TrayAction::SelectScene(scene_id.to_string())),
    }
}

/// 36×44 (@2x Retina = 18×22pt) monochrome alpha mask rasterized directly from
/// `packaging/macos/app-icon.svg` (foreground YAP microphone mark, transparent background)
/// so the menu bar template icon matches the About icon and macOS `.icns` app icon.
const TRAY_ICON_WIDTH: u32 = 36;
const TRAY_ICON_HEIGHT: u32 = 44;
const TRAY_ICON_SCALE: f64 = 2.0;
const TRAY_ICON_ALPHA: &[u8] = include_bytes!("../../../packaging/macos/tray-icon-template.alpha");

fn build_template_mic_icon() -> anyhow::Result<Icon> {
    let expected = (TRAY_ICON_WIDTH * TRAY_ICON_HEIGHT) as usize;
    anyhow::ensure!(
        TRAY_ICON_ALPHA.len() == expected,
        "tray-icon-template.alpha size mismatch: expected {expected} bytes, got {}",
        TRAY_ICON_ALPHA.len()
    );

    let mut rgba = Vec::with_capacity(expected * 4);
    for &alpha in TRAY_ICON_ALPHA {
        rgba.extend_from_slice(&[0, 0, 0, alpha]);
    }

    Ok(Icon::from_rgba_with_scale(
        rgba,
        TRAY_ICON_WIDTH,
        TRAY_ICON_HEIGHT,
        TRAY_ICON_SCALE,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yap_scenes::i18n::{I18n, Language};
    use yap_scenes::scenes::CustomScene;

    #[test]
    fn template_mic_icon_matches_dimensions_and_builds() {
        assert_eq!(
            TRAY_ICON_ALPHA.len(),
            (TRAY_ICON_WIDTH * TRAY_ICON_HEIGHT) as usize
        );
        // Transparent corners so macOS menu bar template tinting only covers the YAP mic mark.
        assert_eq!(TRAY_ICON_ALPHA[0], 0);
        assert_eq!(TRAY_ICON_ALPHA[TRAY_ICON_ALPHA.len() - 1], 0);
        // Non-empty opaque mark pixels exist.
        assert!(TRAY_ICON_ALPHA.contains(&255));
        assert!(build_template_mic_icon().is_ok());
    }

    #[test]
    fn action_from_menu_id_parses_scene_selection() {
        assert_eq!(
            action_from_menu_id("scene:builtin_clean_dictation"),
            Some(TrayAction::SelectScene(
                "builtin_clean_dictation".to_string()
            ))
        );
        assert_eq!(action_from_menu_id("scene:"), None);
        assert_eq!(
            action_from_menu_id("show"),
            Some(TrayAction::ShowMainWindow)
        );
    }

    #[test]
    fn collect_tray_scenes_includes_builtin_and_custom() {
        let i18n = I18n::new(Language::En);
        let personalization = PersonalizationConfig {
            active_scene_id: "custom_1".to_string(),
            custom_scenes: vec![CustomScene {
                id: "custom_1".to_string(),
                name: "My Scene".to_string(),
                description: String::new(),
                prompt_template: "prompt".to_string(),
                created_at: String::new(),
                updated_at: String::new(),
            }],
            ..PersonalizationConfig::default()
        };
        let scenes = collect_tray_scenes(&personalization, &i18n);
        assert!(scenes.iter().any(|s| s.id == "builtin_clean_dictation"));
        assert!(scenes
            .iter()
            .any(|s| s.id == "custom_1" && s.label == "My Scene"));
        let model = tray_menu_model(&personalization, &i18n);
        assert_eq!(model.active_scene_id, "custom_1");
        assert_eq!(model.show_label, "Show Yap");
        assert_eq!(model.scenes_submenu_label, "Scenes");
        assert_eq!(model.scenes.len(), BUILTIN_SCENES.len() + 1);
    }

    #[test]
    fn tray_menu_model_uses_korean_labels() {
        let i18n = I18n::new(Language::Ko);
        let model = tray_menu_model(&PersonalizationConfig::default(), &i18n);
        assert_eq!(model.show_label, "Yap 열기");
        assert_eq!(model.dictate_label, "받아쓰기 시작 / 중지");
        assert_eq!(model.paste_last_label, "마지막 받아쓰기 붙여넣기");
        assert_eq!(model.quit_label, "Yap 종료");
        assert_eq!(model.scenes_submenu_label, "씬");
        assert!(!model.tooltip.is_empty());
    }
}
