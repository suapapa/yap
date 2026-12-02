use gpui_kit::{AssetSource, SharedString};
use std::borrow::Cow;
use std::sync::LazyLock;

/// App assets: GPUI Kit icons plus the Yap brand mark.
pub struct YapAssets;

const APP_ICON_SVG: &str = include_str!("../../../packaging/macos/app-icon.svg");
const APP_ICON_BG_FILL: &str = "#EFEFF2";
const APP_ICON_MARK_FILL: &str = "#1D1D1F";
/// Matches the previous recording-dot `theme.danger` look on the capsule.
const APP_ICON_LISTENING_MARK: &str = "#E11D48";

/// Tray-style mark only (transparent background, black fill).
static APP_ICON_MARK_BYTES: LazyLock<Vec<u8>> =
    LazyLock::new(|| render_app_icon_mark(APP_ICON_MARK_FILL));

/// Listening mark (transparent background, danger red fill).
static APP_ICON_MARK_LISTENING_BYTES: LazyLock<Vec<u8>> =
    LazyLock::new(|| render_app_icon_mark(APP_ICON_LISTENING_MARK));

fn render_app_icon_mark(mark_fill: &str) -> Vec<u8> {
    APP_ICON_SVG
        .lines()
        // Drop the rounded plate so the mark reads like a menu-bar template icon.
        .filter(|line| !line.contains(APP_ICON_BG_FILL))
        .map(|line| line.replace(APP_ICON_MARK_FILL, mark_fill))
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

impl AssetSource for YapAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        match path {
            "images/app-icon.svg" => Ok(Some(Cow::Borrowed(APP_ICON_SVG.as_bytes()))),
            "images/app-icon-mark.svg" => Ok(Some(Cow::Borrowed(APP_ICON_MARK_BYTES.as_slice()))),
            "images/app-icon-mark-listening.svg" => Ok(Some(Cow::Borrowed(
                APP_ICON_MARK_LISTENING_BYTES.as_slice(),
            ))),
            _ => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut items = gpui_kit::assets::Assets.list(path)?;
        for key in [
            "images/app-icon.svg",
            "images/app-icon-mark.svg",
            "images/app-icon-mark-listening.svg",
        ] {
            if key.starts_with(path) {
                let key: SharedString = key.into();
                if !items.iter().any(|item| item == &key) {
                    items.push(key);
                }
            }
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_svgs_drop_background_and_keep_distinct_fills() {
        let idle = String::from_utf8(APP_ICON_MARK_BYTES.clone()).expect("utf8");
        let listening = String::from_utf8(APP_ICON_MARK_LISTENING_BYTES.clone()).expect("utf8");

        assert!(!idle.contains(APP_ICON_BG_FILL));
        assert!(!listening.contains(APP_ICON_BG_FILL));
        assert!(idle.contains(APP_ICON_MARK_FILL));
        assert!(!idle.contains(APP_ICON_LISTENING_MARK));
        assert!(listening.contains(APP_ICON_LISTENING_MARK));
        assert!(!listening.contains(APP_ICON_MARK_FILL));
    }
}
