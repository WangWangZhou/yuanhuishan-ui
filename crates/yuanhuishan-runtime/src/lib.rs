//! `yuanhuishan-runtime` —— 多后端装配中心。
//!
//! ## 职责边界（开发文档 §14.9 多后端）
//! - core 只定义 `CanvasBackend` trait 与 `BackendKind`，**零依赖、不知道任何后端**；
//! - 各 `yuanhuishan-backend-*` crate 只实现 trait，**互不感知、互不可见**；
//! - **本 crate 是唯一允许同时依赖所有后端的地方**，负责按 feature 注册工厂。
//!
//! ## 加第三个后端 = 三步（机械动作，不动 core、不动已有后端）
//! 1. 新建 `crates/yuanhuishan-backend-xxx`，实现 `CanvasBackend`（照 assets/backend-method.rs）；
//! 2. 本 crate 的 Cargo.toml 加 optional 依赖 + feature；
//! 3. 下面 `BackendRegistry::new()` 里加一个 `#[cfg(feature = "backend-xxx")]` 分支。
//!
//! ## 四道闸（缺一道就不算数，见 backend-rules.md）
//! 1. boundary 绿：`crates/core` grep 不到新后端 crate 名；
//! 2. 黄金图多跑：新后端对现有场景 SSIM 达标（几何 ≥0.98 / 文字 ≥0.90 / 模糊 ≥0.95）；
//! 3. trait 无新增：若逼你改 `CanvasBackend` 签名才实现得了，先停下来想是不是抽象漏了；
//! 4. 能力走 `supports()`：缺能力返回 false + 上层降级，禁止 panic / 静默画错。

use yuanhuishan_core::backend::{BackendKind, CanvasBackend};

/// 后端构造闭包类型。
pub type BackendCtor = Box<dyn Fn(u32, u32) -> Option<Box<dyn CanvasBackend>> + Send + Sync>;

/// 后端注册表。支持：
/// - **编译期多选一**：只启用一个 feature 时，表里只有一项；
/// - **运行期同开分工**：多个 feature 同时启用时，表里有多项，
///   同一进程可按窗口/面板各 `create` 一个不同后端的实例（截图 tiny-skia + 控制面板 skia）。
pub struct BackendRegistry {
    ctors: Vec<(BackendKind, BackendCtor)>,
}

impl BackendRegistry {
    /// 按编译期 feature 收集可用后端。加后端 = 在这里加一个 cfg 分支。
    pub fn new() -> Self {
        let mut reg = Self { ctors: Vec::new() };

        #[cfg(feature = "backend-tiny-skia")]
        reg.register(
            BackendKind::TinySkia,
            Box::new(|w, h| {
                yuanhuishan_backend_tiny_skia::TinySkiaBackend::new(w, h)
                    .map(|b| Box::new(b) as Box<dyn CanvasBackend>)
            }),
        );

        #[cfg(feature = "backend-skia")]
        reg.register(
            BackendKind::Skia,
            Box::new(|w, h| {
                yuanhuishan_backend_skia::SkiaBackend::new(w, h)
                    .map(|b| Box::new(b) as Box<dyn CanvasBackend>)
            }),
        );

        // ---- 第三/第四后端样板：实现后把 cfg 打开即可 ----
        #[cfg(feature = "backend-canvas")]
        reg.register(BackendKind::Canvas, Box::new(|_w, _h| None)); // TODO(N2)
        #[cfg(feature = "backend-direct2d")]
        reg.register(BackendKind::Direct2D, Box::new(|_w, _h| None)); // TODO(N1 后)

        reg
    }

    pub fn register(&mut self, kind: BackendKind, ctor: BackendCtor) {
        self.ctors.retain(|(k, _)| *k != kind);
        self.ctors.push((kind, ctor));
    }

    /// 该后端在本构建中是否可用（真实判定，替代 core 里的占位常量）。
    pub fn is_available(&self, kind: BackendKind) -> bool {
        self.ctors.iter().any(|(k, _)| *k == kind)
    }

    /// 列出所有可用后端，供 CLI `yuanhuishan check backend` 与设置面板展示。
    pub fn available(&self) -> Vec<BackendKind> {
        self.ctors.iter().map(|(k, _)| *k).collect()
    }

    /// 创建指定后端的实例。不可用则返回 None（由调用方降级，不 panic）。
    pub fn create(&self, kind: BackendKind, w: u32, h: u32) -> Option<Box<dyn CanvasBackend>> {
        self.ctors.iter()
            .find(|(k, _)| *k == kind)
            .and_then(|(_, ctor)| ctor(w, h))
    }

    /// 创建默认后端（注册表第一项）。
    pub fn create_default(&self, w: u32, h: u32) -> Option<Box<dyn CanvasBackend>> {
        self.ctors.first()
            .and_then(|(_, ctor)| ctor(w, h))
    }
}

impl Default for BackendRegistry {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_reports_available_backends() {
        let reg = BackendRegistry::new();
        assert!(reg.is_available(BackendKind::TinySkia), "默认构建必须含 tiny-skia");
        assert!(!reg.is_available(BackendKind::Canvas), "canvas 后端未实现，不应注册");
    }

    #[test]
    fn create_returns_instance_for_available_backend() {
        let reg = BackendRegistry::new();
        let b = reg.create(BackendKind::TinySkia, 64, 48);
        assert!(b.is_some(), "tiny-skia 后端应能构造");
        let b = b.unwrap();
        assert_eq!((b.width(), b.height()), (64, 48));
        assert_eq!(b.rgba_bytes().len(), 64 * 48 * 4, "rgba_bytes 必须是预乘 RGBA");
    }

    #[test]
    fn create_returns_none_for_unavailable_backend() {
        let reg = BackendRegistry::new();
        assert!(reg.create(BackendKind::Canvas, 8, 8).is_none());
    }

    /// 运行期双后端同开：两个不同 kind 各持一个实例，互不干扰。
    #[test]
    fn dual_backend_coexist_in_one_process() {
        let reg = BackendRegistry::new();
        let a = reg.create(BackendKind::TinySkia, 32, 32);
        #[cfg(feature = "backend-skia")]
        let b = reg.create(BackendKind::Skia, 32, 32);
        assert!(a.is_some());
        #[cfg(feature = "backend-skia")]
        assert!(b.is_some());
    }
}
