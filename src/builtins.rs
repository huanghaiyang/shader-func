//! shaderFunc 内置函数表：数学、向量、颜色、噪声、SDF 图形与遮罩。
//!
//! 每个内置函数都登记了：名字、类别、签名、中文说明与允许的参数个数（重载）。
//! 编译器在编译期按 `arities` 做参数个数检查，解释器运行时再做动态类型检查。

use crate::procedural::*;
use crate::value::Val;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    // 数学（逐分量一元）
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Exp,
    Log,
    Log2,
    Sqrt,
    Abs,
    Sign,
    Floor,
    Ceil,
    Fract,
    Round,
    Trunc,
    Radians,
    Degrees,
    // 数学（二元 / 三元，支持广播）
    Atan2,
    Pow,
    Mod,
    Min,
    Max,
    Step,
    Clamp,
    Mix,
    Smoothstep,
    SMin,
    SMax,
    // 向量
    Vec2,
    Vec3,
    Vec4,
    Length,
    Distance,
    Dot,
    Cross,
    Normalize,
    Reflect,
    Rot,
    // 颜色
    Hsv,
    Luma,
    Palette,
    // 噪声与随机
    Random,
    Random2,
    Noise,
    Fbm,
    Voronoi,
    // SDF 图形与遮罩
    Circle,
    Ring,
    Box2,
    RoundBox,
    Segment,
    Poly,
    Star,
    Heart,
    Fill,
    Stroke,
}

pub struct BuiltinInfo {
    pub id: Builtin,
    pub name: &'static str,
    pub category: &'static str,
    /// 签名（用于速查表与文档）。
    pub sig: &'static str,
    /// 中文说明。
    pub doc: &'static str,
    /// 允许的参数个数。
    pub arities: &'static [u8],
}

const M: &str = "数学";
const V: &str = "向量";
const C: &str = "颜色";
const N: &str = "噪声";
const S: &str = "SDF 图形";

