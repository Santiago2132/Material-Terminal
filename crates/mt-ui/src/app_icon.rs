//! Embedded official Material Terminal application icons with macOS-standard continuous
//! squircle rounding (`app-icon.png` for OS Dock/Taskbar with Apple HIG padding, and
//! `app-icon-ui.png` full-bleed squircle for the in-app sidebar across macOS, Linux, and Windows).

use gpui::{Image, ImageFormat};
use std::sync::{Arc, LazyLock};

/// 512×512 RGBA squircle PNG with Apple HIG padding + soft shadow for OS Dock / Taskbar.
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

/// 128×128 RGBA full-bleed squircle PNG with transparent rounded corners for in-app UI chrome.
pub const APP_ICON_UI_PNG: &[u8] = include_bytes!("../assets/app-icon-ui.png");

static CACHED_APP_ICON_UI: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        APP_ICON_UI_PNG.to_vec(),
    ))
});

/// Returns a cheap `Arc<Image>` handle to the squircle-rounded icon for GPUI `img()`.
pub fn app_icon_image() -> Arc<Image> {
    Arc::clone(&CACHED_APP_ICON_UI)
}

/// Applies the squircle-rounded Material Terminal icon to the native macOS Dock / Cmd+Tab switcher.
#[cfg(target_os = "macos")]
pub fn apply_native_app_icon() {
    use objc2::AnyThread;
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::{MainThreadMarker, NSData};

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(APP_ICON_PNG);
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        let app = NSApplication::sharedApplication(mtm);
        unsafe {
            app.setApplicationIconImage(Some(&image));
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply_native_app_icon() {}
