//! 渲染管线：把编译后的 shaderFunc 程序按像素并行求值，得到 RGBA 图像。

use std::time::Instant;

use rayon::prelude::*;

use crate::bytecode::{CompiledShader, Evaluator, Uniforms};
use crate::value::output_rgba;

#[derive(Clone, Debug)]
pub struct RenderOptions {
    pub width: u32,
    pub height: u32,
    /// 每像素超采样数：1~4，实际采样 `ss × ss` 次后取平均（抗锯齿）。
    pub ss: u32,
    /// 动画时间（秒），对应源码里的 `t`。
    pub time: f32,
    /// 鼠标位置（uv 空间，0..1），对应源码里的 `mouse`。
    pub mouse: [f32; 2],
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 640,
            height: 360,
            ss: 1,
            time: 0.0,
            mouse: [0.5, 0.5],
        }
    }
}

impl RenderOptions {
    /// 总采样次数（像素 × 超采样²）。
    pub fn samples(&self) -> u64 {
        let ss = self.ss.clamp(1, 4) as u64;
        self.width as u64 * self.height as u64 * ss * ss
    }
}

/// 渲染结果：RGBA8 像素（行优先，第 0 行是画面顶部）。
#[derive(Clone, Debug)]
pub struct Rendered {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub elapsed_ms: f32,
}

impl Rendered {
    /// 保存为 PNG。
    pub fn save_png(&self, path: impl AsRef<std::path::Path>) -> anyhow::Result<()> {
        let img = image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .ok_or_else(|| anyhow::anyhow!("图像缓冲区大小与尺寸不一致"))?;
        img.save(path)?;
        Ok(())
    }
}

/// 渲染期错误（带出错像素坐标，方便定位）。
#[derive(Clone, Debug)]
pub struct RenderError {
    pub message: String,
    pub line: Option<u32>,
    pub pixel: Option<(u32, u32)>,
}

impl RenderError {
    pub fn describe(&self) -> String {
        let mut s = String::new();
        if let Some(line) = self.line {
            s.push_str(&format!("第 {line} 行："));
        }
        s.push_str(&self.message);
        if let Some((x, y)) = self.pixel {
            s.push_str(&format!("（像素 x={x}, y={y}）"));
        }
        s
    }
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.describe())
    }
}

impl std::error::Error for RenderError {}

