// src/main.rs

use context_menu_manager::ui::RootView;
use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::*;

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);
        Theme::global_mut(cx).font_family = "Microsoft YaHei UI".into();

        let options = WindowOptions {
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
