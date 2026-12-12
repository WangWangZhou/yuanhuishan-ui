//! 局部效果：三次盒式模糊（近似高斯）与块均值马赛克。
//!
//! 输入输出都是预乘 RGBA、stride = width * 4、原点左上（与 `CanvasBackend` 契约一致）。
//! 两个函数都只读写目标区域，**区域外字节保持不变**（D21/D22 验收）。
//!
//! 模糊采用「水平 3 遍 + 垂直 3 遍」的分离式盒式模糊逼近高斯核；
//! 边缘按 clamp 取样，避免把区域外像素吸进来。

// 区域参数与 CanvasBackend 契约保持同一形状，参数个数是刻意的。
#![allow(clippy::too_many_arguments)]

/// 三次盒式模糊的遍数。
pub const BLUR_PASSES: usize = 3;

/// 把区域裁剪到图像内；完全在图像外或面积为 0 时返回 `None`。
fn clip_region(
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Option<(usize, usize, usize, usize)> {
    if width == 0 || height == 0 || w == 0 || h == 0 || x >= width || y >= height {
        return None;
    }
    let x2 = (x as u64 + w as u64).min(width as u64) as u32;
    let y2 = (y as u64 + h as u64).min(height as u64) as u32;
    let cw = (x2 - x) as usize;
    let ch = (y2 - y) as usize;
    (cw > 0 && ch > 0).then_some((x as usize, y as usize, cw, ch))
}

#[inline]
fn has_pixels(buf: &[u8], width: u32, height: u32) -> bool {
    let need = width as usize * 4 * height as usize;
    buf.len() >= need
}

/// 三次盒式模糊指定区域。
///
/// `radius` 是单遍盒式核半径（像素），核宽 = `2 * radius + 1`；
/// `radius == 0` 时不做任何事。
pub fn blur_region(
    buf: &mut [u8],
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    radius: u32,
) {
    if radius == 0 || !has_pixels(buf, width, height) {
        return;
    }
    let Some((x, y, w, h)) = clip_region(width, height, x, y, w, h) else {
        return;
    };
    let stride = width as usize * 4;
    let row_bytes = w * 4;

    // 只把目标区域搬进临时缓冲：边缘 clamp 在区域内部，区域外绝不参与。
    let mut region = vec![0u8; w * h * 4];
    for row in 0..h {
        let src = (y + row) * stride + x * 4;
        let dst = row * row_bytes;
        region[dst..dst + row_bytes].copy_from_slice(&buf[src..src + row_bytes]);
    }

    // 半径大于区域边长时，clamp 取样只会重复边缘像素；截断避免无谓的计算与溢出。
    let r = (radius as usize).min(w.max(h));
    let mut scratch = vec![0u8; region.len()];
    for _ in 0..BLUR_PASSES {
        box_blur_horizontal(&region, &mut scratch, w, h, r);
        box_blur_vertical(&scratch, &mut region, w, h, r);
    }

    // 写回原缓冲（长度已在上面校验）。
    for row in 0..h {
        let dst = (y + row) * stride + x * 4;
        let src = row * row_bytes;
        buf[dst..dst + row_bytes].copy_from_slice(&region[src..src + row_bytes]);
    }
}

/// 水平方向单遍盒式模糊，窗口边缘 clamp。
fn box_blur_horizontal(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let count = (2 * r + 1) as u32;
    let half = count / 2;
    let last = (w - 1) as isize;

    for row in 0..h {
        let base = row * w * 4;
        let mut sum = [0u32; 4];
        for i in 0..(2 * r + 1) {
            let xi = (i as isize - r as isize).clamp(0, last) as usize;
            let p = base + xi * 4;
            for c in 0..4 {
                sum[c] += src[p + c] as u32;
            }
        }
        for x in 0..w {
            let o = base + x * 4;
            for c in 0..4 {
                dst[o + c] = ((sum[c] + half) / count) as u8;
            }
            let out = (x as isize - r as isize).clamp(0, last) as usize;
            let in_ = (x as isize + r as isize + 1).clamp(0, last) as usize;
            let po = base + out * 4;
            let pi = base + in_ * 4;
            for c in 0..4 {
                sum[c] = sum[c] + src[pi + c] as u32 - src[po + c] as u32;
            }
        }
    }
}

/// 垂直方向单遍盒式模糊，窗口边缘 clamp。
fn box_blur_vertical(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let count = (2 * r + 1) as u32;
    let half = count / 2;
    let stride = w * 4;
    let last = (h - 1) as isize;

    for col in 0..w {
        let base = col * 4;
        let mut sum = [0u32; 4];
        for i in 0..(2 * r + 1) {
            let yi = (i as isize - r as isize).clamp(0, last) as usize;
            let p = base + yi * stride;
            for c in 0..4 {
                sum[c] += src[p + c] as u32;
            }
        }
        for y in 0..h {
            let o = base + y * stride;
            for c in 0..4 {
                dst[o + c] = ((sum[c] + half) / count) as u8;
            }
            let out = (y as isize - r as isize).clamp(0, last) as usize;
            let in_ = (y as isize + r as isize + 1).clamp(0, last) as usize;
            let po = base + out * stride;
            let pi = base + in_ * stride;
            for c in 0..4 {
                sum[c] = sum[c] + src[pi + c] as u32 - src[po + c] as u32;
            }
        }
    }
}

/// 块均值马赛克：把区域切成 `block × block` 的块，每块填成块内预乘 RGBA 均值。
///
/// 块尺寸按区域边界裁剪；`block <= 1` 时是恒等操作。
pub fn mosaic_region(
    buf: &mut [u8],
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    block: u32,
) {
    if block <= 1 || !has_pixels(buf, width, height) {
        return;
    }
    let Some((x, y, w, h)) = clip_region(width, height, x, y, w, h) else {
        return;
    };
    let stride = width as usize * 4;
    let block = block as usize;

    let mut by = 0;
    while by < h {
        let bh = block.min(h - by);
        let mut bx = 0;
        while bx < w {
            let bw = block.min(w - bx);
            let count = (bw * bh) as u32;

            let mut sum = [0u32; 4];
            for row in by..by + bh {
                let base = (y + row) * stride + (x + bx) * 4;
                for i in 0..bw {
                    let p = base + i * 4;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += buf[p + c] as u32;
                    }
                }
            }
            let mut avg = [0u8; 4];
            for (c, a) in avg.iter_mut().enumerate() {
                *a = ((sum[c] + count / 2) / count) as u8;
            }

            for row in by..by + bh {
                let base = (y + row) * stride + (x + bx) * 4;
                for i in 0..bw {
                    let p = base + i * 4;
                    buf[p..p + 4].copy_from_slice(&avg);
                }
            }

            bx += block;
        }
        by += block;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 24;
    const H: u32 = 16;

    fn canvas() -> Vec<u8> {
        let mut buf = vec![0u8; (W * H * 4) as usize];
        for y in 0..H {
            for x in 0..W {
                let o = ((y * W + x) * 4) as usize;
                buf[o] = (x * 11) as u8;
                buf[o + 1] = (y * 13) as u8;
                buf[o + 2] = ((x + y) * 7) as u8;
                buf[o + 3] = 255;
            }
        }
        buf
    }

    fn pixel(buf: &[u8], x: u32, y: u32) -> [u8; 4] {
        let o = ((y * W + x) * 4) as usize;
        [buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]
    }

    /// 区域外必须逐字节不变；区域内至少有一个像素变化。
    fn assert_outside_untouched(before: &[u8], after: &[u8], x: u32, y: u32, w: u32, h: u32) {
        for py in 0..H {
            for px in 0..W {
                let inside = px >= x && px < x + w && py >= y && py < y + h;
                if !inside {
                    assert_eq!(
                        pixel(before, px, py),
                        pixel(after, px, py),
                        "区域外像素 ({px},{py}) 被修改"
                    );
                }
            }
        }
        let changed =
            (y..y + h).any(|py| (x..x + w).any(|px| pixel(before, px, py) != pixel(after, px, py)));
        assert!(changed, "区域内像素应发生变化");
    }

    #[test]
    fn blur_only_touches_target_region() {
        let before = canvas();
        let mut after = before.clone();
        blur_region(&mut after, W, H, 4, 3, 12, 8, 2);
        assert_outside_untouched(&before, &after, 4, 3, 12, 8);
    }

    #[test]
    fn blur_radius_zero_is_noop() {
        let before = canvas();
        let mut after = before.clone();
        blur_region(&mut after, W, H, 4, 3, 12, 8, 0);
        assert_eq!(before, after);
    }

    #[test]
    fn blur_smooths_hard_edge_monotonically() {
        const BW: u32 = 16;
        const BH: u32 = 4;
        // 左黑右白，alpha 全 255。
        let mut buf = vec![0u8; (BW * BH * 4) as usize];
        for y in 0..BH {
            for x in 0..BW {
                let o = ((y * BW + x) * 4) as usize;
                let v = if x < BW / 2 { 0 } else { 255 };
                buf[o..o + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        blur_region(&mut buf, BW, BH, 0, 0, BW, BH, 2);
        // 边缘附近应出现中间灰，且从黑到白单调不降。
        let row: Vec<u8> = (0..BW)
            .map(|x| buf[((BH / 2 * BW + x) * 4) as usize])
            .collect();
        assert!(
            row.windows(2).all(|p| p[0] <= p[1]),
            "模糊后应从黑到白单调：{row:?}"
        );
        assert!(
            row.iter().any(|&v| v > 0 && v < 255),
            "硬边应被模糊出中间灰：{row:?}"
        );
    }

    #[test]
    fn blur_keeps_premultiplied_color_consistent() {
        // 预乘像素：不透明红 + 全透明。3 遍后 RGB 与 alpha 同步下降（约 132），
        // 反预乘仍是纯红；若用非预乘数据平均会出现暗边。
        let mut buf = vec![0u8; 2 * 4];
        buf[0..4].copy_from_slice(&[255, 0, 0, 255]);
        buf[4..8].copy_from_slice(&[0, 0, 0, 0]);
        blur_region(&mut buf, 2, 1, 0, 0, 2, 1, 1);
        assert!(buf[0] > 100 && buf[0] < 155, "R 应约 132，实际 {}", buf[0]);
        assert_eq!(buf[3], buf[0], "预乘后 alpha 必须与 RGB 同步");
        assert_eq!(buf[1], 0);
        assert_eq!(buf[2], 0);
    }

    #[test]
    fn blur_clips_out_of_bounds_region() {
        let before = canvas();
        let mut after = before.clone();
        // 起点在图内、宽高越界：只处理裁剪后的部分，不 panic。
        blur_region(&mut after, W, H, W - 4, H - 3, 999, 999, 2);
        assert_outside_untouched(&before, &after, W - 4, H - 3, 4, 3);

        // 完全在图像外：无操作。
        let mut untouched = before.clone();
        blur_region(&mut untouched, W, H, W, H, 4, 4, 2);
        assert_eq!(before, untouched);
    }

    #[test]
    fn mosaic_block_uses_mean_and_only_target_region() {
        let before = canvas();
        let mut after = before.clone();
        mosaic_region(&mut after, W, H, 4, 2, 12, 8, 4);
        assert_outside_untouched(&before, &after, 4, 2, 12, 8);

        // 每个 4×4 块内部必须均匀。
        for by in (2..10).step_by(4) {
            for bx in (4..16).step_by(4) {
                let first = pixel(&after, bx, by);
                for y in by..by + 4 {
                    for x in bx..bx + 4 {
                        assert_eq!(pixel(&after, x, y), first, "块 ({bx},{by}) 内应均匀");
                    }
                }
            }
        }

        // 左上块均值 = 原始 4×4 像素均值（四舍五入）。
        let mut sum = [0u32; 4];
        for y in 2..6 {
            for x in 4..8 {
                let p = pixel(&before, x, y);
                for (c, s) in sum.iter_mut().enumerate() {
                    *s += p[c] as u32;
                }
            }
        }
        let expect: [u8; 4] = std::array::from_fn(|c| ((sum[c] + 8) / 16) as u8);
        assert_eq!(pixel(&after, 4, 2), expect, "均值计算错误");
    }

    #[test]
    fn mosaic_block_larger_than_region_is_single_color() {
        let before = canvas();
        let mut after = before.clone();
        mosaic_region(&mut after, W, H, 2, 2, 10, 6, 64);
        let first = pixel(&after, 2, 2);
        for y in 2..8 {
            for x in 2..12 {
                assert_eq!(pixel(&after, x, y), first);
            }
        }
    }

    #[test]
    fn mosaic_block_one_is_noop() {
        let before = canvas();
        let mut after = before.clone();
        mosaic_region(&mut after, W, H, 4, 2, 12, 8, 1);
        assert_eq!(before, after);
    }

    #[test]
    fn short_buffer_is_ignored() {
        let mut buf = vec![0u8; 8];
        blur_region(&mut buf, W, H, 0, 0, W, H, 2);
        mosaic_region(&mut buf, W, H, 0, 0, W, H, 4);
        assert_eq!(buf, vec![0u8; 8]);
    }
}