/// 全部内置函数（顺序必须与 [`Builtin`] 枚举声明顺序一致，见单元测试）。
pub static BUILTINS: &[BuiltinInfo] = &[
    BuiltinInfo { id: Builtin::Sin, name: "sin", category: M, sig: "sin(x)", doc: "正弦（弧度），逐分量，支持 number / vec2 / vec3 / vec4", arities: &[1] },
    BuiltinInfo { id: Builtin::Cos, name: "cos", category: M, sig: "cos(x)", doc: "余弦（弧度），逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Tan, name: "tan", category: M, sig: "tan(x)", doc: "正切（弧度），逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Asin, name: "asin", category: M, sig: "asin(x)", doc: "反正弦，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Acos, name: "acos", category: M, sig: "acos(x)", doc: "反余弦，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Atan, name: "atan", category: M, sig: "atan(x)", doc: "反正切，逐分量（两参数版本请用 atan2）", arities: &[1] },
    BuiltinInfo { id: Builtin::Sinh, name: "sinh", category: M, sig: "sinh(x)", doc: "双曲正弦，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Cosh, name: "cosh", category: M, sig: "cosh(x)", doc: "双曲余弦，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Tanh, name: "tanh", category: M, sig: "tanh(x)", doc: "双曲正切，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Exp, name: "exp", category: M, sig: "exp(x)", doc: "自然指数 e^x，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Log, name: "log", category: M, sig: "log(x)", doc: "自然对数，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Log2, name: "log2", category: M, sig: "log2(x)", doc: "以 2 为底的对数，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Sqrt, name: "sqrt", category: M, sig: "sqrt(x)", doc: "平方根，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Abs, name: "abs", category: M, sig: "abs(x)", doc: "绝对值，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Sign, name: "sign", category: M, sig: "sign(x)", doc: "符号：正数 1、负数 -1、零 0，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Floor, name: "floor", category: M, sig: "floor(x)", doc: "向下取整，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Ceil, name: "ceil", category: M, sig: "ceil(x)", doc: "向上取整，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Fract, name: "fract", category: M, sig: "fract(x)", doc: "小数部分 x - floor(x)，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Round, name: "round", category: M, sig: "round(x)", doc: "四舍五入到最近整数，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Trunc, name: "trunc", category: M, sig: "trunc(x)", doc: "向零取整，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Radians, name: "radians", category: M, sig: "radians(x)", doc: "角度转弧度，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Degrees, name: "degrees", category: M, sig: "degrees(x)", doc: "弧度转角度，逐分量", arities: &[1] },
    BuiltinInfo { id: Builtin::Atan2, name: "atan2", category: M, sig: "atan2(y, x)", doc: "四象限反正切（弧度，-π..π），支持广播", arities: &[2] },
    BuiltinInfo { id: Builtin::Pow, name: "pow", category: M, sig: "pow(a, b)", doc: "幂运算 a^b，支持广播（同 `**` 运算符）", arities: &[2] },
    BuiltinInfo { id: Builtin::Mod, name: "mod", category: M, sig: "mod(x, y)", doc: "向下取模 x - y*floor(x/y)（y 的符号决定结果范围），支持广播", arities: &[2] },
    BuiltinInfo { id: Builtin::Min, name: "min", category: M, sig: "min(a, b)", doc: "较小值，逐分量，支持标量广播", arities: &[2] },
    BuiltinInfo { id: Builtin::Max, name: "max", category: M, sig: "max(a, b)", doc: "较大值，逐分量，支持标量广播", arities: &[2] },
    BuiltinInfo { id: Builtin::Step, name: "step", category: M, sig: "step(edge, x)", doc: "阶跃：x < edge 时为 0，否则为 1，支持广播", arities: &[2] },
    BuiltinInfo { id: Builtin::Clamp, name: "clamp", category: M, sig: "clamp(x, lo, hi)", doc: "把 x 限制在 [lo, hi] 内，支持广播", arities: &[3] },
    BuiltinInfo { id: Builtin::Mix, name: "mix", category: M, sig: "mix(a, b, t)", doc: "线性插值 a + (b - a) * t，支持广播（t 可超出 0..1 做外插）", arities: &[3] },
    BuiltinInfo { id: Builtin::Smoothstep, name: "smoothstep", category: M, sig: "smoothstep(e0, e1, x)", doc: "平滑阶跃：x<=e0 为 0，x>=e1 为 1，中间用 3t²-2t³，支持广播", arities: &[3] },
    BuiltinInfo { id: Builtin::SMin, name: "smin", category: M, sig: "smin(a, b, k)", doc: "平滑最小值（SDF 平滑并集），k 为融合半径，支持广播", arities: &[3] },
    BuiltinInfo { id: Builtin::SMax, name: "smax", category: M, sig: "smax(a, b, k)", doc: "平滑最大值（SDF 平滑交集），k 为融合半径，支持广播", arities: &[3] },
    BuiltinInfo { id: Builtin::Vec2, name: "vec2", category: V, sig: "vec2(x) | vec2(x, y)", doc: "构造 vec2：单参数时数字展开为 (x,x)、向量截取前两个分量；双数字参数为 (x,y)", arities: &[1, 2] },
    BuiltinInfo { id: Builtin::Vec3, name: "vec3", category: V, sig: "vec3(x) | vec3(x, y, z) | vec3(v2, z) | vec3(x, v2)", doc: "构造 vec3：vec3(数字) 展开为 (x,x,x)；vec3(vec2) 补 0；vec3(vec2, z) 拼接", arities: &[1, 2, 3] },
    BuiltinInfo { id: Builtin::Vec4, name: "vec4", category: V, sig: "vec4(x) | vec4(v3, a) | vec4(v2, b, a) | vec4(x, y, z, w)", doc: "构造 vec4：vec4(vec3) 的 alpha 默认 1；vec4(vec2) 为 (x,y,0,1)；也支持 (vec2,vec2)", arities: &[1, 2, 3, 4] },
    BuiltinInfo { id: Builtin::Length, name: "length", category: V, sig: "length(v)", doc: "向量长度（任意维度）", arities: &[1] },
    BuiltinInfo { id: Builtin::Distance, name: "distance", category: V, sig: "distance(a, b)", doc: "两点距离，两个参数维度必须相同", arities: &[2] },
    BuiltinInfo { id: Builtin::Dot, name: "dot", category: V, sig: "dot(a, b)", doc: "点积，两个参数维度必须相同", arities: &[2] },
    BuiltinInfo { id: Builtin::Cross, name: "cross", category: V, sig: "cross(a, b)", doc: "三维叉积（两个参数都是 vec3）", arities: &[2] },
    BuiltinInfo { id: Builtin::Normalize, name: "normalize", category: V, sig: "normalize(v)", doc: "单位化（零向量返回零向量）", arities: &[1] },
    BuiltinInfo { id: Builtin::Reflect, name: "reflect", category: V, sig: "reflect(i, n)", doc: "反射向量 i - 2*dot(n,i)*n", arities: &[2] },
    BuiltinInfo { id: Builtin::Rot, name: "rot", category: V, sig: "rot(p, a)", doc: "把 vec2 逆时针旋转弧度 a（p.rot(a) 亦可）", arities: &[2] },
    BuiltinInfo { id: Builtin::Hsv, name: "hsv", category: C, sig: "hsv(h, s, v) | hsv(vec3)", doc: "HSV 转 RGB：h 以圈为单位（0..1 自动回绕），s / v 一般取 0..1，返回 vec3", arities: &[1, 3] },
    BuiltinInfo { id: Builtin::Luma, name: "luma", category: C, sig: "luma(c)", doc: "感知亮度 0.2126R + 0.7152G + 0.0722B（接受 number / vec3 / vec4）", arities: &[1] },
    BuiltinInfo { id: Builtin::Palette, name: "palette", category: C, sig: "palette(t, a, b, c, d)", doc: "余弦调色板 a + b*cos(2π*(c*t + d))；a/b/c/d 为 vec3（或 number 广播），t 为 number 或 vec3", arities: &[5] },
    BuiltinInfo { id: Builtin::Random, name: "random", category: N, sig: "random(x)", doc: "由数字 / vec2 / vec3 得到稳定的 [0,1) 随机数（无平滑，适合做逐格随机）", arities: &[1] },
    BuiltinInfo { id: Builtin::Random2, name: "random2", category: N, sig: "random2(p)", doc: "由数字 / vec2 / vec3 得到两个独立随机数 vec2（各分量 [0,1)）", arities: &[1] },
    BuiltinInfo { id: Builtin::Noise, name: "noise", category: N, sig: "noise(x)", doc: "平滑值噪声，范围 0..1：number 走 1D、vec2 走 2D、vec3 走 3D", arities: &[1] },
    BuiltinInfo { id: Builtin::Fbm, name: "fbm", category: N, sig: "fbm(p, octaves) | fbm(p, octaves, lacunarity, gain)", doc: "分形噪声（多个倍频叠加后归一化到 0..1）；p 可为 number / vec2 / vec3，默认 lacunarity=2、gain=0.5", arities: &[2, 4] },
    BuiltinInfo { id: Builtin::Voronoi, name: "voronoi", category: N, sig: "voronoi(p)", doc: "二维 Voronoi 细胞：返回 vec3(F1 最近距离, F2 次近距离, 细胞随机值 0..1)", arities: &[1] },
    BuiltinInfo { id: Builtin::Circle, name: "circle", category: S, sig: "circle(p, r)", doc: "圆的有符号距离 |p| - r（内部为负）；用 fill(d, w) 转成覆盖度", arities: &[2] },
    BuiltinInfo { id: Builtin::Ring, name: "ring", category: S, sig: "ring(p, r, w)", doc: "圆环（环带）有符号距离 ||p| - r| - w，w 为环带半宽", arities: &[3] },
    BuiltinInfo { id: Builtin::Box2, name: "box", category: S, sig: "box(p, half)", doc: "以原点为中心的矩形 SDF，half 为 vec2(半宽, 半高) 或 number（正方形）", arities: &[2] },
    BuiltinInfo { id: Builtin::RoundBox, name: "roundBox", category: S, sig: "roundBox(p, half, r)", doc: "圆角矩形 SDF，r 为圆角半径", arities: &[3] },
    BuiltinInfo { id: Builtin::Segment, name: "segment", category: S, sig: "segment(p, a, b)", doc: "点 p 到线段 ab 的距离（胶囊形 SDF 的骨架）", arities: &[3] },
    BuiltinInfo { id: Builtin::Poly, name: "poly", category: S, sig: "poly(p, pts)", doc: "多边形 SDF；pts 必须是常量顶点表 [[x,y], ...]（至少 3 个点，顺时针/逆时针均可）", arities: &[2] },
    BuiltinInfo { id: Builtin::Star, name: "star", category: S, sig: "star(p, r, n, m)", doc: "n 角星 SDF：r 为外接圆半径，n 为角数，m 为内径比例（2..n，越大越饱满）", arities: &[4] },
    BuiltinInfo { id: Builtin::Heart, name: "heart", category: S, sig: "heart(p, s)", doc: "心形 SDF：中心在原点，s 为缩放（约等于心形半宽）", arities: &[2] },
    BuiltinInfo { id: Builtin::Fill, name: "fill", category: S, sig: "fill(d, w)", doc: "由距离得到填充覆盖度：内部 1、外部 0，w 为边缘抗锯齿半宽（常用 px.x）", arities: &[2] },
    BuiltinInfo { id: Builtin::Stroke, name: "stroke", category: S, sig: "stroke(d, w)", doc: "由距离得到描边覆盖度：|d| < w 处为 1，向外平滑衰减", arities: &[2] },
];

/// 按名字查找内置函数。
pub fn lookup(name: &str) -> Option<&'static BuiltinInfo> {
    BUILTINS.iter().find(|b| b.name == name)
}

