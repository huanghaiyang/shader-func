//! 运行时值：`number` / `vec2` / `vec3` / `vec4`。
//!
//! 四种类型统一用「4 个 f32 分量 + 维度标记」表示（`n = 1..=4`），
//! 这样逐分量的数学运算、广播与分量选择都能用同一套代码处理。

use crate::ast::{BinOp, UnOp};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Val {
    pub v: [f32; 4],
    pub n: u8,
}

impl Val {
    pub const fn num(x: f32) -> Val {
        Val {
            v: [x, 0.0, 0.0, 0.0],
            n: 1,
        }
    }

    pub const fn vec2(x: f32, y: f32) -> Val {
        Val {
            v: [x, y, 0.0, 0.0],
            n: 2,
        }
    }

    pub const fn vec3(x: f32, y: f32, z: f32) -> Val {
        Val {
            v: [x, y, z, 0.0],
            n: 3,
        }
    }

    pub const fn vec4(x: f32, y: f32, z: f32, w: f32) -> Val {
        Val {
            v: [x, y, z, w],
            n: 4,
        }
    }

    /// 由若干分量构造（1~4 个）。
    pub fn from_comps(comps: &[f32]) -> Val {
        let n = comps.len().clamp(1, 4) as u8;
        let mut v = [0.0f32; 4];
        for (i, c) in comps.iter().take(4).enumerate() {
            v[i] = *c;
        }
        Val { v, n }
    }

    pub fn type_name(&self) -> &'static str {
        match self.n {
            1 => "number",
            2 => "vec2",
            3 => "vec3",
            _ => "vec4",
        }
    }

    pub fn is_num(&self) -> bool {
        self.n == 1
    }

    pub fn comps(&self) -> &[f32] {
        &self.v[..self.n as usize]
    }

    pub fn as_f32(&self) -> f32 {
        self.v[0]
    }

    /// 视为 vec2（只有 vec2 可以通过）。
    pub fn as_vec2(&self) -> Option<[f32; 2]> {
        if self.n == 2 {
            Some([self.v[0], self.v[1]])
        } else {
            None
        }
    }

    /// 视为 vec3（vec3 或 vec4 取前三个分量）。
    pub fn as_rgb(&self) -> Option<[f32; 3]> {
        match self.n {
            3 | 4 => Some([self.v[0], self.v[1], self.v[2]]),
            _ => None,
        }
    }

    /// 逐分量变换。
    pub fn map(&self, f: impl Fn(f32) -> f32) -> Val {
        let mut v = [0.0f32; 4];
        for i in 0..self.n as usize {
            v[i] = f(self.v[i]);
        }
        Val { v, n: self.n }
    }

    /// 带下标的逐分量变换。
    pub fn map_idx(&self, f: impl Fn(usize, f32) -> f32) -> Val {
        let mut v = [0.0f32; 4];
        for i in 0..self.n as usize {
            v[i] = f(i, self.v[i]);
        }
        Val { v, n: self.n }
    }
}

/// 程序最终输出 → RGBA（0..1）。`number` 当作灰度，`vec3` 的 alpha 为 1。
pub fn output_rgba(v: &Val) -> Result<[f32; 4], String> {
    Ok(match v.n {
        1 => [v.v[0], v.v[0], v.v[0], 1.0],
        3 => [v.v[0], v.v[1], v.v[2], 1.0],
        4 => [v.v[0], v.v[1], v.v[2], v.v[3]],
        _ => {
            return Err(format!(
                "程序输出的类型必须是 number、vec3 或 vec4，实际是 {}",
                v.type_name()
            ));
        }
    })
}

/// 标量真值判断（非零即真）。
fn truthy(a: &Val, what: &str) -> Result<bool, String> {
    if a.n != 1 {
        return Err(format!("{what} 必须是 number，实际是 {}", a.type_name()));
    }
    Ok(a.v[0] != 0.0)
}

fn arith(op: BinOp, a: Val, b: Val, f: impl Fn(f32, f32) -> f32) -> Result<Val, String> {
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
            "维度不匹配：{} 与 {} 不能直接做 `{}` 运算（number 会自动广播，其它维度需要显式构造）",
            a.type_name(),
            b.type_name(),
            op.symbol()
        ))
    }
}

/// 二元运算：算术（支持广播）、比较（标量，返回 0/1）、逻辑（标量，返回 0/1）。
pub fn binop(op: BinOp, a: Val, b: Val) -> Result<Val, String> {
    match op {
        BinOp::Add => arith(op, a, b, |x, y| x + y),
        BinOp::Sub => arith(op, a, b, |x, y| x - y),
        BinOp::Mul => arith(op, a, b, |x, y| x * y),
        BinOp::Div => arith(op, a, b, |x, y| x / y),
        BinOp::Rem => arith(op, a, b, |x, y| x % y),
        BinOp::Pow => arith(op, a, b, |x, y| x.powf(y)),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne => {
            if a.n != 1 || b.n != 1 {
                return Err(format!(
                    "比较运算 `{}` 的两边必须是 number，实际是 {} 与 {}（向量请用 step / smoothstep 或分量逐项比较）",
                    op.symbol(),
                    a.type_name(),
                    b.type_name()
                ));
            }
            let (x, y) = (a.v[0], b.v[0]);
            let r = match op {
                BinOp::Lt => x < y,
                BinOp::Le => x <= y,
                BinOp::Gt => x > y,
                BinOp::Ge => x >= y,
                BinOp::Eq => x == y,
                BinOp::Ne => x != y,
                _ => unreachable!(),
            };
            Ok(Val::num(if r { 1.0 } else { 0.0 }))
        }
        BinOp::And => {
            let x = truthy(&a, "`&&` 的左边")?;
            let y = truthy(&b, "`&&` 的右边")?;
            Ok(Val::num(if x && y { 1.0 } else { 0.0 }))
        }
        BinOp::Or => {
            let x = truthy(&a, "`||` 的左边")?;
            let y = truthy(&b, "`||` 的右边")?;
            Ok(Val::num(if x || y { 1.0 } else { 0.0 }))
        }
    }
}

