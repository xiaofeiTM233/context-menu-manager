// 桌面程序不附带控制台窗口，发布和调试构建都按 GUI 子系统链接。
#![windows_subsystem = "windows"]

// src/main.rs

use context_menu_manager::ui::RootView;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::*;

// 没有控制台时 panic 信息不会显示，写到临时目录以便事后查看。
fn install_panic_log() {
    std::panic::set_hook(Box::new(|info| {
        let path = std::env::temp_dir().join("context-menu-manager-crash.log");
        let _ = std::fs::write(&path, format!("{info}\n"));
    }));
}

fn main() {
    install_panic_log();
    application().with_assets(assets::AllAssets).run(|cx| {
        init(cx);
        Theme::global_mut(cx).font_family = "Microsoft YaHei UI".into();
        // 系统默认按需隐藏滚动条，设计上要常驻显示。
        Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);

        let options = WindowOptions {
            window_background: WindowBackgroundAppearance::MicaBackdrop,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(180.), px(90.)),
                size(px(1320.), px(860.)),
            ))),
            window_min_size: Some(size(px(1080.), px(680.))),
            ..TitleBar::window_options()
        };

        open_window(options, cx, |window, cx| {
            cx.new(|cx| RootView::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}