/// 按指令里的下标取内置函数信息。
pub fn info_by_index(index: u16) -> &'static BuiltinInfo {
    &BUILTINS[index as usize]
}

// ── 参数校验小工具 ──────────────────────────────────────────────────────

fn num_arg(v: &Val, fname: &str, arg: &str) -> Result<f32, String> {
    if v.n == 1 {
        Ok(v.v[0])
    } else {
        Err(format!(
            "{fname} 的参数 {arg} 必须是 number，实际是 {}",
            v.type_name()
        ))
    }
}

fn vec2_arg(v: &Val, fname: &str, arg: &str) -> Result<[f32; 2], String> {
    v.as_vec2().ok_or_else(|| {
        format!(
            "{fname} 的参数 {arg} 必须是 vec2，实际是 {}",
            v.type_name()
        )
    })
}

fn vec3_arg(v: &Val, fname: &str, arg: &str) -> Result<[f32; 3], String> {
    if v.n == 3 {
        Ok([v.v[0], v.v[1], v.v[2]])
    } else {
        Err(format!(
            "{fname} 的参数 {arg} 必须是 vec3，实际是 {}",
            v.type_name()
        ))
    }
}

/// 二元逐分量运算，支持标量广播。
fn b2(a: Val, b: Val, f: impl Fn(f32, f32) -> f32, fname: &str) -> Result<Val, String> {
    if a.n == b.n {
        let mut v = [0.0f32; 4];
        for i in 0..a.n as usize {
            v[i] = f(a.v[i], b.v[i]);
        }
        Ok(Val { v, n: a.n })
    } else if a.n == 1 {
        Ok(b.map(|y| f(a.v[0], y)))
    } else if b.n == 1 {
        Ok(a.map(|x| f(x, b.v[0])))
    } else {
        Err(format!(
            "{fname} 的两个参数维度不匹配：{} 与 {}（number 会自动广播）",
            a.type_name(),
            b.type_name()
        ))
    }
}

