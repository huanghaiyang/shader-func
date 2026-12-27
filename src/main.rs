//! FragForge Studio：shaderFunc 片元着色语言的可视化开发环境。
//!
//! 用法：
//!   fragforge                    打开默认示例
//!   fragforge 路径\xxx.sf        打开指定的 .sf 源码文件
//!   fragforge --example 03       打开指定编号的内置示例
//!
//! 开发自检（截图后自动退出）：
//!   FRAGFORGE_SHOT=shots\ui.png [FRAGFORGE_SHOT_EXAMPLE=03] [FRAGFORGE_SHOT_TIME=1.2] fragforge

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gui;

use eframe::egui;
use std::sync::Arc;

fn main() {
    if let Err(err) = run() {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("FragForge Studio 启动失败")
            .set_description(format!("{err:#}"))
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

fn run() -> anyhow::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("FragForge Studio — shaderFunc 片元着色语言")
        .with_app_id("fragforge")
        .with_inner_size([1380.0, 880.0])
        .with_min_inner_size([1080.0, 700.0])
        .with_icon(load_icon());
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    // 命令行参数：`--example 03` 或一个 .sf 文件路径
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial: Option<String> = match args.as_slice() {
        [flag, id, ..] if flag == "--example" => Some(format!("example:{id}")),
        [p, ..] if !p.starts_with("--") => Some(p.clone()),
        _ => None,
    };

    eframe::run_native(
        "FragForge Studio",
        options,
        Box::new(move |cc| Ok(Box::new(gui::app::FragForgeApp::new(cc, initial.clone())))),
    )
    .map_err(|err| anyhow::anyhow!("无法启动图形界面：{err}"))?;
    Ok(())
}

/// 窗口图标（任务栏 / 标题栏 / Alt+Tab）：128×128 原始 RGBA，由 `fragforge-cli icon` 生成。
fn load_icon() -> Arc<egui::IconData> {
    const ICON_RGBA: &[u8] = include_bytes!("../assets/icon_128.rgba");
    Arc::new(egui::IconData {
        rgba: ICON_RGBA.to_vec(),
        width: 128,
        height: 128,
    })
}