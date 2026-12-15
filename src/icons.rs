// src/icons.rs

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

use winreg::RegKey;
use winreg::enums::*;

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<Arc<Image>>>> = RefCell::new(HashMap::new());
}

/// 按图标来源取出可渲染的图像，结果按来源字符串缓存。
pub fn load(spec: Option<&str>) -> Option<Arc<Image>> {
    let spec = spec?.trim();
    if spec.is_empty() {
        return None;
    }
    if let Some(cached) = CACHE.with(|cache| cache.borrow().get(spec).cloned()) {
        return cached;
    }
    let image = extract(spec);
    CACHE.with(|cache| {
        cache.borrow_mut().insert(spec.to_string(), image.clone());
    });
    image
}

fn split_spec(spec: &str) -> (String, i32) {
    if let Some((path, index)) = spec.rsplit_once(',') {
        if let Ok(index) = index.trim().parse::<i32>() {
            return (path.trim().trim_matches('"').to_string(), index);
        }
    }
    (spec.trim().trim_matches('"').to_string(), 0)
}

fn expand_env(path: &str) -> String {
    let mut result = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            result.push('%');
            rest = after;
            continue;
        };
        let name = &after[..end];
        let value = std::env::var(name)
            .or_else(|_| std::env::var(name.to_ascii_uppercase()))
            .unwrap_or_default();
        result.push_str(&value);
        rest = &after[end + 1..];
    }
    result.push_str(rest);
    result
}

// 打开方式里常见只有 exe 文件名，需要从 App Paths 或 PATH 补全成绝对路径。
fn resolve_exe(name: &str) -> Option<String> {
    let name = name.trim_matches('"');
    if name.is_empty() || name.contains('\\') || name.contains('/') {
        return None;
    }

    for machine in [false, true] {
        let key = if machine {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        } else {
            RegKey::predef(HKEY_CURRENT_USER)
        };
        let path = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{name}");
        if let Ok(entry) = key.open_subkey_with_flags(&path, KEY_READ) {
            if let Ok(value) = entry.get_value::<String, _>("") {
                let value = value.trim_matches('"').to_string();
                if std::path::Path::new(&value).exists() {
                    return Some(value);
                }
            }
        }
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if candidate.exists() {
                return Some(candidate.display().to_string());
            }
        }
    }
    None
}

fn extract(spec: &str) -> Option<Arc<Image>> {
    let (raw_path, index) = split_spec(spec);
    let mut path = expand_env(&raw_path);
    if !std::path::Path::new(&path).exists() {
        // 命令字符串可能带参数，截到 .exe 为止再试一次。
        let lower = path.to_ascii_lowercase();
        if let Some(end) = lower.find(".exe") {
            path = path[..end + 4].trim_matches('"').to_string();
        }
    }
    if !std::path::Path::new(&path).exists() {
        if let Some(resolved) = resolve_exe(&path) {
            path = resolved;
        }
    }
    if !std::path::Path::new(&path).exists() {
        return None;
    }

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut large = std::ptr::null_mut();
    let count =
        unsafe { ExtractIconExW(wide.as_ptr(), index, &mut large, std::ptr::null_mut(), 1) };
    if count == 0 || large.is_null() {
        return None;
    }

    let rgba = unsafe { icon_to_rgba(large) };
    unsafe { DestroyIcon(large) };
    let (width, height, pixels) = rgba?;
    let png = encode_png(width, height, &pixels)?;
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, png)))
}

unsafe fn icon_to_rgba(icon: *mut c_void) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = ICONINFO::default();
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    if info.hbmColor.is_null() {
        unsafe {
            DeleteObject(info.hbmMask as _);
        }
        return None;
    }

    let mut bitmap = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            info.hbmColor as _,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bitmap as *mut _ as *mut c_void,
        )
    };
    if got == 0 {
        unsafe {
            DeleteObject(info.hbmColor as _);
            DeleteObject(info.hbmMask as _);
        }
        return None;
    }

    let width = bitmap.bmWidth.max(1) as u32;
    let height = bitmap.bmHeight.max(1) as u32;
    let hdc = unsafe { GetDC(std::ptr::null_mut()) };

    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width as i32;
    bmi.bmiHeader.biHeight = -(height as i32);
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut buffer = vec![0u8; (width * height * 4) as usize];
    let lines = unsafe {
        GetDIBits(
            hdc,
            info.hbmColor,
            0,
            height,
            buffer.as_mut_ptr() as *mut c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };

    unsafe {
        ReleaseDC(std::ptr::null_mut(), hdc);
        DeleteObject(info.hbmColor as _);
        DeleteObject(info.hbmMask as _);
    }

    if lines == 0 {
        return None;
    }

    for pixel in buffer.chunks_mut(4) {
        pixel.swap(0, 2);
    }

    if buffer.chunks(4).all(|pixel| pixel[3] == 0) {
        for pixel in buffer.chunks_mut(4) {
            let opaque = pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0;
            pixel[3] = if opaque { 255 } else { 0 };
        }
    }

    Some((width, height, buffer))
}

fn encode_png(width: u32, height: u32, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(pixels).ok()?;
    }
    Some(out)
}