pub fn unop(op: UnOp, a: Val) -> Result<Val, String> {
    match op {
        UnOp::Neg => Ok(a.map(|x| -x)),
        UnOp::Not => {
            let x = truthy(&a, "`!` 的操作数")?;
            Ok(Val::num(if x { 0.0 } else { 1.0 }))
        }
    }
}

/// 把 `xyzw` / `rgba` 掩码编码为 u16：低 3 位是长度，其后每 2 位一个分量下标。
pub fn encode_swizzle(mask: &str) -> Result<u16, String> {
    let len = mask.chars().count();
    if len == 0 || len > 4 {
        return Err(format!("分量选择 `.{mask}` 的长度必须是 1~4"));
    }
    let table: &str = if mask.chars().all(|c| "xyzw".contains(c)) {
        "xyzw"
    } else if mask.chars().all(|c| "rgba".contains(c)) {
        "rgba"
    } else {
        return Err(format!(
            "无效的分量选择 `.{mask}`：只能使用 x/y/z/w 或 r/g/b/a，且两组不能混用"
        ));
    };
    let mut code = len as u16;
    for (i, ch) in mask.chars().enumerate() {
        let idx = table.find(ch).unwrap() as u16;
        code |= idx << (3 + 2 * i);
    }
    Ok(code)
}

/// 执行编码后的分量选择。
pub fn swizzle(a: Val, code: u16) -> Result<Val, String> {
    let len = (code & 7) as usize;
    let names = ["x", "y", "z", "w"];
    let mut v = [0.0f32; 4];
    for (i, slot) in v.iter_mut().enumerate().take(len) {
        let idx = ((code >> (3 + 2 * i)) & 3) as usize;
        if idx >= a.n as usize {
            return Err(format!(
                "{} 没有分量 `{}`（它只有 {} 个分量）",
                a.type_name(),
                names[idx],
                a.n
            ));
        }
        *slot = a.v[idx];
    }
    Ok(Val {
        v,
        n: len as u8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broadcasting() {
        let a = Val::vec2(1.0, 2.0);
        let r = binop(BinOp::Mul, a, Val::num(3.0)).unwrap();
        assert_eq!(r, Val::vec2(3.0, 6.0));
        let r = binop(BinOp::Add, Val::num(1.0), a).unwrap();
        assert_eq!(r, Val::vec2(2.0, 3.0));
        let err = binop(BinOp::Add, Val::vec2(1.0, 1.0), Val::vec3(1.0, 1.0, 1.0)).unwrap_err();
        assert!(err.contains("维度不匹配"));
    }

    #[test]
    fn comparisons_and_logic() {
        assert_eq!(binop(BinOp::Lt, Val::num(1.0), Val::num(2.0)).unwrap(), Val::num(1.0));
        assert_eq!(binop(BinOp::Ge, Val::num(1.0), Val::num(2.0)).unwrap(), Val::num(0.0));
        assert_eq!(binop(BinOp::And, Val::num(1.0), Val::num(0.0)).unwrap(), Val::num(0.0));
        assert_eq!(unop(UnOp::Not, Val::num(0.0)).unwrap(), Val::num(1.0));
        assert!(binop(BinOp::Lt, Val::vec2(0.0, 0.0), Val::num(1.0)).is_err());
    }

    #[test]
    fn swizzle_roundtrip() {
        let p = Val::vec3(1.0, 2.0, 3.0);
        let code = encode_swizzle("zyx").unwrap();
        assert_eq!(swizzle(p, code).unwrap(), Val::vec3(3.0, 2.0, 1.0));
        let code = encode_swizzle("xx").unwrap();
        assert_eq!(swizzle(p, code).unwrap(), Val::vec2(1.0, 1.0));
        let code = encode_swizzle("rgba").unwrap();
        assert!(swizzle(Val::vec3(1.0, 2.0, 3.0), code).is_err());
        assert!(encode_swizzle("xr").is_err());
        assert!(encode_swizzle("xyzwv").is_err());
    }

    #[test]
    fn output_conversion() {
        assert_eq!(output_rgba(&Val::num(0.5)).unwrap(), [0.5, 0.5, 0.5, 1.0]);
        assert_eq!(output_rgba(&Val::vec3(1.0, 0.5, 0.25)).unwrap(), [1.0, 0.5, 0.25, 1.0]);
        assert_eq!(output_rgba(&Val::vec4(1.0, 0.5, 0.25, 0.5)).unwrap(), [1.0, 0.5, 0.25, 0.5]);
        assert!(output_rgba(&Val::vec2(1.0, 0.0)).is_err());
    }
}