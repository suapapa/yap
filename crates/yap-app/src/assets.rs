use gpui_kit::{AssetSource, SharedString};
use std::borrow::Cow;
use std::sync::LazyLock;

/// App assets: GPUI Kit icons plus the Yap brand mark.
pub struct YapAssets;

const APP_ICON_SVG: &str = include_str!("../../../packaging/macos/app-icon.svg");
/// Matches the previous recording-dot `theme.danger` look on the capsule.
const APP_ICON_LISTENING_MARK: &str = "#E11D48";

static APP_ICON_LISTENING_SVG: LazyLock<Vec<u8>> = LazyLock::new(|| {
    APP_ICON_SVG
        .replace("#1D1D1F", APP_ICON_LISTENING_MARK)
        .into_bytes()
});

impl AssetSource for YapAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        match path {
            "images/app-icon.svg" => Ok(Some(Cow::Borrowed(APP_ICON_SVG.as_bytes()))),
            "images/app-icon-listening.svg" => {
                Ok(Some(Cow::Borrowed(APP_ICON_LISTENING_SVG.as_slice())))
            }
            _ => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut items = gpui_kit::assets::Assets.list(path)?;
        for key in ["images/app-icon.svg", "images/app-icon-listening.svg"] {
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