/// 三元逐分量运算，支持标量广播。
fn b3(
    a: Val,
    b: Val,
    c: Val,
    f: impl Fn(f32, f32, f32) -> f32,
    fname: &str,
) -> Result<Val, String> {
    let mut n = 1u8;
    for v in [&a, &b, &c] {
        if v.n != 1 {
            if n == 1 {
                n = v.n;
            } else if n != v.n {
                return Err(format!(
                    "{fname} 的参数维度不一致：{} 与 {}（number 会自动广播）",
                    Val { v: [0.0; 4], n }.type_name(),
                    v.type_name()
                ));
            }
        }
    }
    let mut out = [0.0f32; 4];
    for i in 0..n as usize {
        let g = |v: &Val| if v.n == 1 { v.v[0] } else { v.v[i] };
        out[i] = f(g(&a), g(&b), g(&c));
    }
    Ok(Val { v: out, n })
}

fn vec_len(v: &Val) -> f32 {
    let mut s = 0.0f32;
    for &c in v.comps() {
        s += c * c;
    }
    s.sqrt()
}

fn make_vec2(args: &[Val]) -> Result<Val, String> {
    if args.len() == 1 {
        let a = &args[0];
        Ok(match a.n {
            1 => Val::vec2(a.v[0], a.v[0]),
            2 | 3 | 4 => Val::vec2(a.v[0], a.v[1]),
            _ => unreachable!(),
        })
    } else {
        let x = num_arg(&args[0], "vec2", "1")?;
        let y = num_arg(&args[1], "vec2", "2")?;
        Ok(Val::vec2(x, y))
    }
}

fn make_vec3(args: &[Val]) -> Result<Val, String> {
    match args.len() {
        1 => {
            let a = &args[0];
            Ok(match a.n {
                1 => Val::vec3(a.v[0], a.v[0], a.v[0]),
                2 => Val::vec3(a.v[0], a.v[1], 0.0),
                3 | 4 => Val::vec3(a.v[0], a.v[1], a.v[2]),
                _ => unreachable!(),
            })
        }
        2 => {
            let (a, b) = (&args[0], &args[1]);
            match (a.n, b.n) {
                (2, 1) => Ok(Val::vec3(a.v[0], a.v[1], b.v[0])),
                (1, 2) => Ok(Val::vec3(a.v[0], b.v[0], b.v[1])),
                _ => Err(format!(
                    "vec3 的两个参数应为 (vec2, number) 或 (number, vec2)，实际是 ({}, {})",
                    a.type_name(),
                    b.type_name()
                )),
            }
        }
        _ => {
            let x = num_arg(&args[0], "vec3", "1")?;
            let y = num_arg(&args[1], "vec3", "2")?;
            let z = num_arg(&args[2], "vec3", "3")?;
            Ok(Val::vec3(x, y, z))
        }
    }
}

