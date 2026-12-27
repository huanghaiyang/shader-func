//! 界面主题：深色配色 + 中文字体注册 + 语法高亮色板。

use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke,
    TextStyle, Visuals, vec2,
};
use std::path::Path;
use std::sync::Arc;

// ── 界面配色 ───────────────────────────────────────────────────────────────
pub fn bg() -> Color32 {
    Color32::from_rgb(11, 13, 18)
}
pub fn surface() -> Color32 {
    Color32::from_rgb(17, 21, 29)
}
pub fn surface_alt() -> Color32 {
    Color32::from_rgb(23, 28, 39)
}
pub fn editor_bg() -> Color32 {
    Color32::from_rgb(8, 10, 15)
}
pub fn stage_bg() -> Color32 {
    Color32::from_rgb(7, 8, 12)
}
pub fn border() -> Color32 {
    Color32::from_rgb(33, 40, 55)
}
pub fn border_strong() -> Color32 {
    Color32::from_rgb(56, 68, 96)
}
pub fn fg() -> Color32 {
    Color32::from_rgb(229, 235, 246)
}
pub fn text_sub() -> Color32 {
    Color32::from_rgb(150, 163, 187)
}
pub fn text_muted() -> Color32 {
    Color32::from_rgb(100, 113, 137)
}
pub fn accent() -> Color32 {
    Color32::from_rgb(143, 127, 255)
}
pub fn accent_soft() -> Color32 {
    Color32::from_rgb(42, 36, 92)
}
pub fn accent_text() -> Color32 {
    Color32::from_rgb(190, 180, 255)
}
pub fn ink_on_accent() -> Color32 {
    Color32::from_rgb(18, 14, 44)
}
pub fn success() -> Color32 {
    Color32::from_rgb(61, 220, 151)
}
pub fn danger() -> Color32 {
    Color32::from_rgb(255, 107, 129)
}
pub fn danger_soft() -> Color32 {
    Color32::from_rgb(48, 20, 30)
}
pub fn danger_text() -> Color32 {
    Color32::from_rgb(255, 200, 210)
}

// ── 语法高亮色板 ───────────────────────────────────────────────────────────
pub fn syn_keyword() -> Color32 {
    Color32::from_rgb(199, 146, 234)
}
pub fn syn_builtin() -> Color32 {
    Color32::from_rgb(130, 170, 255)
}
pub fn syn_userfn() -> Color32 {
    Color32::from_rgb(255, 203, 107)
}
pub fn syn_number() -> Color32 {
    Color32::from_rgb(247, 140, 108)
}
pub fn syn_color() -> Color32 {
    Color32::from_rgb(158, 226, 125)
}
pub fn syn_uniform() -> Color32 {
    Color32::from_rgb(127, 219, 202)
}
pub fn syn_const() -> Color32 {
    Color32::from_rgb(255, 156, 172)
}
pub fn syn_comment() -> Color32 {
    Color32::from_rgb(104, 118, 146)
}
pub fn syn_operator() -> Color32 {
    Color32::from_rgb(137, 221, 255)
}
pub fn syn_punct() -> Color32 {
    Color32::from_rgb(146, 158, 178)
}
pub fn syn_ident() -> Color32 {
    fg()
}

// ── 字体 ───────────────────────────────────────────────────────────────────
pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold_family() -> FontFamily {
    FontFamily::Name(Arc::from("bold"))
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

pub fn text(value: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(value).font(font(size)).color(color)
}

pub fn bold(value: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(value).font(bold_font(size)).color(color)
}

/// 安装字体并应用整体样式（只在程序启动时调用一次）。
pub fn install(ctx: &Context) {
    install_fonts(ctx);
    apply(ctx);
}

fn apply(ctx: &Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut visuals = Visuals::dark();
    visuals.panel_fill = bg();
    visuals.window_fill = surface();
    visuals.extreme_bg_color = editor_bg();
    visuals.faint_bg_color = surface_alt();
    visuals.override_text_color = Some(fg());
    visuals.selection.bg_fill = Color32::from_rgb(62, 55, 132);
    visuals.selection.stroke = Stroke::new(1.0, accent());
    visuals.hyperlink_color = accent();
    visuals.widgets.noninteractive.bg_fill = surface();
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, fg());
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border());
    visuals.widgets.inactive.bg_fill = surface_alt();
    visuals.widgets.inactive.weak_bg_fill = surface_alt();
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border());
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, fg());
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(33, 41, 58);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(33, 41, 58);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, border_strong());
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.bg_fill = accent_soft();
    visuals.widgets.active.weak_bg_fill = accent_soft();
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.window_stroke = Stroke::new(1.0, border());
    ctx.set_visuals(visuals.clone());

    ctx.all_styles_mut(|style| {
        style.visuals = visuals.clone();
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(11.0, 5.0);
        style.spacing.interact_size = vec2(36.0, 28.0);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
        style.text_styles.insert(TextStyle::Body, font(13.5));
        style.text_styles.insert(TextStyle::Button, font(13.0));
        style.text_styles.insert(TextStyle::Small, font(11.5));
        style.text_styles.insert(TextStyle::Monospace, font(13.0));
        style.text_styles.insert(TextStyle::Heading, bold_font(20.0));
    });
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let regular_candidates: &[&str] = &[
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\Deng.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ];
    let bold_candidates: &[&str] = &[
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\msyhbd.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Bold.ttc",
    ];

    let regular = read_first(regular_candidates).or_else(|| read_first(bold_candidates));
    let bold = read_first(bold_candidates).or_else(|| regular.clone());

    let has_regular = if let Some(bytes) = regular {
        fonts
            .font_data
            .insert("cjk".to_string(), Arc::new(FontData::from_owned(bytes)));
        true
    } else {
        false
    };
    let has_bold = if let Some(bytes) = bold {
        fonts
            .font_data
            .insert("cjk_bold".to_string(), Arc::new(FontData::from_owned(bytes)));
        true
    } else {
        false
    };

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if has_regular {
        // CJK 字体放在最前：中英文都用同一种字体的字形，观感统一。
        let prop = fonts.families.entry(FontFamily::Proportional).or_default();
        prop.retain(|name| name != "cjk");
        prop.insert(0, "cjk".to_string());
        let mono = fonts.families.entry(FontFamily::Monospace).or_default();
        if !mono.iter().any(|name| name == "cjk") {
            mono.push("cjk".to_string());
        }
    }

    let mut bold_chain = Vec::new();
    if has_bold {
        bold_chain.push("cjk_bold".to_string());
    }
    if has_regular {
        bold_chain.push("cjk".to_string());
    }
    for name in &default_prop {
        if !bold_chain.contains(name) {
            bold_chain.push(name.clone());
        }
    }
    fonts.families.insert(bold_family(), bold_chain);

    ctx.set_fonts(fonts);
}

fn read_first(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if Path::new(path).is_file() {
            if let Ok(bytes) = std::fs::read(path) {
                if !bytes.is_empty() {
                    return Some(bytes);
                }
            }
        }
    }
    None
}