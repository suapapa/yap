use gpui_kit::{AssetSource, SharedString};
use std::borrow::Cow;

/// App assets: GPUI Kit icons plus the Yap brand mark.
pub struct YapAssets;

impl AssetSource for YapAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if path == "images/app-icon.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../packaging/macos/app-icon.svg"
            ))));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut items = gpui_kit::assets::Assets.list(path)?;
        if "images/app-icon.svg".starts_with(path) {
            let key: SharedString = "images/app-icon.svg".into();
            if !items.iter().any(|item| item == &key) {
                items.push(key);
            }
        }
        Ok(items)
    }
}
