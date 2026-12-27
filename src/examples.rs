//! 内置示例：随二进制打包的 shaderFunc 源码（来自仓库里的 `examples/*.sf`）。

/// 一个内置示例。
pub struct Example {
    /// 两位数字编号（"01".."12"），命令行 `--example 03` 与界面下拉框都用它
    pub id: &'static str,
    pub title: &'static str,
    /// 一句话说明演示了哪些语言特性
    pub desc: &'static str,
    pub source: &'static str,
}

macro_rules! ex {
    ($id:literal, $title:literal, $desc:literal, $file:literal) => {
        Example {
            id: $id,
            title: $title,
            desc: $desc,
            source: include_str!(concat!("../examples/", $file)),
        }
    };
}

pub static EXAMPLES: &[Example] = &[
    ex!("01", "渐变与圆", "入门：let、颜色字面量、uv、fill 抗锯齿、hsv、mix、时间 t", "01_hello.sf"),
    ex!("02", "流动等离子", "多层正弦波叠加 + 余弦调色板 palette", "02_plasma.sf"),
    ex!("03", "SDF 徽章", "圆角矩形 / 星 / 圆环 / 心形 / 多边形与描边 stroke", "03_sdf_badge.sf"),
    ex!("04", "日落云海", "fbm 分形噪声做云与海面，SDF 太阳 + 倒影", "04_sunset_clouds.sf"),
    ex!("05", "万花筒", "极坐标、atan2、mod 扇形镜像、余弦调色板", "05_kaleidoscope.sf"),
    ex!("06", "Voronoi 细胞", "voronoi 细胞随机着色 + fbm 域扭曲 + 霓虹边界", "06_voronoi_cells.sf"),
    ex!("07", "熔融球", "smin 平滑并集、边缘亮环、外发光", "07_metaballs.sf"),
    ex!("08", "调色板流体", "双 fbm 域扭曲 + 余弦调色板", "08_palette_flow.sf"),
    ex!("09", "星空极光", "random2 哈希星点 + fbm 极光帘幕", "09_starfield.sf"),
    ex!("10", "心跳", "心形 SDF 节拍动画 + 同心脉冲环", "10_heart_pulse.sf"),
    ex!("11", "欧普艺术", "平铺、方法调用 p.rot()、三元表达式交替条纹", "11_op_art.sf"),
    ex!("12", "鼠标手电筒", "用 mouse uniform 做交互光斑", "12_mouse_light.sf"),
];

/// 按编号查找内置示例（`"03"` 与 `"3"` 等价）。
pub fn find(id: &str) -> Option<&'static Example> {
    let key = id.trim().trim_start_matches('0');
    if key.is_empty() && id.trim() != "0" {
        return None;
    }
    EXAMPLES.iter().find(|e| e.id.trim_start_matches('0') == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_findable() {
        let mut ids: Vec<&str> = EXAMPLES.iter().map(|e| e.id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert!(find("03").is_some());
        assert!(find("3").is_some());
        assert!(find("12").is_some());
        assert!(find("99").is_none());
        assert!(find("").is_none());
    }

    #[test]
    fn every_example_compiles_and_passes_probe() {
        for e in EXAMPLES {
            let info = crate::check(e.source)
                .unwrap_or_else(|d| panic!("示例 {} 校验失败：\n{}", e.id, d.render(e.source)));
            assert!(info.instructions > 0, "示例 {} 没有指令", e.id);
        }
    }

    #[test]
    fn every_example_renders_at_small_size() {
        let opts = crate::RenderOptions {
            width: 64,
            height: 36,
            ss: 1,
            time: 0.7,
            mouse: [0.4, 0.6],
        };
        for e in EXAMPLES {
            let img = crate::render(e.source, &opts)
                .unwrap_or_else(|d| panic!("示例 {} 渲染失败：\n{}", e.id, d.render(e.source)));
            assert_eq!(img.rgba.len(), 64 * 36 * 4);
            // 画面不能是全黑或纯单色（至少要有变化）
            let first = &img.rgba[0..4];
            let varied = img.rgba.chunks(4).any(|p| p != first);
            assert!(varied, "示例 {} 渲染结果没有变化", e.id);
        }
    }
}