//! FragForge Studio 主界面：左侧源码编辑器（语法高亮 + 行号 + 错误定位），
//! 中间实时预览（分辨率 / 超采样 / 时间 / 鼠标交互），底部速查表与状态栏。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Frame, Layout, Margin, RichText, Sense,
    Stroke, StrokeKind, Ui, vec2,
};
use fragforge::bytecode::CompiledShader;
use fragforge::builtins::BUILTINS;
use fragforge::examples;
use fragforge::render::RenderOptions;

use super::highlight;
use super::theme;

/// 分辨率预设：(宽, 高, 下拉框文案)。
const RES_PRESETS: &[(u32, u32, &str)] = &[
    (480, 270, "480×270 · 草稿"),
    (640, 360, "640×360 · 默认"),
    (800, 450, "800×450"),
    (960, 540, "960×540"),
    (1280, 720, "1280×720 · 高清"),
    (1600, 900, "1600×900 · 超清"),
];

/// 超采样预设：(每像素每轴采样数, 下拉框文案)。
const SS_PRESETS: &[(u32, &str)] = &[(1, "1×1 · 快速"), (2, "2×2 · 抗锯齿"), (3, "3×3 · 细腻"), (4, "4×4 · 极致")];

const EDITOR_FONT_SIZE: f32 = 14.0;

/// 编译后统计。
#[derive(Clone)]
struct CodeStats {
    instructions: usize,
    functions: usize,
    globals: u16,
}

/// 面向界面展示的错误（已排好版的完整文本 + 出错行号）。
#[derive(Clone)]
struct Diagnostic {
    text: String,
    line: Option<usize>,
}

