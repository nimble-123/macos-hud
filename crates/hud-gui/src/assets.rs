//! Icons and fonts, compiled into the binary.

use std::borrow::Cow;

use gpui::{App, AssetSource, SharedString};

macro_rules! icons {
    ($($name:literal),+ $(,)?) => {
        &[$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )),+]
    };
}

const ICONS: &[(&str, &[u8])] = icons![
    "advisory",
    "ai",
    "caution",
    "check",
    "close",
    "folded",
    "log",
    "mark",
    "neutral",
    "ok",
    "overview",
    "search",
    "settings",
    "spinner",
    "unfolded",
    "updates",
    "warning",
    "workspaces",
];

/// The icons of the window; the binary hands them to the GPUI application.
#[derive(Debug, Clone, Copy, Default)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

/// Registers the typefaces; without them GPUI falls back to a system font.
pub(crate) fn load_fonts(cx: &App) {
    let fonts: [&'static [u8]; 5] = [
        include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
        include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf"),
        include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
        include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf"),
        include_bytes!("../assets/fonts/ChakraPetch-SemiBold.ttf"),
    ];
    if let Err(error) = cx
        .text_system()
        .add_fonts(fonts.map(Cow::Borrowed).to_vec())
    {
        tracing::warn!(%error, "could not load the fonts");
    }
}