fn make_vec4(args: &[Val]) -> Result<Val, String> {
    match args.len() {
        1 => {
            let a = &args[0];
            Ok(match a.n {
                1 => Val::vec4(a.v[0], a.v[0], a.v[0], a.v[0]),
                2 => Val::vec4(a.v[0], a.v[1], 0.0, 1.0),
                3 => Val::vec4(a.v[0], a.v[1], a.v[2], 1.0),
                _ => Val::vec4(a.v[0], a.v[1], a.v[2], a.v[3]),
            })
        }
        2 => {
            let (a, b) = (&args[0], &args[1]);
            match (a.n, b.n) {
                (3, 1) => Ok(Val::vec4(a.v[0], a.v[1], a.v[2], b.v[0])),
                (2, 2) => Ok(Val::vec4(a.v[0], a.v[1], b.v[0], b.v[1])),
                (1, 3) => Ok(Val::vec4(a.v[0], b.v[0], b.v[1], b.v[2])),
                _ => Err(format!(
                    "vec4 的两个参数应为 (vec3, number)、(vec2, vec2) 或 (number, vec3)，实际是 ({}, {})",
                    a.type_name(),
                    b.type_name()
                )),
            }
        }
        3 => {
            let (a, b, c) = (&args[0], &args[1], &args[2]);
            match (a.n, b.n, c.n) {
                (2, 1, 1) => Ok(Val::vec4(a.v[0], a.v[1], b.v[0], c.v[0])),
                _ => Err(format!(
                    "vec4 的三个参数只支持 (vec2, number, number)，实际是 ({}, {}, {})",
                    a.type_name(),
                    b.type_name(),
                    c.type_name()
                )),
            }
        }
        _ => {
            let x = num_arg(&args[0], "vec4", "1")?;
            let y = num_arg(&args[1], "vec4", "2")?;
            let z = num_arg(&args[2], "vec4", "3")?;
            let w = num_arg(&args[3], "vec4", "4")?;
            Ok(Val::vec4(x, y, z, w))
        }
    }
}

// ── 求值 ────────────────────────────────────────────────────────────────