/// 自检截图状态（仅开发验证用：环境变量 `FRAGFORGE_SHOT`）。
struct ShotState {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

pub struct FragForgeApp {
    // ── 文档 ──
    source: String,
    file_path: Option<PathBuf>,
    example_idx: Option<usize>,
    // ── 编译 ──
    compiled: Option<CompiledShader>,
    stats: Option<CodeStats>,
    compile_ms: f32,
    error: Option<Diagnostic>,
    // ── 渲染参数 ──
    res_idx: usize,
    ss_idx: usize,
    time: f32,
    mouse: [f32; 2],
    playing: bool,
    play_accum: f32,
    last_tick: Instant,
    hover_uv: Option<[f32; 2]>,
    // ── 渲染结果 ──
    texture: egui::TextureHandle,
    img_w: u32,
    img_h: u32,
    render_ms: f32,
    dirty: bool,
    frames_rendered: u64,
    // ── 杂项 ──
    toast: Option<(String, Instant)>,
    shot: Option<ShotState>,
}

impl FragForgeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<String>) -> Self {
        theme::install(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();

        // 自检截图模式：FRAGFORGE_SHOT=<png>，可选 FRAGFORGE_SHOT_EXAMPLE / FRAGFORGE_SHOT_TIME / FRAGFORGE_SHOT_MOUSE
        let shot_path = std::env::var("FRAGFORGE_SHOT").ok().map(PathBuf::from);
        let shot = shot_path.map(|path| ShotState {
            path,
            frames: 0,
            requested: false,
            done: Arc::new(AtomicBool::new(false)),
        });

        let env_example = std::env::var("FRAGFORGE_SHOT_EXAMPLE").ok();
        let env_time = std::env::var("FRAGFORGE_SHOT_TIME")
            .ok()
            .and_then(|s| s.parse::<f32>().ok());
        let env_mouse = std::env::var("FRAGFORGE_SHOT_MOUSE").ok().and_then(|s| {
            let mut it = s.split(',').filter_map(|p| p.trim().parse::<f32>().ok());
            Some([it.next()?, it.next()?])
        });

        let texture = ctx.load_texture(
            "fragforge-preview",
            egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0, 0, 0, 0]),
            egui::TextureOptions::LINEAR,
        );

        let mut app = Self {
            source: String::new(),
            file_path: None,
            example_idx: Some(0),
            compiled: None,
            stats: None,
            compile_ms: 0.0,
            error: None,
            res_idx: 1,
            ss_idx: 0,
            time: 0.0,
            mouse: [0.5, 0.5],
            playing: false,
            play_accum: 0.0,
            last_tick: Instant::now(),
            hover_uv: None,
            texture,
            img_w: 640,
            img_h: 360,
            render_ms: 0.0,
            dirty: true,
            frames_rendered: 0,
            toast: None,
            shot,
        };

        // 初始文档：自检环境变量 > 命令行参数（--example 03 或 path.sf）> 默认示例 01
        let mut start_example = env_example.unwrap_or_else(|| "01".to_string());
        let mut start_path: Option<PathBuf> = None;
        if let Some(arg) = initial {
            if let Some(id) = arg.strip_prefix("example:") {
                start_example = id.to_string();
            } else {
                start_path = Some(PathBuf::from(arg));
            }
        }
        if let Some(t) = env_time {
            app.time = t;
        }
        if let Some(m) = env_mouse {
            app.mouse = m;
        }
        if let Some(p) = start_path {
            match std::fs::read_to_string(&p) {
                Ok(src) => {
                    app.source = src;
                    app.file_path = Some(p);
                    app.example_idx = None;
                    app.recompile();
                    app.render_now(&ctx);
                    return app;
                }
                Err(e) => {
                    app.set_toast(format!("无法打开 {}：{e}，已回退到内置示例", p.display()));
                }
            }
        }
        let idx = examples::find(&start_example)
            .and_then(|e| examples::EXAMPLES.iter().position(|x| x.id == e.id))
            .unwrap_or(0);
        app.load_example(&ctx, idx);
        app
    }

    // ── 文档操作 ─────────────────────────────────────────────────────────

    fn load_example(&mut self, ctx: &egui::Context, idx: usize) {
        let ex = &examples::EXAMPLES[idx];
        self.source = ex.source.to_string();
        self.example_idx = Some(idx);
        self.file_path = None;
        self.time = 0.0;
        self.playing = false;
        self.recompile();
        self.render_now(ctx);
    }

    fn load_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(src) => {
                self.source = src;
                self.file_path = Some(path.clone());
                self.example_idx = None;
                self.playing = false;
                self.recompile();
                self.render_now(ctx);
                self.set_toast(format!("已打开 {}", file_name(&path)));
            }
            Err(e) => self.set_toast(format!("打开失败：{e}")),
        }
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("shaderFunc 源码", &["sf"])
            .pick_file()
        {
            self.load_path(ctx, path);
        }
    }

    fn save(&mut self, ctx: &egui::Context, save_as: bool) {
        let path = if save_as {
            None
        } else {
            self.file_path.clone()
        };
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("shaderFunc 源码", &["sf"])
                .set_file_name(self.suggested_name("sf"))
                .save_file()
        });
        let Some(path) = path else {
            return;
        };
        let msg = match std::fs::write(&path, &self.source) {
            Ok(()) => {
                self.file_path = Some(path.clone());
                self.example_idx = None;
                format!("已保存 {}", file_name(&path))
            }
            Err(e) => format!("保存失败：{e}"),
        };
        self.set_toast(msg);
        ctx.request_repaint();
    }

    fn export_png(&mut self, ctx: &egui::Context) {
        let msg: String;
        if let Some(compiled) = self.compiled.as_ref() {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG 图像", &["png"])
                .set_file_name(self.suggested_name("png"))
                .save_file()
            else {
                return;
            };
            let opts = self.current_opts();
            msg = match fragforge::render_compiled(compiled, &opts) {
                Ok(img) => match img.save_png(&path) {
                    Ok(()) => format!(
                        "已导出 {} · {}×{} · {:.0} ms",
                        file_name(&path),
                        img.width,
                        img.height,
                        img.elapsed_ms
                    ),
                    Err(e) => format!("导出失败：{e}"),
                },
                Err(e) => format!("渲染失败：{}", e.describe()),
            };
        } else {
            msg = "当前代码有错误，无法导出 PNG".to_string();
        }
        self.set_toast(msg);
        ctx.request_repaint();
    }

    fn suggested_name(&self, ext: &str) -> String {
        if let Some(p) = &self.file_path {
            if let Some(stem) = p.file_stem() {
                return format!("{}.{ext}", stem.to_string_lossy());
            }
        }
        if let Some(i) = self.example_idx {
            return format!("shader_{}.{ext}", examples::EXAMPLES[i].id);
        }
        format!("shader.{ext}")
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn current_opts(&self) -> RenderOptions {
        let (w, h, _) = RES_PRESETS[self.res_idx.min(RES_PRESETS.len() - 1)];
        let ss = SS_PRESETS[self.ss_idx.min(SS_PRESETS.len() - 1)].0;
        RenderOptions {
            width: w,
            height: h,
            ss,
            time: self.time,
            mouse: self.mouse,
        }
    }

    // ── 编译与渲染 ───────────────────────────────────────────────────────

    fn recompile(&mut self) {
        let t0 = Instant::now();
        match fragforge::compile(&self.source) {
            Ok(c) => {
                self.compile_ms = t0.elapsed().as_secs_f32() * 1000.0;
                self.stats = Some(CodeStats {
                    instructions: c.instruction_count(),
                    functions: c.user_function_count(),
                    globals: c.globals,
                });
                self.compiled = Some(c);
                self.error = None;
                self.dirty = true;
            }
            Err(d) => {
                self.compiled = None;
                self.stats = None;
                self.error = Some(Diagnostic {
                    text: d.render(&self.source),
                    line: d.line,
                });
            }
        }
    }

    fn render_now(&mut self, ctx: &egui::Context) {
        self.dirty = false;
        let Some(compiled) = &self.compiled else {
            return;
        };
        let opts = self.current_opts();
        match fragforge::render_compiled(compiled, &opts) {
            Ok(img) => {
                self.texture.set(
                    egui::ColorImage::from_rgba_unmultiplied(
                        [img.width as usize, img.height as usize],
                        &img.rgba,
                    ),
                    egui::TextureOptions::LINEAR,
                );
                self.img_w = img.width;
                self.img_h = img.height;
                self.render_ms = img.elapsed_ms;
                self.frames_rendered += 1;
                if self.error.is_some() {
                    self.error = None;
                }
            }
            Err(e) => {
                let d = fragforge::diag_from_render_error(&self.source, &e);
                self.error = Some(Diagnostic {
                    text: d.render(&self.source),
                    line: d.line,
                });
            }
        }
        ctx.request_repaint();
    }

    // ── 输入处理 ─────────────────────────────────────────────────────────

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped
            .into_iter()
            .find(|p| p.extension().map(|e| e.eq_ignore_ascii_case("sf")).unwrap_or(false))
        {
            self.load_path(ctx, path);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (run, toggle_play, save) = ctx.input(|i| {
            let cmd = i.modifiers.command || i.modifiers.ctrl;
            (
                i.key_pressed(egui::Key::F5) || (cmd && i.key_pressed(egui::Key::Enter)),
                i.key_pressed(egui::Key::Space) && !i.modifiers.any(),
                cmd && i.key_pressed(egui::Key::S),
            )
        });
        if run {
            self.recompile();
            if self.compiled.is_some() {
                self.render_now(ctx);
            }
        }
        if toggle_play {
            // 正在编辑文本时不抢空格键
            let editing = ctx.memory(|m| m.focused().is_some());
            if !editing {
                self.playing = !self.playing;
                self.play_accum = 0.0;
                self.last_tick = Instant::now();
            }
        }
        if save {
            self.save(ctx, false);
        }
    }

    fn tick_playback(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.playing && self.shot.is_none() {
            let dt = (now - self.last_tick).as_secs_f32().clamp(0.0, 0.1);
            self.last_tick = now;
            self.play_accum += dt;
            const FRAME: f32 = 1.0 / 30.0;
            if self.play_accum >= FRAME {
                self.time = (self.time + self.play_accum) % 20.0;
                self.play_accum = 0.0;
                self.dirty = true;
            }
            ctx.request_repaint_after(Duration::from_secs_f32(FRAME));
        } else {
            self.last_tick = now;
            self.play_accum = 0.0;
        }
    }

    // ── 界面：顶栏 ───────────────────────────────────────────────────────

    fn show_header(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        egui::Panel::top("ff_header")
            .exact_size(58.0)
            .resizable(false)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                    paint_logo(ui.painter(), rect);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add_space(1.0);
                        ui.label(theme::bold("FragForge Studio", 18.0, theme::fg()));
                        ui.label(theme::text(
                            "shaderFunc 片元着色语言 · 实时预览",
                            11.5,
                            theme::text_muted(),
                        ));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // 自右向左依次排布
                        let origin = match (&self.file_path, self.example_idx) {
                            (Some(p), _) => file_name(p),
                            (None, Some(i)) => format!(
                                "示例 {} · {}",
                                examples::EXAMPLES[i].id,
                                examples::EXAMPLES[i].title
                            ),
                            _ => "未命名.sf".to_string(),
                        };
                        ui.label(theme::text(origin, 12.0, theme::text_sub()));
                        ui.add_space(6.0);
                        if ui
                            .button(theme::text("打开", 13.0, theme::fg()))
                            .on_hover_text("打开 .sf 源码文件（也可以把文件拖进窗口）")
                            .clicked()
                        {
                            self.open_dialog(ctx);
                        }
                        if ui
                            .button(theme::text("保存", 13.0, theme::fg()))
                            .on_hover_text("保存到当前文件（Ctrl+S）")
                            .clicked()
                        {
                            self.save(ctx, false);
                        }
                        if ui
                            .button(theme::text("另存为", 13.0, theme::fg()))
                            .clicked()
                        {
                            self.save(ctx, true);
                        }
                        if ui
                            .button(theme::text("导出 PNG", 13.0, theme::fg()))
                            .on_hover_text("按当前分辨率、超采样、时间与鼠标位置渲染并保存为 PNG")
                            .clicked()
                        {
                            self.export_png(ctx);
                        }
                        ui.add_space(4.0);
                        let play_label = if self.playing { "暂停" } else { "播放" };
                        if ui
                            .button(theme::text(play_label, 13.0, theme::fg()))
                            .on_hover_text("播放 / 暂停动画（空格）。播放时 t 随时间增长，约 30 fps")
                            .clicked()
                        {
                            self.playing = !self.playing;
                            self.play_accum = 0.0;
                            self.last_tick = Instant::now();
                        }
                        let run_btn = egui::Button::new(
                            RichText::new("运行  F5")
                                .font(theme::font(13.0))
                                .color(theme::ink_on_accent()),
                        )
                        .fill(theme::accent())
                        .corner_radius(8);
                        if ui
                            .add(run_btn)
                            .on_hover_text("重新编译并渲染（F5 或 Ctrl+Enter）")
                            .clicked()
                        {
                            self.recompile();
                            if self.compiled.is_some() {
                                self.render_now(ctx);
                            }
                        }
                    });
                });
            });
    }

    // ── 界面：左侧编辑器 ─────────────────────────────────────────────────

    fn show_editor(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        egui::Panel::left("ff_editor")
            .resizable(true)
            .default_size(560.0)
            .size_range(420.0..=920.0)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .inner_margin(Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| {
                // 底部：错误面板（仅在出错时出现）
                if let Some(err) = &self.error {
                    let lines = err.text.lines().count() as f32;
                    let h = (lines * 17.5 + 50.0).clamp(104.0, 216.0);
                    egui::Panel::bottom("ff_editor_error")
                        .exact_size(h)
                        .resizable(false)
                        .show_separator_line(false)
                        .frame(
                            Frame::new()
                                .fill(theme::danger_soft())
                                .stroke(Stroke::new(1.0, Color32::from_rgb(96, 36, 52)))
                                .corner_radius(10)
                                .inner_margin(Margin::symmetric(12, 8)),
                        )
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(theme::bold("● 编译 / 运行错误", 12.5, theme::danger()));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .small_button(theme::text("复制", 11.5, theme::danger_text()))
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(err.text.clone());
                                    }
                                });
                            });
                            egui::ScrollArea::vertical()
                                .id_salt("ff_err_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&err.text)
                                                .font(FontId::new(12.5, FontFamily::Monospace))
                                                .color(theme::danger_text()),
                                        )
                                        .selectable(true)
                                        .wrap(),
                                    );
                                });
                        });
                }

                // 标题行 + 示例下拉
                ui.horizontal(|ui| {
                    ui.label(theme::bold("shaderFunc 源码", 14.0, theme::fg()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cur = match self.example_idx {
                            Some(i) => format!(
                                "{} · {}",
                                examples::EXAMPLES[i].id,
                                examples::EXAMPLES[i].title
                            ),
                            None => "自定义代码".to_string(),
                        };
                        egui::ComboBox::from_id_salt("ff_example_pick")
                            .width(188.0)
                            .selected_text(RichText::new(cur).font(theme::font(12.5)))
                            .show_ui(ui, |ui| {
                                for (i, ex) in examples::EXAMPLES.iter().enumerate() {
                                    let label = format!("{} · {}", ex.id, ex.title);
                                    if ui.selectable_label(self.example_idx == Some(i), label).clicked()
                                    {
                                        self.load_example(ctx, i);
                                    }
                                }
                            });
                        ui.label(theme::text("示例", 12.0, theme::text_muted()))
                            .on_hover_text("内置示例演示了 shaderFunc 的主要特性，切换后左侧源码会被替换");
                    });
                });
                ui.add_space(6.0);

                // 代码编辑区（行号栏 + 语法高亮）
                let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, _wrap_width: f32| {
                    highlight::layout(ui, buf.as_str(), EDITOR_FONT_SIZE)
                };
                let editor_frame = Frame::new()
                    .fill(theme::editor_bg())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(10)
                    .inner_margin(Margin {
                        left: 54,
                        right: 10,
                        top: 8,
                        bottom: 8,
                    });
                let out = egui::ScrollArea::vertical()
                    .id_salt("ff_editor_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::TextEdit::multiline(&mut self.source)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(24)
                            .lock_focus(true)
                            .frame(editor_frame)
                            .layouter(&mut layouter)
                            .show(ui)
                    })
                    .inner;

                // 行号与错误行高亮（画在文本之上，裁剪到可见区域）
                {
                    let clip = out.response.rect.intersect(ui.clip_rect());
                    let painter = ui.painter_at(clip);
                    let err_line = self.error.as_ref().and_then(|e| e.line);
                    for (idx, row) in out.galley.rows.iter().enumerate() {
                        let line_no = idx + 1;
                        let row_top = out.galley_pos.y + row.pos.y;
                        let row_h = row.row.size.y;
                        let is_err = err_line == Some(line_no);
                        if is_err {
                            let rect = egui::Rect::from_min_size(
                                egui::pos2(out.response.rect.left() + 3.0, row_top),
                                vec2((out.response.rect.width() - 6.0).max(0.0), row_h),
                            );
                            painter.rect_filled(rect, 4, Color32::from_rgba_unmultiplied(255, 90, 110, 26));
                        }
                        let color = if is_err {
                            theme::danger()
                        } else {
                            theme::text_muted()
                        };
                        painter.text(
                            egui::pos2(out.galley_pos.x - 10.0, row_top + row_h * 0.5),
                            Align2::RIGHT_CENTER,
                            line_no.to_string(),
                            FontId::new(12.0, FontFamily::Monospace),
                            color,
                        );
                    }
                }

                // 文本被修改：立即重新编译并渲染
                if out.response.changed() {
                    self.example_idx = None;
                    self.recompile();
                    self.render_now(ctx);
                }
            });
    }

    // ── 界面：底部速查表 ─────────────────────────────────────────────────

    fn show_quickref(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("ff_quickref")
            .exact_size(196.0)
            .resizable(false)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::bold("语言速查", 13.0, theme::fg()));
                    ui.label(theme::text(
                        "uniform：uv（0..1，左下为原点）· res（像素宽高）· t（秒）· mouse（0..1）· px（1/res）　常量：pi · tau · e",
                        11.5,
                        theme::text_sub(),
                    ));
                });
                ui.label(theme::text(
                    "语法：let 名 = 表达式;　def 名(参数…) = 表达式;　最后一条表达式是输出（number→灰度 / vec3→RGB / vec4→RGBA）；[a, b] 向量字面量；recv.f(a) 等价于 f(recv, a)",
                    11.5,
                    theme::text_muted(),
                ));
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_salt("ff_quickref_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for cat in ["数学", "向量", "颜色", "噪声", "SDF 图形"] {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.label(theme::bold(cat, 12.0, theme::accent_text()));
                                let names: Vec<&str> = BUILTINS
                                    .iter()
                                    .filter(|b| b.category == cat)
                                    .map(|b| b.name)
                                    .collect();
                                ui.label(
                                    RichText::new(names.join("  "))
                                        .font(FontId::new(12.0, FontFamily::Monospace))
                                        .color(theme::text_sub()),
                                );
                            });
                        }
                    });
            });
    }

    // ── 界面：状态栏 ─────────────────────────────────────────────────────

    fn show_status(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("ff_status")
            .exact_size(28.0)
            .resizable(false)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(theme::surface_alt())
                    .inner_margin(Margin::symmetric(14, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if self.error.is_some() {
                        ui.label(theme::text("有错误 · 预览保留上一次成功的结果", 12.0, theme::danger()));
                    } else if let Some(st) = &self.stats {
                        ui.label(theme::text("● 编译通过", 12.0, theme::success()));
                        let ss = SS_PRESETS[self.ss_idx.min(SS_PRESETS.len() - 1)].0;
                        ui.label(theme::text(
                            format!(
                                "{} 指令 · {} 函数 · {} 全局 · 编译 {:.1} ms · 渲染 {:.1} ms · {}×{} @ {}×{}",
                                st.instructions,
                                st.functions,
                                st.globals,
                                self.compile_ms,
                                self.render_ms,
                                self.img_w,
                                self.img_h,
                                ss,
                                ss
                            ),
                            12.0,
                            theme::text_sub(),
                        ));
                    } else {
                        ui.label(theme::text("就绪", 12.0, theme::text_muted()));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        match self.hover_uv {
                            Some(u) => ui.label(theme::text(
                                format!("指针 uv ({:.2}, {:.2})", u[0], u[1]),
                                12.0,
                                theme::text_muted(),
                            )),
                            None => ui.label(theme::text(
                                "鼠标移入预览可驱动 mouse",
                                12.0,
                                theme::text_muted(),
                            )),
                        };
                        ui.separator();
                        ui.label(theme::text(
                            format!("mouse ({:.2}, {:.2})", self.mouse[0], self.mouse[1]),
                            12.0,
                            theme::text_sub(),
                        ));
                        ui.separator();
                        ui.label(theme::text(
                            format!("t = {:.2} s", self.time),
                            12.0,
                            theme::text_sub(),
                        ));
                    });
                });
            });
    }

    // ── 界面：中央预览 ───────────────────────────────────────────────────

    fn show_preview(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::bg())
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                // 工具条：分辨率 / 超采样 / 时间（窗口较窄时自动换行，避免撑宽中央面板）
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::text("分辨率", 12.0, theme::text_muted()));
                    let cur_res = RES_PRESETS[self.res_idx.min(RES_PRESETS.len() - 1)].2;
                    egui::ComboBox::from_id_salt("ff_res_pick")
                        .width(124.0)
                        .selected_text(RichText::new(cur_res).font(theme::font(12.5)))
                        .show_ui(ui, |ui| {
                            for (i, (_, _, label)) in RES_PRESETS.iter().enumerate() {
                                if ui.selectable_label(self.res_idx == i, *label).clicked() {
                                    if self.res_idx != i {
                                        self.res_idx = i;
                                        self.dirty = true;
                                    }
                                }
                            }
                        });
                    ui.add_space(2.0);
                    ui.label(theme::text("超采样", 12.0, theme::text_muted()));
                    let cur_ss = SS_PRESETS[self.ss_idx.min(SS_PRESETS.len() - 1)].1;
                    egui::ComboBox::from_id_salt("ff_ss_pick")
                        .width(104.0)
                        .selected_text(RichText::new(cur_ss).font(theme::font(12.5)))
                        .show_ui(ui, |ui| {
                            for (i, (_, label)) in SS_PRESETS.iter().enumerate() {
                                if ui.selectable_label(self.ss_idx == i, *label).clicked() {
                                    if self.ss_idx != i {
                                        self.ss_idx = i;
                                        self.dirty = true;
                                    }
                                }
                            }
                        });
                    ui.add_space(4.0);
                    ui.label(theme::text("时间 t", 12.0, theme::text_muted()));
                    ui.spacing_mut().slider_width = 96.0;
                    let slider = ui.add(
                        egui::Slider::new(&mut self.time, 0.0..=20.0)
                            .show_value(false)
                            .step_by(0.01),
                    );
                    if slider.changed() || slider.drag_started() {
                        if self.playing {
                            self.playing = false;
                        }
                        self.dirty = true;
                    }
                    ui.label(
                        RichText::new(format!("{:.2} s", self.time))
                            .font(FontId::new(12.5, FontFamily::Monospace))
                            .color(theme::text_sub()),
                    );
                    if ui
                        .small_button(theme::text("归零", 11.5, theme::text_sub()))
                        .on_hover_text("把 t 重置为 0")
                        .clicked()
                    {
                        self.time = 0.0;
                        self.dirty = true;
                    }
                });

                ui.add_space(8.0);

                // 预览舞台：占满剩余区域（用 available_rect_before_wrap 钳制在面板内，绝不外溢）
                let avail_rect = ui.available_rect_before_wrap();
                let avail = vec2(avail_rect.width().max(200.0), avail_rect.height().max(160.0));
                let (stage, resp) = (
                    egui::Rect::from_min_size(avail_rect.min, avail),
                    ui.allocate_rect(
                        egui::Rect::from_min_size(avail_rect.min, avail),
                        Sense::hover(),
                    ),
                );
                let painter = ui.painter_at(stage);
                painter.rect_filled(stage, 12, theme::stage_bg());
                painter.rect_stroke(
                    stage,
                    12,
                    Stroke::new(1.0, theme::border()),
                    StrokeKind::Inside,
                );

                // 等比适配
                let iw = self.img_w.max(1) as f32;
                let ih = self.img_h.max(1) as f32;
                let pad = 20.0;
                let scale = ((stage.width() - pad * 2.0) / iw)
                    .min((stage.height() - pad * 2.0) / ih)
                    .max(0.05);
                let img_rect = egui::Rect::from_center_size(stage.center(), vec2(iw * scale, ih * scale));

                // 指针 → uv → mouse uniform（驱动交互着色器）
                match resp.hover_pos() {
                    Some(pos) if stage.contains(pos) => {
                        let u = ((pos.x - img_rect.left()) / img_rect.width()).clamp(0.0, 1.0);
                        let v = (1.0 - (pos.y - img_rect.top()) / img_rect.height()).clamp(0.0, 1.0);
                        let uv = [u, v];
                        self.hover_uv = Some(uv);
                        if (uv[0] - self.mouse[0]).abs() > 2e-4 || (uv[1] - self.mouse[1]).abs() > 2e-4
                        {
                            self.mouse = uv;
                            self.render_now(ctx);
                        }
                    }
                    _ => self.hover_uv = None,
                }

                // 画面：阴影 + 纹理 + 边框
                painter.rect_filled(
                    img_rect.expand(3.0),
                    8,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                );
                painter.image(
                    self.texture.id(),
                    img_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                painter.rect_stroke(
                    img_rect.expand(0.5),
                    2,
                    Stroke::new(1.0, theme::border_strong()),
                    StrokeKind::Outside,
                );

                if self.error.is_some() {
                    let msg = "代码有错误，修复后这里会显示新的画面";
                    let galley = painter.layout_no_wrap(
                        msg.to_string(),
                        theme::font(13.0),
                        theme::danger_text(),
                    );
                    let pos = stage.center() - galley.size() * 0.5;
                    painter.rect_filled(
                        egui::Rect::from_min_size(pos - vec2(12.0, 6.0), galley.size() + vec2(24.0, 12.0)),
                        8,
                        Color32::from_rgba_unmultiplied(30, 12, 20, 225),
                    );
                    painter.galley(pos, galley, Color32::WHITE);
                }

                // 右下角信息
                painter.text(
                    stage.right_bottom() - vec2(14.0, 10.0),
                    Align2::RIGHT_BOTTOM,
                    format!(
                        "{} × {} · {:.1} ms · {} 帧",
                        self.img_w, self.img_h, self.render_ms, self.frames_rendered
                    ),
                    FontId::new(11.5, FontFamily::Monospace),
                    theme::text_muted(),
                );
            });
    }

    // ── 界面：提示气泡 + 自检截图 ────────────────────────────────────────

    fn show_toast(&mut self, ctx: &egui::Context) {
        let expired = self
            .toast
            .as_ref()
            .map(|(_, at)| at.elapsed() > Duration::from_millis(2600))
            .unwrap_or(false);
        if expired {
            self.toast = None;
            return;
        }
        let Some((msg, _)) = &self.toast else {
            return;
        };
        let msg = msg.clone();
        ctx.request_repaint_after(Duration::from_millis(150));
        egui::Area::new(egui::Id::unique("ff_toast"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -44.0])
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgb(40, 34, 92))
                    .stroke(Stroke::new(1.0, theme::accent()))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.label(theme::text(msg, 13.0, Color32::WHITE));
                    });
            });
    }

    /// 自检用：设置环境变量 `FRAGFORGE_SHOT=<png路径>` 时，渲染若干帧后请求一次窗口截图写入该路径，然后自动退出。
    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = self.shot.as_mut() else {
            return;
        };
        shot.frames += 1;
        ctx.request_repaint();
        if !shot.requested && shot.frames >= 10 {
            shot.requested = true;
            let path = shot.path.clone();
            let done = shot.done.clone();
            ctx.request_screenshot(move |image| {
                let w = image.width() as u32;
                let h = image.height() as u32;
                if let Some(rgba) = image::RgbaImage::from_raw(w, h, image.as_raw().to_vec()) {
                    let _ = rgba.save(&path);
                }
                done.store(true, Ordering::Relaxed);
            });
        }
        if shot.requested {
            let finished = shot.done.load(Ordering::Relaxed);
            if (finished && shot.frames >= 14) || shot.frames >= 900 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for FragForgeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);
        self.tick_playback(&ctx);
        if self.dirty {
            self.render_now(&ctx);
        }

        // 布局顺序决定面板占哪块空间：
        // 顶栏（整宽）→ 状态栏（整宽，最底）→ 速查表（整宽，状态栏上方）→ 编辑器（左侧）→ 预览（剩余中央）
        self.show_header(ui, &ctx);
        self.show_status(ui);
        self.show_quickref(ui);
        self.show_editor(ui, &ctx);
        self.show_preview(ui, &ctx);
        self.show_toast(&ctx);
        self.handle_screenshot(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::bg().to_normalized_gamma_f32()
    }
}

