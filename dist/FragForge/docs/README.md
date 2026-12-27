# FragForge Studio · shaderFunc 片元着色语言与可视化软件

FragForge 是一个用 Rust 写的**片元着色语言工具链**：自研语言 **shaderFunc**（`.sf` 文件）+ 编译器（三遍编译 → 栈式字节码）+ 内置 61 个函数的运行时 + 纯 CPU 逐像素软件渲染器，以及一个基于 egui 0.38 的桌面可视化软件 **FragForge Studio**（语法高亮编辑器 + 实时预览）和一个命令行工具 `fragforge-cli`。

灵感来自「geoFunc」式的“小型专用语言 + 内置函数库 + 可视化”思路：语言只保留 `let` / `def` 和表达式，内置函数覆盖数学、向量、颜色、噪声与 SDF 图形，写几行就能出画；语法/类型错误与运行时错误全部是中文，带行列、插入符或出错像素坐标。

## 一键运行

```
dist\FragForge\fragforge.exe                 # 打开可视化软件（默认载入示例 01）
dist\FragForge\fragforge.exe examples\03_sdf_badge.sf   # 直接打开某个 .sf 文件
dist\FragForge\fragforge.exe --example 07    # 直接打开某个内置示例
dist\FragForge\fragforge-cli.exe render --example 04 -o sunset.png --width 1280 --height 720 --ss 2 --time 1.5
```

Windows 版本已内嵌图标（`build.rs` 通过 winresource 写入 `assets/icon.ico`），无需安装任何运行库。

## 界面（FragForge Studio）

- **顶栏**：运行（`F5` / `Ctrl+Enter`）、播放/暂停（`Space`，非编辑状态）、导出 PNG、另存为（`Ctrl+Shift+S`）、保存（`Ctrl+S`）、打开（`Ctrl+O`，也可把 `.sf` 文件拖进窗口）、当前来源名（示例名 / 文件名 / “自定义代码”）。
- **左侧编辑器**：带行号的语法高亮（注释、`#hex` 颜色、数字、`let`/`def` 关键字、uniform、常量、内置函数、用户函数、运算符与标点），支持撤销重做；改动后即时重新编译并刷新预览；有错误时在编辑器下方显示错误面板（中文信息 + 行列 + 源码片段 + `^^^` 插入符 + 复制按钮），并把出错行标红。
- **中央预览**：实时画面 + 工具条——分辨率（480×270 / 640×360 / 960×540 / 1280×720 / 1920×1080）、超采样（1×1 ~ 4×4）、时间 `t` 滑杆（0–20 秒）与归零；鼠标悬停在画面上时实时驱动 `mouse` uniform；右下角显示 `宽 × 高 · 渲染耗时 · 帧数`。
- **底部语言速查**：uniform、语法要点与 61 个内置函数（按数学 / 向量 / 颜色 / 噪声 / SDF 图形分类）。
- **状态栏**：编译状态、字节码指令数、全局槽位数、编译耗时、渲染耗时、`t` 与 `mouse` 当前值。
- 预览区在出错时保留上一次成功的画面并提示“代码有错误，修复后这里会显示新的画面”。

界面截图见 `shots/`：`ui_01.png`（示例 01 正常态）、`ui_07.png`（示例 07 熔融球）、`ui_err_compile.png`（编译错误：未定义函数 + 插入符定位）、`ui_err_runtime.png`（运行时错误：参数类型 + 出错像素坐标）。

## shaderFunc 语言速览

```
// 最后一条表达式就是输出颜色
let p = (uv - 0.5) * [res.x / res.y, 1.0];   // uv 左下原点 0..1；res 像素宽高；px = 1/res
let d = circle(p.rot(t * 0.5), 0.3);          // 方法语法：recv.f(a) ≡ f(recv, a)
let glow = 0.03 / (abs(d) + 0.06);
mix(#0b1026, #7c5cff + glow, fill(d, px.x))   // number→灰度，vec3→RGB，vec4→RGBA
```

- 语句只有 `let 名 = 表达式;`、`def 名(参数…) = 表达式;`，最后一条必须是不带分号的输出表达式。
- 值类型：`number` / `vec2` / `vec3` / `vec4`，自动标量广播；向量字面量 `[a, b, c]`；颜色字面量 `#RGB #RGBA #RRGGBB #RRGGBBAA`（忽略 alpha，得 `vec3`）。
- uniform：`uv` `res` `t` `mouse` `px`；常量 `pi` `tau` `e`；分量 `.x/.y/.z/.w` 或 `.r/.g/.b/.a`（不可混用），支持重排如 `p.yx`。
- 运算符：`+ - * / % **`（`**` 右结合且比一元负号紧）、比较（仅标量）、`&& || !`、三元 `?:`（两个分支都会求值）、一元 `-`；`%` 是 fmod，`mod()` 是 floor 取模。
- 函数可递归、可互相调用、可前向引用，可覆盖同名内置；`poly(p, pts)` 的顶点表是唯一的嵌套列表常量。
- 61 个内置函数：数学 33（`sin…smax`）、向量 10（`vec2…rot`）、颜色 3（`hsv luma palette`）、噪声 5（`random random2 noise fbm voronoi`）、SDF 图形 10（`circle ring box roundBox segment poly star heart fill stroke`）。

完整说明见 [`docs/语言参考.md`](docs/语言参考.md)（含 61 个内置函数的签名表与错误示例）。

## 内置示例（12 个）

