//! Embedded official Material Terminal application icon (`app-icon.png`),
//! cached for GPUI rendering and applied to the native macOS Dock / Cmd+Tab switcher.

use gpui::{Image, ImageFormat};
use std::sync::{Arc, LazyLock};

/// 256×256 PNG derived from `icono-material-terminal.jpg`, compiled into the binary.
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

static CACHED_APP_ICON: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, APP_ICON_PNG.to_vec())));

/// Returns a cheap `Arc<Image>` handle to the official Material Terminal icon for GPUI `img()`.
pub fn app_icon_image() -> Arc<Image> {
    Arc::clone(&CACHED_APP_ICON)
}

/// Applies the official Material Terminal icon to the native OS application switcher / Dock.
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