// ── 小工具 ──────────────────────────────────────────────────────────────

fn file_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// 纯 painter 绘制的品牌标：圆角紫底 + 彩虹环 + 白色菱形。
fn paint_logo(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, 10, Color32::from_rgb(42, 30, 99));
    let c = rect.center();
    let r = rect.width() * 0.33;
    // 彩虹环：8 段弧线拼成一个闭合圆
    let segs = 8usize;
    let n = 48usize;
    for s in 0..segs {
        let hue = s as f32 / segs as f32;
        let col = hsv_approx(hue);
        let a0 = std::f32::consts::TAU * s as f32 / segs as f32 - 0.06;
        let a1 = std::f32::consts::TAU * (s + 1) as f32 / segs as f32 + 0.06;
        let mut pts = Vec::with_capacity(n / segs + 2);
        for k in 0..=(n / segs + 1) {
            let t = k as f32 / (n / segs + 1) as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(c + vec2(a.cos() * r, a.sin() * r));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(3.0, col)));
    }
    // 白色菱形
    let s = rect.width() * 0.155;
    painter.add(egui::Shape::convex_polygon(
        vec![
            c + vec2(0.0, -s),
            c + vec2(s, 0.0),
            c + vec2(0.0, s),
            c + vec2(-s, 0.0),
        ],
        Color32::from_rgb(240, 246, 255),
        Stroke::NONE,
    ));
    painter.circle_filled(c, rect.width() * 0.045, Color32::from_rgb(42, 30, 99));
}

/// 色轮近似（仅用于绘制品牌标）：h ∈ [0,1) → 彩虹色。
fn hsv_approx(h: f32) -> Color32 {
    let h = (h.fract() + 1.0).fract() * 6.0;
    let i = h.floor() as i32 % 6;
    let x = 1.0 - ((h - h.floor()) - 0.5).abs() * 2.0;
    let (r, g, b) = match i {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    Color32::from_rgb((r * 235.0) as u8, (g * 235.0) as u8, (b * 255.0) as u8)
}