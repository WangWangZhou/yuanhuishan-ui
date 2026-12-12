// 黄金图场景模板：新增一个黄金图场景时套用。
// 放 tests/golden/scenes/<name>.rs，被 golden.rs 收集。
// 双后端共用同一份场景函数，保证 WYSIWYG 可比。

use yuanhuishan_core::{Canvas2D, Rgba, BackendKind, create_backend};

/// 场景名即文件名。返回绘制好的 Canvas，供 save_png 出图比对。
pub fn scene() -> Canvas2D {
    let mut canvas = Canvas2D::from_backend(
        create_backend(BackendKind::TinySkia, 200, 200).unwrap(),
    );
    canvas.clear(Rgba::from_hex("#FFFFFF"));
    // ---- 在此编排该场景的绘制指令（双后端共用）----
    canvas.fill_rect(10.0, 10.0, 80.0, 28.0, Rgba::from_hex("#3399FF"));
    canvas.stroke_rect(10.0, 50.0, 80.0, 28.0, Rgba::from_hex("#FF0000"), 2.0, false);
    canvas.fill_rounded_rect(10.0, 90.0, 80.0, 28.0, 6.0, Rgba::from_hex("#00AA00"));
    // ------------------------------------------------
    canvas
}

// 阈值（dual_golden.py 分档）：
// 几何图元 SSIM >= 0.98
// 文字     SSIM >= 0.90
// 模糊/马赛克 SSIM >= 0.95