| 编号 | 文件 | 内容 | 主要特性 |
| --- | --- | --- | --- |
| 01 | `examples/01_hello.sf` | 渐变与圆 | `mix`、`circle`、`fill`、`smoothstep` |
| 02 | `examples/02_plasma.sf` | 流动等离子 | `sin`/`fbm` 叠加、`t` 动画 |
| 03 | `examples/03_sdf_badge.sf` | SDF 徽章 | `roundBox` `star` `ring` `heart` `poly` `stroke` |
| 04 | `examples/04_sunset_clouds.sf` | 日落云海 | 多层 `fbm` 云、`palette` |
| 05 | `examples/05_kaleidoscope.sf` | 万花筒 | `rot`、对称折叠、`hsv` |
| 06 | `examples/06_voronoi_cells.sf` | Voronoi 细胞 | `voronoi` 的 F1/F2/细胞随机色 |
| 07 | `examples/07_metaballs.sf` | 熔融球 | `smin` 平滑并集 + 法线光照 |
| 08 | `examples/08_palette_flow.sf` | 调色板流体 | `palette`、域扭曲 |
| 09 | `examples/09_starfield.sf` | 星空极光 | `random` 星点、极光光带、`fbm` |
| 10 | `examples/10_heart_pulse.sf` | 心跳 | `heart` SDF、脉冲动画 |
| 11 | `examples/11_op_art.sf` | 欧普艺术 | 周期条纹、`smoothstep`、`rot` |
| 12 | `examples/12_mouse_light.sf` | 鼠标手电筒 | `mouse` uniform、光锥与衰减 |

渲染结果（640×360，`t=1.2`，10 号 `t=0.1`）见 `shots/ex_01.png` … `shots/ex_12.png`。

## 命令行 `fragforge-cli`

| 子命令 | 作用 | 示例 |
| --- | --- | --- |
| `check [FILE] [--example ID]` | 语法/类型检查 + 探测求值，打印指令数、函数数、全局槽、栈峰值、poly 表数 | `fragforge-cli check examples/03_sdf_badge.sf` |
| `render [FILE] [--example ID] -o OUT.png` | 渲染 PNG；`--width --height --time --ss 1..4 --mouse X Y` | `fragforge-cli render --example 07 -o bal.png --width 1280 --height 720 --ss 2 --time 1.5` |
| `examples` | 列出 12 个内置示例 | `fragforge-cli examples` |
| `bench [FILE] [--example ID]` | 连续渲染多帧报告平均/最快耗时、fps、样本吞吐 | `fragforge-cli bench --example 06 --width 960 --height 540 --frames 30` |
| `icon --dir assets` | 用 shaderFunc 自身画程序图标，输出 `icon.png` / `icon.ico` / `icon_128.rgba` | `fragforge-cli icon --dir assets` |

出错时退出码非 0，并打印与 GUI 相同的中文诊断（含 `^^^` 定位或像素坐标）。

## 从源码构建与测试

需要 Rust 稳定版工具链（edition 2024）。依赖：`eframe 0.38.1`（glow 后端）、`image 0.25`、`rayon 1.12`、`clap 4`、`rfd 0.18`、`anyhow`，构建期 `winresource`（嵌入 `.ico`）。仓库自带 `.cargo/config.toml`（rsproxy 镜像）。

```powershell
cargo test            # 56 个测试：库 53（词法/语法/值/内置/编译/渲染/示例/图标）+ GUI 高亮 3
cargo build --release # 产出 target\release\fragforge.exe 与 target\release\fragforge-cli.exe
cargo run --bin fragforge -- --example 03
cargo run --bin fragforge-cli -- bench --example 03 --frames 30
```

实测（本机，release，640×360，超采样 1×1）：示例 03 平均约 74 ms/帧（约 13.5 fps，3.1 M 样本/秒）；debug 版各示例 68–152 ms/帧。渲染按行用 rayon 并行，耗时主要花在单像素的求值上。

项目结构：

```
src/lexer.rs       词法分析（Token、Span、#hex 颜色、注释）
src/ast.rs         抽象语法树与运算符优先级
src/parser.rs      递归下降 + Pratt 表达式解析
src/value.rs       Val（number/vec2/vec3/vec4）与逐分量运算、广播
src/builtins.rs    61 个内置函数（元数据 + 求值）
src/procedural.rs  噪声/随机/Voronoi 的底层实现
src/bytecode.rs    指令集定义
src/compiler.rs    三遍编译：登记 → main → 各函数；常量折叠；中文诊断
src/render.rs      VM 求值 + 逐像素软件渲染（rayon、超采样、PNG）
src/lib.rs         对外 API：compile / check / probe / render / render_compiled / Diag
src/examples.rs    内置 12 个示例（include_str!）
src/icon.rs        用 shaderFunc 画图标并导出 png/ico/rgba
src/bin/fragforge-cli.rs  命令行工具
src/main.rs + src/gui/{app,theme,highlight}.rs   FragForge Studio
examples/          12 个 .sf 示例
docs/语言参考.md    语言参考手册
assets/            icon.png / icon.ico / icon_128.rgba
shots/             界面与示例渲染截图
```

## 图标

图标本身也是一段 shaderFunc 程序（`src/icon.rs` 中的 `ICON_SOURCE`）：圆角方底、彩虹环（`hsv(atan2 / tau + 0.62, …)`）、旋转 45° 的白色圆角菱形与中心紫点，输出预乘 alpha 的 `vec4` 裁出透明圆角。修改后用 `fragforge-cli icon --dir assets` 重新生成，再 `cargo build --release` 让 `build.rs` 重新嵌入。

## 备注

- 渲染是纯 CPU 的确定性软件渲染，不依赖 GPU 驱动；同一源码、同一分辨率与 `t` 输出一致。
- 开发过程中的临时文件都放在项目内 `.tmp/`（已加入 `.gitignore`）。