/// 执行一次内置函数调用。`args` 的个数已经由编译期按 `arities` 校验过。
pub fn eval(info: &BuiltinInfo, args: &[Val]) -> Result<Val, String> {
    let name = info.name;
    match info.id {
        // 逐分量一元数学
        Builtin::Sin => Ok(args[0].map(f32::sin)),
        Builtin::Cos => Ok(args[0].map(f32::cos)),
        Builtin::Tan => Ok(args[0].map(f32::tan)),
        Builtin::Asin => Ok(args[0].map(f32::asin)),
        Builtin::Acos => Ok(args[0].map(f32::acos)),
        Builtin::Atan => Ok(args[0].map(f32::atan)),
        Builtin::Sinh => Ok(args[0].map(f32::sinh)),
        Builtin::Cosh => Ok(args[0].map(f32::cosh)),
        Builtin::Tanh => Ok(args[0].map(f32::tanh)),
        Builtin::Exp => Ok(args[0].map(f32::exp)),
        Builtin::Log => Ok(args[0].map(f32::ln)),
        Builtin::Log2 => Ok(args[0].map(f32::log2)),
        Builtin::Sqrt => Ok(args[0].map(f32::sqrt)),
        Builtin::Abs => Ok(args[0].map(f32::abs)),
        Builtin::Sign => Ok(args[0].map(|x| {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        })),
        Builtin::Floor => Ok(args[0].map(f32::floor)),
        Builtin::Ceil => Ok(args[0].map(f32::ceil)),
        Builtin::Fract => Ok(args[0].map(|x| x - x.floor())),
        Builtin::Round => Ok(args[0].map(f32::round)),
        Builtin::Trunc => Ok(args[0].map(f32::trunc)),
        Builtin::Radians => Ok(args[0].map(f32::to_radians)),
        Builtin::Degrees => Ok(args[0].map(f32::to_degrees)),

        // 二元 / 三元数学（支持广播）
        Builtin::Atan2 => b2(args[0], args[1], |y, x| y.atan2(x), name),
        Builtin::Pow => b2(args[0], args[1], |a, b| a.powf(b), name),
        Builtin::Mod => b2(args[0], args[1], |x, y| x - y * (x / y).floor(), name),
        Builtin::Min => b2(args[0], args[1], |a, b| if a < b { a } else { b }, name),
        Builtin::Max => b2(args[0], args[1], |a, b| if a > b { a } else { b }, name),
        Builtin::Step => b2(args[0], args[1], |e, x| if x < e { 0.0 } else { 1.0 }, name),
        Builtin::Clamp => b3(
            args[0],
            args[1],
            args[2],
            |x, lo, hi| {
                if x < lo {
                    lo
                } else if x > hi {
                    hi
                } else {
                    x
                }
            },
            name,
        ),
        Builtin::Mix => b3(args[0], args[1], args[2], |a, b, t| a + (b - a) * t, name),
        Builtin::Smoothstep => b3(
            args[0],
            args[1],
            args[2],
            |e0, e1, x| {
                if (e1 - e0).abs() < 1e-12 {
                    if x < e0 { 0.0 } else { 1.0 }
                } else {
                    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                }
            },
            name,
        ),
        Builtin::SMin => b3(args[0], args[1], args[2], |a, b, k| smin(a, b, k), name),
        Builtin::SMax => b3(args[0], args[1], args[2], |a, b, k| smax(a, b, k), name),

        // 向量
        Builtin::Vec2 => make_vec2(args),
        Builtin::Vec3 => make_vec3(args),
        Builtin::Vec4 => make_vec4(args),
        Builtin::Length => Ok(Val::num(vec_len(&args[0]))),
        Builtin::Distance => {
            let (a, b) = (&args[0], &args[1]);
            if a.n != b.n {
                return Err(format!(
                    "distance 的两个参数维度必须相同，实际是 {} 与 {}",
                    a.type_name(),
                    b.type_name()
                ));
            }
            let mut s = 0.0f32;
            for i in 0..a.n as usize {
                let d = a.v[i] - b.v[i];
                s += d * d;
            }
            Ok(Val::num(s.sqrt()))
        }
        Builtin::Dot => {
            let (a, b) = (&args[0], &args[1]);
            if a.n != b.n {
                return Err(format!(
                    "dot 的两个参数维度必须相同，实际是 {} 与 {}",
                    a.type_name(),
                    b.type_name()
                ));
            }
            let mut s = 0.0f32;
            for i in 0..a.n as usize {
                s += a.v[i] * b.v[i];
            }
            Ok(Val::num(s))
        }
        Builtin::Cross => {
            let a = vec3_arg(&args[0], name, "1")?;
            let b = vec3_arg(&args[1], name, "2")?;
            Ok(Val::vec3(
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ))
        }
        Builtin::Normalize => {
            let a = &args[0];
            let len = vec_len(a);
            if len < 1e-12 {
                Ok(Val {
                    v: [0.0; 4],
                    n: a.n,
                })
            } else {
                Ok(a.map(|x| x / len))
            }
        }
        Builtin::Reflect => {
            let (i, nrm) = (&args[0], &args[1]);
            if i.n != nrm.n {
                return Err(format!(
                    "reflect 的两个参数维度必须相同，实际是 {} 与 {}",
                    i.type_name(),
                    nrm.type_name()
                ));
            }
            let mut d = 0.0f32;
            for k in 0..i.n as usize {
                d += nrm.v[k] * i.v[k];
            }
            Ok(i.map_idx(|k, x| x - 2.0 * d * nrm.v[k]))
        }
        Builtin::Rot => {
            let p = vec2_arg(&args[0], name, "1")?;
            let a = num_arg(&args[1], name, "2")?;
            let (s, c) = a.sin_cos();
            Ok(Val::vec2(c * p[0] - s * p[1], s * p[0] + c * p[1]))
        }

        // 颜色
        Builtin::Hsv => {
            let (h, s, v) = if args.len() == 1 {
                let c = vec3_arg(&args[0], name, "1")?;
                (c[0], c[1], c[2])
            } else {
                (
                    num_arg(&args[0], name, "1")?,
                    num_arg(&args[1], name, "2")?,
                    num_arg(&args[2], name, "3")?,
                )
            };
            let rgb = hsv_to_rgb(h, s, v);
            Ok(Val::vec3(rgb[0], rgb[1], rgb[2]))
        }
        Builtin::Luma => {
            let a = &args[0];
            if a.n == 1 {
                Ok(Val::num(a.v[0]))
            } else {
                let rgb = a
                    .as_rgb()
                    .ok_or_else(|| format!("luma 的参数应为 number / vec3 / vec4，实际是 {}", a.type_name()))?;
                Ok(Val::num(luma(rgb)))
            }
        }
        Builtin::Palette => {
            let comp = |v: &Val, arg: &str, fname: &str| -> Result<[f32; 3], String> {
                match v.n {
                    1 => Ok([v.v[0], v.v[0], v.v[0]]),
                    3 => Ok([v.v[0], v.v[1], v.v[2]]),
                    _ => Err(format!(
                        "{fname} 的参数 {arg} 应为 vec3 或 number，实际是 {}",
                        v.type_name()
                    )),
                }
            };
            let a = comp(&args[1], "a", name)?;
            let b = comp(&args[2], "b", name)?;
            let c = comp(&args[3], "c", name)?;
            let d = comp(&args[4], "d", name)?;
            let t = &args[0];
            let tv = match t.n {
                1 => [t.v[0], t.v[0], t.v[0]],
                3 => [t.v[0], t.v[1], t.v[2]],
                _ => {
                    return Err(format!(
                        "palette 的参数 t 应为 number 或 vec3，实际是 {}",
                        t.type_name()
                    ));
                }
            };
            let tau = std::f32::consts::TAU;
            let mut out = [0.0f32; 3];
            for i in 0..3 {
                out[i] = a[i] + b[i] * (tau * (c[i] * tv[i] + d[i])).cos();
            }
            Ok(Val::vec3(out[0], out[1], out[2]))
        }

        // 噪声与随机
        Builtin::Random => Ok(Val::num(random_from(args[0].comps()))),
        Builtin::Random2 => {
            let r = random2_from(args[0].comps());
            Ok(Val::vec2(r[0], r[1]))
        }
        Builtin::Noise => match args[0].n {
            1 => Ok(Val::num(noise1(args[0].v[0]))),
            2 => Ok(Val::num(noise2([args[0].v[0], args[0].v[1]]))),
            3 => Ok(Val::num(noise3([args[0].v[0], args[0].v[1], args[0].v[2]]))),
            _ => Err(format!(
                "noise 的参数必须是 number、vec2 或 vec3，实际是 {}",
                args[0].type_name()
            )),
        },
        Builtin::Fbm => {
            let p = &args[0];
            let oct = num_arg(&args[1], name, "octaves")?.round() as i32;
            let (lac, gain) = if args.len() >= 4 {
                (
                    num_arg(&args[2], name, "lacunarity")?,
                    num_arg(&args[3], name, "gain")?,
                )
            } else {
                (2.0, 0.5)
            };
            let v = match p.n {
                1 => fbm1(p.v[0], oct, lac, gain),
                2 => fbm2([p.v[0], p.v[1]], oct, lac, gain),
                3 => fbm3([p.v[0], p.v[1], p.v[2]], oct, lac, gain),
                _ => {
                    return Err(format!(
                        "fbm 的参数 p 必须是 number、vec2 或 vec3，实际是 {}",
                        p.type_name()
                    ));
                }
            };
            Ok(Val::num(v))
        }
        Builtin::Voronoi => {
            let p = vec2_arg(&args[0], name, "1")?;
            let v = voronoi(p);
            Ok(Val::vec3(v[0], v[1], v[2]))
        }

        // SDF 图形与遮罩
        Builtin::Circle => {
            let p = vec2_arg(&args[0], name, "1")?;
            let r = num_arg(&args[1], name, "2")?;
            Ok(Val::num(sd_circle(p, r)))
        }
        Builtin::Ring => {
            let p = vec2_arg(&args[0], name, "1")?;
            let r = num_arg(&args[1], name, "2")?;
            let w = num_arg(&args[2], name, "3")?;
            Ok(Val::num(sd_ring(p, r, w)))
        }
        Builtin::Box2 => {
            let p = vec2_arg(&args[0], name, "1")?;
            let h = &args[1];
            let half = match h.n {
                1 => [h.v[0], h.v[0]],
                2 => [h.v[0], h.v[1]],
                _ => {
                    return Err(format!(
                        "box 的参数 half 必须是 vec2 或 number，实际是 {}",
                        h.type_name()
                    ));
                }
            };
            Ok(Val::num(sd_box(p, half)))
        }
        Builtin::RoundBox => {
            let p = vec2_arg(&args[0], name, "1")?;
            let h = &args[1];
            let half = match h.n {
                1 => [h.v[0], h.v[0]],
                2 => [h.v[0], h.v[1]],
                _ => {
                    return Err(format!(
                        "roundBox 的参数 half 必须是 vec2 或 number，实际是 {}",
                        h.type_name()
                    ));
                }
            };
            let r = num_arg(&args[2], name, "3")?;
            Ok(Val::num(sd_round_box(p, half, r)))
        }
        Builtin::Segment => {
            let p = vec2_arg(&args[0], name, "1")?;
            let a = vec2_arg(&args[1], name, "2")?;
            let b = vec2_arg(&args[2], name, "3")?;
            Ok(Val::num(sd_segment(p, a, b)))
        }
        Builtin::Poly => Err("内部错误：poly 应当由编译器编译为专用指令".into()),
        Builtin::Star => {
            let p = vec2_arg(&args[0], name, "1")?;
            let r = num_arg(&args[1], name, "2")?;
            let n = num_arg(&args[2], name, "3")?;
            let m = num_arg(&args[3], name, "4")?;
            Ok(Val::num(sd_star(p, r, n, m)))
        }
        Builtin::Heart => {
            let p = vec2_arg(&args[0], name, "1")?;
            let s = num_arg(&args[1], name, "2")?;
            Ok(Val::num(sd_heart(p, s)))
        }
        Builtin::Fill => {
            let d = num_arg(&args[0], name, "1")?;
            let w = num_arg(&args[1], name, "2")?;
            Ok(Val::num(fill_mask(d, w)))
        }
        Builtin::Stroke => {
            let d = num_arg(&args[0], name, "1")?;
            let w = num_arg(&args[1], name, "2")?;
            Ok(Val::num(stroke_mask(d, w)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_order_matches_enum() {
        for (i, info) in BUILTINS.iter().enumerate() {
            assert_eq!(
                info.id as usize, i,
                "内置函数表顺序与枚举不一致：{}（第 {i} 项）",
                info.name
            );
            assert!(lookup(info.name).is_some());
        }
        assert!(lookup("不存在的函数").is_none());
    }

    #[test]
    fn arities_checked_by_table() {
        assert_eq!(lookup("vec3").unwrap().arities, &[1, 2, 3]);
        assert_eq!(lookup("fbm").unwrap().arities, &[2, 4]);
        assert_eq!(lookup("clamp").unwrap().arities, &[3]);
    }

    fn call(name: &str, args: &[Val]) -> Result<Val, String> {
        let info = lookup(name).unwrap();
        assert!(
            info.arities.contains(&(args.len() as u8)),
            "测试调用的参数个数不合法: {name}"
        );
        eval(info, args)
    }

    #[test]
    fn math_generic_and_broadcast() {
        let v = call("sin", &[Val::vec2(0.0, std::f32::consts::FRAC_PI_2)]).unwrap();
        assert!((v.v[1] - 1.0).abs() < 1e-6);
        let v = call("mix", &[Val::num(0.0), Val::vec2(2.0, 4.0), Val::num(0.5)]).unwrap();
        assert_eq!(v, Val::vec2(1.0, 2.0));
        let v = call("clamp", &[Val::num(2.0), Val::num(0.0), Val::num(1.0)]).unwrap();
        assert_eq!(v, Val::num(1.0));
        let v = call("smoothstep", &[Val::num(0.0), Val::num(1.0), Val::num(0.5)]).unwrap();
        assert!((v.as_f32() - 0.5).abs() < 1e-6);
        let v = call("mod", &[Val::num(-0.25), Val::num(1.0)]).unwrap();
        assert!((v.as_f32() - 0.75).abs() < 1e-6);
        assert!(call("sin", &[Val::num(0.0)]).is_ok());
        assert!(call("dot", &[Val::vec2(1.0, 0.0), Val::vec3(1.0, 0.0, 0.0)]).is_err());
    }

    #[test]
    fn vector_constructors() {
        assert_eq!(call("vec2", &[Val::num(3.0)]).unwrap(), Val::vec2(3.0, 3.0));
        assert_eq!(
            call("vec3", &[Val::vec2(1.0, 2.0), Val::num(3.0)]).unwrap(),
            Val::vec3(1.0, 2.0, 3.0)
        );
        assert_eq!(call("vec3", &[Val::num(2.0)]).unwrap(), Val::vec3(2.0, 2.0, 2.0));
        assert_eq!(
            call("vec4", &[Val::vec3(1.0, 2.0, 3.0)]).unwrap(),
            Val::vec4(1.0, 2.0, 3.0, 1.0)
        );
        assert_eq!(
            call("vec4", &[Val::vec2(1.0, 2.0), Val::vec2(3.0, 4.0)]).unwrap(),
            Val::vec4(1.0, 2.0, 3.0, 4.0)
        );
        let l = call("length", &[Val::vec3(3.0, 4.0, 0.0)]).unwrap();
        assert!((l.as_f32() - 5.0).abs() < 1e-6);
        let r = call("rot", &[Val::vec2(1.0, 0.0), Val::num(std::f32::consts::FRAC_PI_2)]).unwrap();
        assert!(r.v[0].abs() < 1e-6 && (r.v[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn color_and_noise() {
        let c = call("luma", &[Val::vec3(1.0, 1.0, 1.0)]).unwrap();
        assert!((c.as_f32() - 1.0).abs() < 1e-6);
        let h = call("hsv", &[Val::num(0.0), Val::num(1.0), Val::num(1.0)]).unwrap();
        assert!((h.v[0] - 1.0).abs() < 1e-5);
        assert!(h.v[1].abs() < 1e-5 && h.v[2].abs() < 1e-5);
        let n = call("noise", &[Val::vec2(1.5, 2.5)]).unwrap();
        assert!((0.0..=1.0).contains(&n.as_f32()));
        let f = call("fbm", &[Val::vec2(1.5, 2.5), Val::num(4.0)]).unwrap();
        assert!((0.0..=1.0).contains(&f.as_f32()));
        let v = call("voronoi", &[Val::vec2(0.3, 0.7)]).unwrap();
        assert_eq!(v.n, 3);
    }

    #[test]
    fn sdf_builtins_validate_types() {
        assert!(call("circle", &[Val::vec2(0.1, 0.1), Val::num(0.2)]).unwrap().as_f32() < 0.0);
        assert!(call("circle", &[Val::num(0.1), Val::num(0.2)]).is_err());
        assert!(call("star", &[Val::vec2(0.0, 0.0), Val::num(1.0), Val::num(5.0), Val::num(3.0)]).is_ok());
        assert!(call("heart", &[Val::vec2(0.0, 0.0), Val::num(1.0)]).unwrap().as_f32() < 0.0);
        assert!((call("fill", &[Val::num(0.0), Val::num(0.1)]).unwrap().as_f32() - 0.5).abs() < 1e-6);
    }
}