//! fragforge-cli：shaderFunc 着色程序的命令行工具。
//!
//! 子命令：
//! - `check    <file.sf>`             语法 / 类型检查（含几次探测求值）
//! - `render   <file.sf> -o out.png`  渲染为 PNG（也支持 `--example 03` 直接渲染内置示例）
//! - `examples`                       列出内置示例
//! - `bench    <file.sf>`             连续渲染多帧并报告耗时 / 吞吐
//! - `icon     --dir assets`          生成程序图标（icon.png / icon.ico / icon_128.rgba）

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use fragforge::examples;
use fragforge::{CheckInfo, RenderOptions};

#[derive(Parser)]
#[command(
    name = "fragforge-cli",
    version,
    about = "FragForge 命令行工具：检查与渲染 shaderFunc 片元着色程序",
    after_help = "示例：\n  fragforge-cli render examples/01_hello.sf -o hello.png\n  fragforge-cli render --example 07 -o bal.png --width 1280 --height 720 --ss 2 --time 1.5\n  fragforge-cli check examples/03_sdf_badge.sf\n  fragforge-cli bench --example 06 --width 960 --height 540"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 语法 / 类型检查（并做几次探测求值），通过时打印统计信息
    Check {
        /// 源码文件（.sf）；也可以用 --example 指定内置示例
        file: Option<PathBuf>,
        /// 内置示例编号，如 03
        #[arg(long)]
        example: Option<String>,
    },
    /// 渲染为 PNG 图像
    Render {
        /// 源码文件（.sf）；也可以用 --example 指定内置示例
        file: Option<PathBuf>,
        /// 内置示例编号，如 03
        #[arg(long)]
        example: Option<String>,
        /// 输出 PNG 路径
        #[arg(short, long, default_value = "out.png")]
        output: PathBuf,
        /// 输出宽度（像素）
        #[arg(long, default_value_t = 640)]
        width: u32,
        /// 输出高度（像素）
        #[arg(long, default_value_t = 360)]
        height: u32,
        /// 动画时间 t（秒）
        #[arg(long, default_value_t = 0.0)]
        time: f32,
        /// 每像素超采样数（1~4，抗锯齿）
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=4))]
        ss: u32,
        /// 鼠标位置 mouse（uv 空间，0..1），需要两个数：--mouse 0.2 0.8
        #[arg(long, num_args = 2, value_names = ["X", "Y"], default_values_t = [0.5f32, 0.5f32])]
        mouse: Vec<f32>,
    },
    /// 列出内置示例
    Examples,
    /// 连续渲染多帧并报告耗时 / 吞吐
    Bench {
        /// 源码文件（.sf）；也可以用 --example 指定内置示例
        file: Option<PathBuf>,
        /// 内置示例编号，如 03
        #[arg(long)]
        example: Option<String>,
        /// 渲染帧数
        #[arg(long, default_value_t = 12)]
        frames: u32,
        #[arg(long, default_value_t = 640)]
        width: u32,
        #[arg(long, default_value_t = 360)]
        height: u32,
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=4))]
        ss: u32,
        /// 起始时间 t（秒），之后每帧递增 --dt
        #[arg(long, default_value_t = 0.0)]
        time: f32,
        /// 每帧时间步长（秒）
        #[arg(long, default_value_t = 1.0 / 30.0)]
        dt: f32,
        /// 不真正渲染，只做编译检查
        #[arg(long)]
        dry_run: bool,
    },
    /// 生成程序图标：icon.png / icon.ico / icon_128.rgba
    Icon {
        /// 输出目录
        #[arg(long, default_value = "assets")]
        dir: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    match cli.command {
        Command::Check { file, example } => {
            let (name, source) = load_source(file.as_deref(), example.as_deref())?;
            match fragforge::check(&source) {
                Ok(info) => {
                    print_check_ok(&name, &info);
                    Ok(ExitCode::SUCCESS)
                }
                Err(d) => {
                    eprintln!("{}", d.render(&source));
                    eprintln!("\n✗ {name} 未通过检查");
                    Ok(ExitCode::from(1))
                }
            }
        }
        Command::Render {
            file,
            example,
            output,
            width,
            height,
            time,
            ss,
            mouse,
        } => {
            let (name, source) = load_source(file.as_deref(), example.as_deref())?;
            let opts = RenderOptions {
                width,
                height,
                ss,
                time,
                mouse: [mouse[0], mouse[1]],
            };
            match fragforge::render(&source, &opts) {
                Ok(img) => {
                    if let Some(parent) = output.parent() {
                        if !parent.as_os_str().is_empty() {
                            std::fs::create_dir_all(parent)
                                .map_err(|e| format!("无法创建输出目录 {}：{e}", parent.display()))?;
                        }
                    }
                    img.save_png(&output)
                        .map_err(|e| format!("保存 {} 失败：{e}", output.display()))?;
                    println!(
                        "✓ 已渲染 {name} → {}  ({}×{}, 超采样 {}×{}, t={time:.2}, {:.1} ms)",
                        output.display(),
                        img.width,
                        img.height,
                        ss,
                        ss,
                        img.elapsed_ms
                    );
                    Ok(ExitCode::SUCCESS)
                }
                Err(d) => {
                    eprintln!("{}", d.render(&source));
                    eprintln!("\n✗ {name} 渲染失败");
                    Ok(ExitCode::from(1))
                }
            }
        }
        Command::Examples => {
            println!("内置示例（用 `render --example <编号> -o out.png` 渲染）：\n");
            for e in examples::EXAMPLES {
                println!("  {}  {:<10} {}", e.id, e.title, e.desc);
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Bench {
            file,
            example,
            frames,
            width,
            height,
            ss,
            time,
            dt,
            dry_run,
        } => {
            let (name, source) = load_source(file.as_deref(), example.as_deref())?;
            let compiled = match fragforge::compile(&source) {
                Ok(c) => c,
                Err(d) => {
                    eprintln!("{}", d.render(&source));
                    return Ok(ExitCode::from(1));
                }
            };
            let info = match fragforge::check(&source) {
                Ok(i) => i,
                Err(d) => {
                    eprintln!("{}", d.render(&source));
                    return Ok(ExitCode::from(1));
                }
            };
            print_check_ok(&name, &info);
            if dry_run {
                return Ok(ExitCode::SUCCESS);
            }
            let frames = frames.max(1);
            let opts0 = RenderOptions {
                width,
                height,
                ss,
                time,
                mouse: [0.5, 0.5],
            };
            // 预热一帧（不打印）
            fragforge::render_compiled(&compiled, &opts0)
                .map_err(|e| format!("渲染失败：{}", fragforge::diag_from_render_error(&source, &e).render(&source)))?;
            let t_all = Instant::now();
            let mut best = f32::MAX;
            let mut last = None;
            for f in 0..frames {
                let opts = RenderOptions {
                    time: time + f as f32 * dt,
                    ..opts0.clone()
                };
                let img = fragforge::render_compiled(&compiled, &opts).map_err(|e| {
                    format!(
                        "渲染失败：{}",
                        fragforge::diag_from_render_error(&source, &e).render(&source)
                    )
                })?;
                best = best.min(img.elapsed_ms);
                last = Some(img);
            }
            let total = t_all.elapsed().as_secs_f32() * 1000.0;
            let total_samples = opts0.samples() * frames as u64;
            let fps = 1000.0 / (total / frames as f32);
            println!(
                "基准：{name}  {}×{}  超采样 {ss}×{ss}  {frames} 帧",
                width, height
            );
            println!(
                "  总耗时 {:.1} ms，平均 {:.1} ms/帧，最快 {:.1} ms/帧，约 {:.1} fps",
                total,
                total / frames as f32,
                best,
                fps
            );
            println!(
                "  采样 {:.2} M 次，吞吐 {:.1} M 样本/秒",
                total_samples as f64 / 1e6,
                total_samples as f64 / 1e6 / (total as f64 / 1000.0)
            );
            if let Some(img) = last {
                let i = ((img.height / 2 * img.width + img.width / 2) * 4) as usize;
                println!(
                    "  末帧中心像素 RGBA = ({}, {}, {}, {})",
                    img.rgba[i],
                    img.rgba[i + 1],
                    img.rgba[i + 2],
                    img.rgba[i + 3]
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Icon { dir } => {
            let big = fragforge::icon::generate_assets(&dir).map_err(|e| format!("{e}"))?;
            println!(
                "✓ 已生成图标到 {}：icon.png ({}×{})、icon.ico（16/24/32/48/64/128/256 多尺寸）、icon_128.rgba",
                dir.display(),
                big.width,
                big.height
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn print_check_ok(name: &str, info: &CheckInfo) {
    println!("✓ {name} 检查通过");
    println!(
        "  字节码指令 {} 条 | 用户函数 {} 个 | 全局槽位 {} 个 | 求值栈峰值 {} | poly 顶点表 {} 个 | 探测求值 {:.2} ms",
        info.instructions,
        info.user_functions,
        info.globals,
        info.max_depth,
        info.poly_lists,
        info.probe_ms
    );
}

/// 读取待处理的源码：`--example` 优先，其次文件路径；都没有则报用法错误。
fn load_source(file: Option<&Path>, example: Option<&str>) -> Result<(String, String), String> {
    if let Some(id) = example {
        let ex = examples::find(id)
            .ok_or_else(|| format!("没有编号为 `{id}` 的内置示例（运行 `fragforge-cli examples` 查看全部）"))?;
        return Ok((format!("示例 {} {}", ex.id, ex.title), ex.source.to_string()));
    }
    let Some(path) = file else {
        return Err("需要指定源码文件（.sf），或使用 --example <编号> 选择内置示例".to_string());
    };
    let source = std::fs::read_to_string(path)
        .map_err(|e| format!("无法读取 {}：{e}", path.display()))?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok((name, source))
}