//! 程序化函数库：哈希 / 值噪声 / fbm / voronoi、二维 SDF 图形与颜色换算。
//!
//! 这里的函数都是纯函数、无全局状态，供 `builtins.rs` 调用。

// ── 哈希与随机 ──────────────────────────────────────────────────────────

/// 32 位整数雪崩哈希（Murmur3 finalizer 风格）。
#[inline]
fn hash_bits(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

#[inline]
fn u2f(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
pub fn hash1(i: i32) -> f32 {
    u2f(hash_bits((i as u32).wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b))
}

#[inline]
pub fn hash2(ix: i32, iy: i32) -> f32 {
    let h = (ix as u32).wrapping_mul(0x8da6_b343) ^ (iy as u32).wrapping_mul(0xd816_3841);
    u2f(hash_bits(h))
}

/// 每个整数格点返回两个随机数（vec2）。
#[inline]
pub fn hash22(ix: i32, iy: i32) -> [f32; 2] {
    let a = u2f(hash_bits(
        (ix as u32).wrapping_mul(0x8da6_b343) ^ (iy as u32).wrapping_mul(0xd816_3841),
    ));
    let b = u2f(hash_bits(
        (ix as u32).wrapping_mul(0xcb1a_b31f) ^ (iy as u32).wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995,
    ));
    [a, b]
}

#[inline]
pub fn hash3(ix: i32, iy: i32, iz: i32) -> f32 {
    let h = (ix as u32).wrapping_mul(0x8da6_b343)
        ^ (iy as u32).wrapping_mul(0xd816_3841)
        ^ (iz as u32).wrapping_mul(0xcb1a_b31f);
    u2f(hash_bits(h))
}

/// 任意浮点数 → [0, 1) 的稳定随机数。
#[inline]
pub fn hash_f32(x: f32) -> f32 {
    let bits = if x == 0.0 { 0u32 } else { x.to_bits() };
    u2f(hash_bits(bits))
}

/// 把一组分量（number / vec2 / vec3 / vec4）散列成一个 [0, 1) 的随机数。
pub fn random_from(comps: &[f32]) -> f32 {
    let mut h = 0x9e37_79b9u32;
    for &c in comps {
        let bits = if c == 0.0 { 0u32 } else { c.to_bits() };
        h = hash_bits(h ^ bits);
    }
    u2f(h)
}

/// 把一组分量散列成两个独立随机数（vec2）。
pub fn random2_from(comps: &[f32]) -> [f32; 2] {
    let mut h1 = 0x9e37_79b9u32;
    let mut h2 = 0x85eb_ca6bu32;
    for &c in comps {
        let bits = if c == 0.0 { 0u32 } else { c.to_bits() };
        h1 = hash_bits(h1 ^ bits);
        h2 = hash_bits(h2 ^ bits.rotate_left(13));
    }
    [u2f(h1), u2f(h2)]
}

/// 一维分形噪声（多个倍频的一维值噪声叠加），返回归一化后的 0..1。
pub fn fbm1(mut x: f32, octaves: i32, lacunarity: f32, gain: f32) -> f32 {
    let oct = octaves.clamp(1, 12);
    let mut sum = 0.0f32;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for _ in 0..oct {
        sum += noise1(x) * amp;
        norm += amp;
        x = x * lacunarity + 31.7;
        amp *= gain;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

// ── 值噪声 ──────────────────────────────────────────────────────────────

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 一维值噪声，范围约 0..1。
pub fn noise1(x: f32) -> f32 {
    let fx = x.floor();
    let f = x - fx;
    let i = fx as i32;
    lerp(hash1(i), hash1(i + 1), fade(f))
}

/// 二维值噪声，范围 0..1。
pub fn noise2(p: [f32; 2]) -> f32 {
    let fx = p[0].floor();
    let fy = p[1].floor();
    let ix = fx as i32;
    let iy = fy as i32;
    let u = fade(p[0] - fx);
    let v = fade(p[1] - fy);
    let a = hash2(ix, iy);
    let b = hash2(ix + 1, iy);
    let c = hash2(ix, iy + 1);
    let d = hash2(ix + 1, iy + 1);
    lerp(lerp(a, b, u), lerp(c, d, u), v)
}

/// 三维值噪声，范围 0..1。
pub fn noise3(p: [f32; 3]) -> f32 {
    let fx = p[0].floor();
    let fy = p[1].floor();
    let fz = p[2].floor();
    let (ix, iy, iz) = (fx as i32, fy as i32, fz as i32);
    let u = fade(p[0] - fx);
    let v = fade(p[1] - fy);
    let w = fade(p[2] - fz);
    let n000 = hash3(ix, iy, iz);
    let n100 = hash3(ix + 1, iy, iz);
    let n010 = hash3(ix, iy + 1, iz);
    let n110 = hash3(ix + 1, iy + 1, iz);
    let n001 = hash3(ix, iy, iz + 1);
    let n101 = hash3(ix + 1, iy, iz + 1);
    let n011 = hash3(ix, iy + 1, iz + 1);
    let n111 = hash3(ix + 1, iy + 1, iz + 1);
    let x00 = lerp(n000, n100, u);
    let x10 = lerp(n010, n110, u);
    let x01 = lerp(n001, n101, u);
    let x11 = lerp(n011, n111, u);
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w)
}

/// 二维分形布朗运动（多个倍频噪声叠加），返回归一化后的 0..1。
pub fn fbm2(mut p: [f32; 2], octaves: i32, lacunarity: f32, gain: f32) -> f32 {
    let oct = octaves.clamp(1, 12);
    let mut sum = 0.0f32;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for _ in 0..oct {
        sum += noise2(p) * amp;
        norm += amp;
        p = [p[0] * lacunarity + 31.7, p[1] * lacunarity + 17.3];
        amp *= gain;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// 三维分形布朗运动，返回归一化后的 0..1。
pub fn fbm3(mut p: [f32; 3], octaves: i32, lacunarity: f32, gain: f32) -> f32 {
    let oct = octaves.clamp(1, 12);
    let mut sum = 0.0f32;
    let mut amp = 1.0f32;
    let mut norm = 0.0f32;
    for _ in 0..oct {
        sum += noise3(p) * amp;
        norm += amp;
        p = [
            p[0] * lacunarity + 31.7,
            p[1] * lacunarity + 17.3,
            p[2] * lacunarity + 11.9,
        ];
        amp *= gain;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// Voronoi 细胞：返回 `[F1, F2, 细胞随机值]`（F1/F2 是到最近 / 次近特征点的距离）。
pub fn voronoi(p: [f32; 2]) -> [f32; 3] {
    let nx = p[0].floor() as i32;
    let ny = p[1].floor() as i32;
    let f = [p[0] - nx as f32, p[1] - ny as f32];
    let mut f1 = f32::MAX;
    let mut f2 = f32::MAX;
    let mut best = [0i32, 0i32];
    for j in -1..=1 {
        for i in -1..=1 {
            let cx = nx + i;
            let cy = ny + j;
            let o = hash22(cx, cy);
            let dx = i as f32 + o[0] - f[0];
            let dy = j as f32 + o[1] - f[1];
            let d = dx * dx + dy * dy;
            if d < f1 {
                f2 = f1;
                f1 = d;
                best = [cx, cy];
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    [f1.sqrt(), f2.sqrt(), hash2(best[0], best[1])]
}

// ── 二维 SDF 图形 ───────────────────────────────────────────────────────

/// 圆：`|p| - r`
pub fn sd_circle(p: [f32; 2], r: f32) -> f32 {
    (p[0] * p[0] + p[1] * p[1]).sqrt() - r
}

/// 圆环（环带）：`||p| - r| - w`，w 为半宽。
pub fn sd_ring(p: [f32; 2], r: f32, w: f32) -> f32 {
    ((p[0] * p[0] + p[1] * p[1]).sqrt() - r).abs() - w
}

/// 轴对齐矩形（中心在原点，half 为半宽半高）。
pub fn sd_box(p: [f32; 2], half: [f32; 2]) -> f32 {
    let qx = p[0].abs() - half[0];
    let qy = p[1].abs() - half[1];
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0)
}

/// 圆角矩形。
pub fn sd_round_box(p: [f32; 2], half: [f32; 2], r: f32) -> f32 {
    let r = r.max(0.0).min(half[0].min(half[1]));
    sd_box(p, [half[0] - r, half[1] - r]) - r
}

/// 点到线段 ab 的距离（胶囊）。
pub fn sd_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let pax = p[0] - a[0];
    let pay = p[1] - a[1];
    let bax = b[0] - a[0];
    let bay = b[1] - a[1];
    let denom = bax * bax + bay * bay;
    let h = if denom <= 1e-12 {
        0.0
    } else {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    };
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

/// 任意多边形（顶点逆时针或顺时针均可）。
pub fn sd_polygon(p: [f32; 2], verts: &[[f32; 2]]) -> f32 {
    let n = verts.len();
    if n < 3 {
        return f32::INFINITY;
    }
    let mut d = {
        let dx = p[0] - verts[0][0];
        let dy = p[1] - verts[0][1];
        dx * dx + dy * dy
    };
    let mut s = 1.0f32;
    let mut j = n - 1;
    for i in 0..n {
        let vi = verts[i];
        let vj = verts[j];
        let ex = vj[0] - vi[0];
        let ey = vj[1] - vi[1];
        let wx = p[0] - vi[0];
        let wy = p[1] - vi[1];
        let denom = ex * ex + ey * ey;
        let t = if denom <= 1e-12 {
            0.0
        } else {
            ((wx * ex + wy * ey) / denom).clamp(0.0, 1.0)
        };
        let bx = wx - ex * t;
        let by = wy - ey * t;
        d = d.min(bx * bx + by * by);
        let c1 = p[1] >= vi[1];
        let c2 = p[1] < vj[1];
        let c3 = ex * wy > ey * wx;
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

/// n 角星（参考 Inigo Quilez 的 `sdStar`）：r 为外接圆半径，n 为角数，m 为内径比例（2..=n）。
pub fn sd_star(p: [f32; 2], r: f32, n: f32, m: f32) -> f32 {
    let n = n.round().max(2.0);
    let m = m.clamp(2.0, n.max(2.0));
    let an = std::f32::consts::PI / n;
    let en = std::f32::consts::PI / m;
    let acs = [an.cos(), an.sin()];
    let ecs = [en.cos(), en.sin()];
    let bn = (p[0].atan2(p[1]).rem_euclid(2.0 * an)) - an;
    let len = (p[0] * p[0] + p[1] * p[1]).sqrt();
    let mut q = [len * bn.cos(), len * bn.sin().abs()];
    q[0] -= r * acs[0];
    q[1] -= r * acs[1];
    let t = (-(q[0] * ecs[0] + q[1] * ecs[1])).clamp(0.0, r * acs[1] / ecs[1].max(1e-6));
    q[0] += ecs[0] * t;
    q[1] += ecs[1] * t;
    let sign = if q[0] >= 0.0 { 1.0 } else { -1.0 };
    (q[0] * q[0] + q[1] * q[1]).sqrt() * sign
}

/// 心形（参考 Inigo Quilez 的 `sdHeart`，已把中心移到原点）：s 为缩放（约等于半宽）。
pub fn sd_heart(p: [f32; 2], s: f32) -> f32 {
    let s = if s.abs() < 1e-6 { 1e-6 } else { s };
    let x = (p[0] / s).abs();
    let y = p[1] / s + 0.5;
    let d = if y + x > 1.0 {
        let dx = x - 0.25;
        let dy = y - 0.75;
        (dx * dx + dy * dy).sqrt() - std::f32::consts::SQRT_2 * 0.25
    } else {
        let d1 = {
            let dx = x;
            let dy = y - 1.0;
            dx * dx + dy * dy
        };
        let m = 0.5 * (x + y).max(0.0);
        let d2 = {
            let dx = x - m;
            let dy = y - m;
            dx * dx + dy * dy
        };
        let sign = if x - y >= 0.0 { 1.0 } else { -1.0 };
        d1.min(d2).sqrt() * sign
    };
    d * s
}

/// 平滑最小值。
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-8 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// 平滑最大值。
pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

/// 距离 → 填充覆盖度：内部为 1、外部为 0，`w` 为边缘半宽（抗锯齿宽度）。
pub fn fill_mask(d: f32, w: f32) -> f32 {
    if w <= 1e-8 {
        return if d < 0.0 { 1.0 } else { 0.0 };
    }
    let t = ((d + w) / (2.0 * w)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// 距离 → 描边覆盖度：`|d| < w` 附近为 1，向外平滑衰减到 0。
pub fn stroke_mask(d: f32, w: f32) -> f32 {
    if w <= 1e-8 {
        return if d == 0.0 { 1.0 } else { 0.0 };
    }
    let t = (d.abs() / w).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

// ── 颜色 ────────────────────────────────────────────────────────────────

/// HSV → RGB：h 以圈为单位（0..1 自动回绕），s / v 一般取 0..1。
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h - h.floor();
    let s = s.clamp(0.0, 1.0);
    let h6 = h * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i.rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// 感知亮度（Rec.709 系数）。
pub fn luma(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic_and_in_range() {
        for i in -100..100 {
            let a = hash2(i, i * 3 + 1);
            assert!((0.0..1.0).contains(&a));
            assert_eq!(a, hash2(i, i * 3 + 1));
        }
        assert_ne!(hash2(1, 2), hash2(2, 1));
        let v = hash22(3, 4);
        assert!((0.0..1.0).contains(&v[0]) && (0.0..1.0).contains(&v[1]));
    }

    #[test]
    fn noise_is_smooth_and_bounded() {
        let mut prev = noise2([0.0, 0.0]);
        for k in 1..200 {
            let v = noise2([k as f32 * 0.03, 0.4]);
            assert!((0.0..=1.0).contains(&v), "噪声越界: {v}");
            assert!((v - prev).abs() < 0.35, "噪声不连续: {prev} -> {v}");
            prev = v;
        }
        let f = fbm2([1.3, 2.7], 5, 2.0, 0.5);
        assert!((0.0..=1.0).contains(&f));
        let f3 = fbm3([1.3, 2.7, 0.5], 4, 2.0, 0.5);
        assert!((0.0..=1.0).contains(&f3));
    }

    #[test]
    fn voronoi_basic_properties() {
        let v = voronoi([0.3, 0.8]);
        assert!(v[0] >= 0.0);
        assert!(v[1] >= v[0], "F2 应不小于 F1");
        assert!((0.0..1.0).contains(&v[2]));
    }

    #[test]
    fn sdf_primitives_signs() {
        assert!(sd_circle([0.0, 0.0], 1.0) < 0.0);
        assert!(sd_circle([2.0, 0.0], 1.0) > 0.0);
        assert!((sd_circle([1.0, 0.0], 1.0)).abs() < 1e-6);
        assert!(sd_box([0.0, 0.0], [1.0, 0.5]) < 0.0);
        assert!((sd_box([1.0, 0.0], [1.0, 0.5])).abs() < 1e-6);
        assert!((sd_segment([0.5, 1.0], [0.0, 0.0], [1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(sd_ring([0.0, 0.0], 1.0, 0.1) > 0.0);
        assert!(sd_star([0.0, 0.0], 1.0, 5.0, 3.0) < 0.0);
        assert!(sd_star([2.0, 0.0], 1.0, 5.0, 3.0) > 0.0);
        assert!(sd_heart([0.0, 0.0], 0.5) < 0.0);
        assert!(sd_heart([1.5, 0.0], 0.5) > 0.0);
    }

    #[test]
    fn polygon_sdf_inside_outside() {
        let tri = [[-1.0, -1.0], [1.0, -1.0], [0.0, 1.0]];
        assert!(sd_polygon([0.0, -0.2], &tri) < 0.0);
        assert!(sd_polygon([2.0, 0.0], &tri) > 0.0);
    }

    #[test]
    fn masks_and_smooth_ops() {
        assert_eq!(fill_mask(-0.5, 0.01), 1.0);
        assert_eq!(fill_mask(0.5, 0.01), 0.0);
        assert!((fill_mask(0.0, 0.1) - 0.5).abs() < 1e-6);
        assert!(stroke_mask(0.0, 0.1) == 1.0);
        assert!(stroke_mask(0.2, 0.1) == 0.0);
        let s = smin(0.0, 0.1, 0.2);
        assert!(s < 0.0 && s > -0.05, "smin={s}");
        assert!((smax(0.0, 0.1, 0.2) - (-smin(0.0, -0.1, 0.2))).abs() < 1e-6);
    }

    #[test]
    fn hsv_primary_colors() {
        let r = hsv_to_rgb(0.0, 1.0, 1.0);
        assert!((r[0] - 1.0).abs() < 1e-5 && r[1].abs() < 1e-5 && r[2].abs() < 1e-5);
        let g = hsv_to_rgb(1.0 / 3.0, 1.0, 1.0);
        assert!(g[1] > 0.99 && g[0] < 0.01);
        let b = hsv_to_rgb(2.0 / 3.0, 1.0, 1.0);
        assert!(b[2] > 0.99 && b[0] < 0.01);
        let wrap = hsv_to_rgb(1.0, 1.0, 1.0);
        assert!((wrap[0] - 1.0).abs() < 1e-5);
        assert!((luma([1.0, 1.0, 1.0]) - 1.0).abs() < 1e-6);
    }
}