/// 逐像素渲染。像素 `(x, y)` 的 `uv = ((x+0.5)/宽, 1-(y+0.5)/高)`（y 轴向上，左下角是 (0,0)）。
pub fn render_pixels(prog: &CompiledShader, opts: &RenderOptions) -> Result<Rendered, RenderError> {
    let t0 = Instant::now();
    let w = opts.width.max(1);
    let h = opts.height.max(1);
    let ss = opts.ss.clamp(1, 4);
    let wf = w as f32;
    let hf = h as f32;
    let base = Uniforms {
        uv: [0.5, 0.5],
        res: [wf, hf],
        t: opts.time,
        mouse: opts.mouse,
        px: [1.0 / wf, 1.0 / hf],
    };
    let inv_samples = 1.0 / (ss * ss) as f32;

    let rows: Result<Vec<Vec<u8>>, RenderError> = (0..h)
        .into_par_iter()
        .map(|y| -> Result<Vec<u8>, RenderError> {
            let mut ev = Evaluator::new(prog);
            let mut row = vec![0u8; (w * 4) as usize];
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for j in 0..ss {
                    for i in 0..ss {
                        let fx = x as f32 + (i as f32 + 0.5) / ss as f32;
                        let fy = y as f32 + (j as f32 + 0.5) / ss as f32;
                        let u = Uniforms {
                            uv: [fx / wf, 1.0 - fy / hf],
                            ..base
                        };
                        let v = ev.run(u).map_err(|e| RenderError {
                            message: e.message,
                            line: e.line,
                            pixel: Some((x, y)),
                        })?;
                        let c = output_rgba(&v).map_err(|m| RenderError {
                            message: m,
                            line: None,
                            pixel: Some((x, y)),
                        })?;
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                        acc[3] += c[3];
                    }
                }
                let o = (x * 4) as usize;
                for (k, a) in acc.iter().enumerate() {
                    let v = a * inv_samples;
                    let v = if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    row[o + k] = (v * 255.0 + 0.5) as u8;
                }
            }
            Ok(row)
        })
        .collect();

    let rows = rows?;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for r in rows {
        rgba.extend_from_slice(&r);
    }
    Ok(Rendered {
        width: w,
        height: h,
        rgba,
        elapsed_ms: t0.elapsed().as_secs_f32() * 1000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::LineMap;
    use crate::parser::parse_program;

    fn compile(src: &str) -> CompiledShader {
        let prog = parse_program(src).unwrap();
        let lm = LineMap::new(src);
        crate::compiler::compile_program(&prog, &lm).unwrap()
    }

    fn pixel(img: &Rendered, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
    }

    #[test]
    fn solid_color_output() {
        let c = compile("#ff8000");
        let img = render_pixels(
            &c,
            &RenderOptions {
                width: 32,
                height: 16,
                ss: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let p = pixel(&img, 3, 5);
        assert_eq!(p, [255, 128, 0, 255]);
        assert_eq!(img.rgba.len(), 32 * 16 * 4);
    }

    #[test]
    fn uv_is_y_up_and_centered() {
        // 左半红、右半绿、上半蓝（y 向上 → 图像上方对应 uv.y 大）
        let c = compile("vec3(1.0 - step(0.5, uv.x), step(0.5, uv.x), step(0.5, uv.y))");
        let img = render_pixels(
            &c,
            &RenderOptions {
                width: 16,
                height: 16,
                ss: 1,
                ..Default::default()
            },
        )
        .unwrap();
        // 左上角像素：x 小 → uv.x 小 → R=1；y 行 0 是顶部 → uv.y 大 → B=1
        assert_eq!(pixel(&img, 1, 1), [255, 0, 255, 255]);
        // 右下角像素：R=0, G=1, B=0
        assert_eq!(pixel(&img, 14, 14), [0, 255, 0, 255]);
    }

    #[test]
    fn time_and_mouse_uniforms_drive_the_shader() {
        let c = compile("vec3(uv.x * 0.0 + t, mouse.x, 0.0)");
        let img0 = render_pixels(
            &c,
            &RenderOptions {
                width: 4,
                height: 4,
                ss: 1,
                time: 0.0,
                mouse: [0.25, 0.5],
            },
        )
        .unwrap();
        assert_eq!(pixel(&img0, 0, 0), [0, 64, 0, 255]);
        let img1 = render_pixels(
            &c,
            &RenderOptions {
                width: 4,
                height: 4,
                ss: 1,
                time: 1.0,
                mouse: [0.75, 0.5],
            },
        )
        .unwrap();
        assert_eq!(pixel(&img1, 0, 0), [255, 191, 0, 255]);
    }

    #[test]
    fn supersampling_averages_edge_pixels() {
        // 硬边界：uv.x < 0.5 黑、否则白；2×2 超采样后边界像素应为灰
        let c = compile("step(0.5, uv.x)");
        let opts = RenderOptions {
            width: 8,
            height: 4,
            ss: 1,
            ..Default::default()
        };
        let img = render_pixels(&c, &opts).unwrap();
        assert_eq!(pixel(&img, 3, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&img, 4, 1), [255, 255, 255, 255]);
        let img2 = render_pixels(
            &c,
            &RenderOptions {
                ss: 2,
                ..opts
            },
        )
        .unwrap();
        // 中心像素 x=3（uv.x=0.4375）在 2×2 采样下完全在黑侧；x=4 完全在白侧
        assert_eq!(pixel(&img2, 3, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&img2, 4, 1), [255, 255, 255, 255]);
    }

    #[test]
    fn render_reports_runtime_errors_with_line_and_pixel() {
        let c = compile("let a = uv;\nlet b = a + 1;\nvec3(b.x, 0, 0)");
        // vec2 + 1 合法（广播）；这里换成真正会出错的：圆环参数类型
        let c2 = compile("let p = uv;\nlet d = circle(p, p);\nvec3(d, 0, 0)");
        let err = render_pixels(
            &c2,
            &RenderOptions {
                width: 8,
                height: 8,
                ss: 1,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(err.line, Some(2));
        assert!(err.message.contains("circle"), "{}", err.message);
        // 逐行并行渲染，报告的是最先撞到错误的那个像素：只要求它在图像范围内
        let (px, py) = err.pixel.expect("应带出错像素坐标");
        assert!(px < 8 && py < 8, "出错像素越界: ({px}, {py})");
        assert!(render_pixels(&c, &RenderOptions { width: 4, height: 4, ..Default::default() }).is_ok());
    }

    #[test]
    fn png_roundtrip() {
        let c = compile("vec3(uv.x, uv.y, 0.5)");
        let img = render_pixels(
            &c,
            &RenderOptions {
                width: 16,
                height: 16,
                ss: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let dir = std::env::temp_dir().join("fragforge-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.png");
        img.save_png(&path).unwrap();
        let back = image::open(&path).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (16, 16));
        assert_eq!(back.get_pixel(0, 0).0[2], 128);
    }
}