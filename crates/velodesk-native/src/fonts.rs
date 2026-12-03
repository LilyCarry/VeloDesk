use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::path::Path;
use std::sync::Arc;
use tracing::{info, warn};

/// Load a system CJK font cleanly on Windows and Linux so Chinese UI renders
/// crisply without tofu boxes.
pub fn install_cjk_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &[
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\simsun.ttc",
        ]
    } else {
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/wqy-zenhei/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansSC-Regular.otf",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        ]
    };

    let mut loaded_path: Option<&str> = None;
    for path_str in candidates {
        let path = Path::new(path_str);
        if path.exists() {
            match std::fs::read(path) {
                Ok(bytes) if !bytes.is_empty() => {
                    let mut font_data = FontData::from_owned(bytes);
                    // TTC files on Windows/Linux place the regular face at index 0.
                    font_data.index = 0;
                    fonts
                        .font_data
                        .insert("cjk_system".to_owned(), Arc::new(font_data));

                    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
                        prop.insert(0, "cjk_system".to_owned());
                    }
                    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
                        // Keep default monospace for ASCII digits/code, fall back to CJK for Chinese text.
                        mono.push("cjk_system".to_owned());
                    }
                    loaded_path = Some(path_str);
                    break;
                }
                Ok(_) => {}
                Err(e) => {
                    warn!("failed reading font candidate {path_str}: {e}");
                }
            }
        }
    }

    if let Some(p) = loaded_path {
        info!("loaded CJK font from {p}");
    } else {
        warn!("no system CJK font found; Chinese glyphs may fall back to default font");
    }

    ctx.set_fonts(fonts);
}
