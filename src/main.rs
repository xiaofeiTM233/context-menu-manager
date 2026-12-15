// 桌面程序不附带控制台窗口，发布和调试构建都按 GUI 子系统链接。
#![windows_subsystem = "windows"]

// src/main.rs

use std::os::windows::ffi::OsStrExt;

use context_menu_manager::ui::RootView;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::*;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNORMAL,
};

// 没有控制台时 panic 信息不会显示，写到临时目录以便事后查看。
fn install_panic_log() {
    std::panic::set_hook(Box::new(|info| {
        let path = std::env::temp_dir().join("context-menu-manager-crash.log");
        let _ = std::fs::write(&path, format!("{info}\n"));
    }));
}

// 判断当前进程是否已经拿到管理员令牌。
fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

// 以管理员身份重新拉起自身，原进程退出。
fn relaunch_elevated() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let operation: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
    let file: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut args: Vec<u16> = Vec::new();
    for arg in std::env::args().skip(1) {
        args.extend(arg.encode_utf16());
        args.push(' ' as u16);
    }
    args.push(0);

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) <= 32 {
        let text: Vec<u16> = "需要管理员权限才能运行。"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let title: Vec<u16> = "右键菜单管理器"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn main() {
    install_panic_log();
    if !is_elevated() && std::env::var_os("CM_NO_ELEVATE").is_none() {
        relaunch_elevated();
        return;
    }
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
