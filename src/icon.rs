//! FragForge 程序图标的生成器：用 shaderFunc 本身画图标（吃自己的狗粮），
//! 输出 `assets/icon.png`、`assets/icon.ico`（多尺寸）与 `assets/icon_128.rgba`（窗口图标原始 RGBA）。
//!
//! `build.rs` 会把 `assets/icon.ico` 嵌入 exe 资源；`src/main.rs` 用 `include_bytes!("../assets/icon_128.rgba")`
//! 设置窗口图标。修改图标源后运行 `fragforge-cli icon` 重新生成即可。

use std::path::Path;

use crate::render::{RenderOptions, Rendered};
use crate::{compile, Diag};

/// 图标源码（256×256，圆角方底 + 色轮光环 + 中心菱形 + 透明圆角）。
pub const ICON_SOURCE: &str = r#"// FragForge 图标：圆角方底 + 彩虹光环 + 中心菱形（alpha 通道裁出圆角）
let p = (uv - 0.5) * 2.0;                 // -1..1，画布是正方形
let aa = px.x * 2.2;

// 圆角方底
let plate = roundBox(p, [0.94, 0.94], 0.40);
let mask = fill(plate, aa);
let bg = mix(#221a52, #3a1c71, uv.y) + #2a0a4a * (0.55 - length(uv - 0.5));

// 彩虹光环：色相沿圆周变化，随时间轻微旋转
let ang = atan2(p.y, p.x);
let ring_d = ring(p, 0.52, 0.115);
let ring_m = fill(ring_d, aa);
let ring_col = hsv(ang / tau + 0.62 + t * 0.15, 0.62, 1.0);

// 中心菱形：旋转 45° 的圆角方块，白色带一点上下渐变
let sq_d = roundBox(rot(p, pi * 0.25), [0.27, 0.27], 0.09);
let sq_m = fill(sq_d, aa);
let sq_col = mix(#ffffff, #9fe8ff, smoothstep(-0.35, 0.35, p.y));
let dot_m = fill(circle(p, 0.085), aa);

// 光环外发光
let glow = exp(-abs(ring_d) * 11.0) * 0.45;

let c1 = mix(bg, ring_col, ring_m);
let c2 = mix(c1, sq_col, sq_m);
let c3 = mix(c2, #2a1560, dot_m * 0.92);
let col = c3 + ring_col * glow * (1.0 - sq_m * 0.7);

// 输出 vec4：alpha = 圆角蒙版（圆角外透明），RGB 乘以 alpha 预乘
vec4(col * mask, mask)"#;

/// 渲染图标（size×size，2×2 超采样抗锯齿）。
pub fn render_icon(size: u32) -> Result<Rendered, Diag> {
    let compiled = compile(ICON_SOURCE)?;
    let opts = RenderOptions {
        width: size,
        height: size,
        ss: 2,
        time: 0.0,
        mouse: [0.5, 0.5],
    };
    crate::render::render_pixels(&compiled, &opts).map_err(|e| crate::diag_from_render_error(ICON_SOURCE, &e))
}

/// 生成 `dir` 下的 `icon.png`、`icon.ico`（16/24/32/48/64/128/256 多尺寸）与 `icon_128.rgba`。
pub fn generate_assets(dir: &Path) -> anyhow::Result<Rendered> {
    std::fs::create_dir_all(dir)?;
    let big = render_icon(256).map_err(|d| anyhow::anyhow!(d.render(ICON_SOURCE)))?;
    big.save_png(dir.join("icon.png"))?;

    let base = image::RgbaImage::from_raw(big.width, big.height, big.rgba.clone())
        .ok_or_else(|| anyhow::anyhow!("图标缓冲区尺寸不一致"))?;

    // 窗口图标：128×128 原始 RGBA（main.rs 用 include_bytes! 读入）
    let s128 = image::imageops::resize(&base, 128, 128, image::imageops::FilterType::Lanczos3);
    std::fs::write(dir.join("icon_128.rgba"), s128.as_raw())?;

    // exe 资源图标：多尺寸 ICO
    let mut frames = Vec::new();
    for size in [16u32, 24, 32, 48, 64, 128, 256] {
        let small = image::imageops::resize(&base, size, size, image::imageops::FilterType::Lanczos3);
        frames.push(
            image::codecs::ico::IcoFrame::as_png(
                small.as_raw(),
                size,
                size,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| anyhow::anyhow!("生成 {size}px ICO 帧失败：{e}"))?,
        );
    }
    let mut ico = Vec::new();
    {
        let enc = image::codecs::ico::IcoEncoder::new(&mut ico);
        enc.encode_images(&frames)
            .map_err(|e| anyhow::anyhow!("编码 ICO 失败：{e}"))?;
    }
    std::fs::write(dir.join("icon.ico"), &ico)?;
    Ok(big)
}

/// 把原始 RGBA 字节解码成 `(rgba, width, height)`（给 GUI 的窗口图标用）。
pub fn decode_rgba128(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    if bytes.len() != 128 * 128 * 4 {
        return None;
    }
    Some((bytes.to_vec(), 128, 128))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_source_compiles_and_renders_with_alpha_corners() {
        let img = render_icon(48).unwrap();
        assert_eq!((img.width, img.height), (48, 48));
        // 左上角在圆角之外 → 透明
        assert_eq!(img.rgba[3], 0, "圆角外应当透明");
        // 中心不透明
        let i = ((24 * 48 + 24) * 4) as usize;
        assert_eq!(img.rgba[i + 3], 255, "中心应当不透明");
    }
}