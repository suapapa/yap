use async_channel::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowMainWindow,
    ToggleDictation,
    PasteLast,
    Quit,
}

pub struct TrayHandle {
    _tray: TrayIcon,
}

pub fn init_tray(tx: Sender<TrayAction>) -> anyhow::Result<TrayHandle> {
    let menu = Menu::new();
    let show_item = MenuItem::with_id("show", "Show Yap", true, None);
    let dictate_item = MenuItem::with_id("dictate", "Start / Stop Dictation", true, None);
    let paste_item = MenuItem::with_id("paste_last", "Paste Last Transcript", true, None);
    let quit_item = MenuItem::with_id("quit", "Quit Yap", true, None);

    menu.append(&show_item)?;
    menu.append(&dictate_item)?;
    menu.append(&paste_item)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&quit_item)?;

    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev: MenuEvent| {
        let action = match ev.id().0.as_str() {
            "show" => Some(TrayAction::ShowMainWindow),
            "dictate" => Some(TrayAction::ToggleDictation),
            "paste_last" => Some(TrayAction::PasteLast),
            "quit" => Some(TrayAction::Quit),
            _ => None,
        };
        if let Some(act) = action {
            let _ = tx.send_blocking(act);
        }
    })));

    let icon = build_template_mic_icon()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon_templated(icon)
        .with_tooltip("Yap — Local Voice Input")
        .build()?;

    Ok(TrayHandle { _tray: tray })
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
}
