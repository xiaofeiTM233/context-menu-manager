// src/ui/mod.rs

use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, ClipboardItem, Context, Div, Entity, FontWeight, Image,
    ImageFormat, InteractiveElement as _, IntoElement, ParentElement as _, Render, Rgba,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, hsla, img,
    linear_color_stop, linear_gradient, px, rgba,
};

use crate::model::{Layer, MenuEntry, Scope, Source, Variant};
use crate::registry;

// 「所有文件」对应注册表里的 `*` 类，与具体扩展名一样作为类型选择值。
const GLOBAL_CLASS: &str = "*";

fn global_variant() -> Variant {
    Variant {
        ext: GLOBAL_CLASS.to_string(),
        label: "所有文件".to_string(),
        progid: String::new(),
        perceived: String::new(),
        category: "",
        count: 0,
    }
}

// 设计令牌取自原型 styles/tokens.css 的明色主题，数值保持一一对应。

fn mica() -> Rgba {
    rgba(0xF4F4F6C2)
}
fn layer() -> Rgba {
    rgba(0xFFFFFFA8)
}
fn layer_strong() -> Rgba {
    rgba(0xFFFFFFDB)
}
fn layer_sunken() -> Rgba {
    rgba(0xFFFFFF66)
}
fn hover() -> Rgba {
    rgba(0x0000000B)
}
fn press() -> Rgba {
    rgba(0x00000012)
}
fn stroke() -> Rgba {
    rgba(0x00000013)
}
fn stroke_control() -> Rgba {
    rgba(0x0000003D)
}
fn text_1() -> Rgba {
    rgba(0x191919FF)
}
fn text_2() -> Rgba {
    rgba(0x5B5B5BFF)
}
fn text_3() -> Rgba {
    rgba(0x8A8A8AFF)
}
fn accent() -> Rgba {
    rgba(0x0067C0FF)
}
fn accent_bg() -> Rgba {
    rgba(0x0067C01A)
}
fn accent_stroke() -> Rgba {
    rgba(0x0067C042)
}
fn selected_bg() -> Rgba {
    rgba(0x0067C017)
}
fn success() -> Rgba {
    rgba(0x0F7B0FFF)
}
fn warn() -> Rgba {
    rgba(0x9D5D00FF)
}
fn warn_bg() -> Rgba {
    rgba(0x9D5D001A)
}
fn transparent() -> Rgba {
    rgba(0x00000000)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Scope(Scope),
    Enhance,
    Rules,
    Review,
    Settings,
    About,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Scope(scope) => scope.label(),
            Page::Enhance => "增强菜单",
            Page::Rules => "其他规则",
            Page::Review => "待审核",
            Page::Settings => "设置",
            Page::About => "关于",
        }
    }

    fn desc(self) -> &'static str {
        match self {
            Page::Scope(scope) => scope.desc(),
            Page::Enhance => "把多级级联菜单合并成单层，减少鼠标移动成本",
            Page::Rules => "针对子菜单顺序、滚动、图标等细节的细粒度开关",
            Page::Review => "被程序改写过、等待确认恢复的菜单项",
            Page::Settings => "外观、强调色、密度与备份策略",
            Page::About => "版本信息与注册表操作说明",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Page::Scope(scope) => scope_icon(scope),
            Page::Enhance => IconName::Sparkles,
            Page::Rules => IconName::ListChecks,
            Page::Review => IconName::ShieldAlert,
            Page::Settings => IconName::Settings,
            Page::About => IconName::Info,
        }
    }
}

fn scope_icon(scope: Scope) -> IconName {
    match scope {
        Scope::File => IconName::File,
        Scope::Folder => IconName::Folder,
        Scope::FolderBackground => IconName::FolderOpen,
        Scope::DesktopBackground => IconName::Monitor,
        Scope::Drive => IconName::HardDrive,
        Scope::New => IconName::Plus,
        Scope::SendTo => IconName::Send,
        Scope::OpenWith => IconName::ExternalLink,
        Scope::WinX => IconName::LayoutGrid,
        Scope::Win11 => IconName::Layers,
        Scope::Custom => IconName::Sparkles,
    }
}

struct PendingToggle {
    id: String,
    name: String,
    enabled: bool,
    count: usize,
    // 改写前需要临时取得登记位置的所有权
    ownership: bool,
}

#[derive(Clone)]
enum Row {
    Header { layer: Layer, count: usize },
    // MenuEntry 远大于 Header 变体，装箱后 Vec<Row> 的元素才不会按最大变体对齐而浪费空间
    Item(Box<MenuEntry>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Enabled,
    Disabled,
    ThirdParty,
    System,
}

impl Filter {
    const ALL: [Filter; 5] = [
        Filter::All,
        Filter::Enabled,
        Filter::Disabled,
        Filter::ThirdParty,
        Filter::System,
    ];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "全部",
            Filter::Enabled => "已启用",
            Filter::Disabled => "已禁用",
            Filter::ThirdParty => "第三方",
            Filter::System => "系统",
        }
    }

    fn matches(self, item: &MenuEntry) -> bool {
        match self {
            Filter::All => true,
            Filter::Enabled => item.enabled,
            Filter::Disabled => !item.enabled,
            Filter::ThirdParty => item.kind == Source::ThirdParty,
            Filter::System => item.kind == Source::System,
        }
    }
}

// 右键菜单各入口共用的点击回调，装箱后才能作为参数传给构造闭包
type ContextMenuHandler = Box<dyn Fn(&mut RootView, &mut Context<RootView>)>;

pub struct RootView {
    page: Page,
    scope: Scope,
    variant: Option<String>,
    variants: Vec<Variant>,
    items: Vec<MenuEntry>,
    counts: HashMap<Scope, usize>,
    query: Entity<InputState>,
    picker_query: Entity<InputState>,
    picker_open: bool,
    pending: Option<PendingToggle>,
    format_counts: HashMap<String, usize>,
    app_icon: std::sync::Arc<Image>,
    rows: Vec<Row>,
    picker_rows: Vec<Option<Variant>>,
    query_text: String,
    filter: Filter,
    selected: Option<String>,
    multi: std::collections::HashSet<String>,
    context_menu: Option<(f32, f32)>,
    strategy: crate::backup::Strategy,
    snapshots: Vec<crate::registry::Snapshot>,
    snapshot_open: bool,
    add_open: bool,
    add_name: Entity<InputState>,
    add_command: Entity<InputState>,
    add_scope: usize,
    detail_visible: bool,
    toast: Option<String>,
}

impl RootView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索名称、命令或注册表路径"));
        let picker_query = cx.new(|cx| InputState::new(window, cx).placeholder("搜索扩展名"));

        cx.subscribe_in(
            &query,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    this.query_text = this.query.read(cx).value().to_string();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.query_text = this.query.read(cx).value().to_string();
                    this.reload(cx);
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe_in(
            &picker_query,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    let first =
                        this.picker_rows.iter().skip(1).find_map(|row| {
                            row.clone().filter(|variant| variant.ext != GLOBAL_CLASS)
                        });
                    if let Some(variant) = first {
                        this.variant = Some(variant.ext);
                        this.picker_open = false;
                        this.selected = None;
                        this.reload(cx);
                    }
                }
                _ => {}
            },
        )
        .detach();

        let mut counts = HashMap::new();
        for scope in Scope::MENU {
            counts.insert(scope, registry::count_scope(scope));
        }

        let variants = registry::scan_variants();
        let mut format_counts = HashMap::new();
        for variant in &variants {
            format_counts.insert(variant.ext.clone(), registry::count_format(&variant.ext));
        }
        format_counts.insert(
            GLOBAL_CLASS.to_string(),
            registry::scan_scope(Scope::File, None).len(),
        );

        let debug_scope = std::env::var("CM_DEBUG_SCOPE").ok();
        let start_scope = match debug_scope.as_deref() {
            Some("openwith") => Scope::OpenWith,
            Some("sendto") => Scope::SendTo,
            Some("winx") => Scope::WinX,
            Some("win11") => Scope::Win11,
            Some("new") => Scope::New,
            Some("custom") => Scope::Custom,
            _ => Scope::File,
        };

        let debug_page = std::env::var("CM_DEBUG_PAGE").ok();
        let start_page = match debug_page.as_deref() {
            Some("review") => Page::Review,
            Some("enhance") => Page::Enhance,
            Some("rules") => Page::Rules,
            Some("settings") => Page::Settings,
            Some("about") => Page::About,
            _ => Page::Scope(start_scope),
        };

        let mut view = Self {
            page: start_page,
            scope: start_scope,
            variant: None,
            variants,
            items: Vec::new(),
            counts,
            query,
            picker_query,
            picker_open: std::env::var_os("CM_DEBUG_PICKER").is_some(),
            pending: None,
            format_counts,
            app_icon: std::sync::Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../assets/icon-256.png").to_vec(),
            )),
            rows: Vec::new(),
            picker_rows: Vec::new(),
            query_text: String::new(),
            filter: Filter::All,
            selected: None,
            multi: std::collections::HashSet::new(),
            context_menu: None,
            strategy: crate::backup::load_settings().strategy,
            snapshots: crate::registry::list_snapshots(),
            snapshot_open: false,
            add_open: false,
            add_name: cx.new(|cx| InputState::new(window, cx).placeholder("菜单项名称")),
            add_command: cx.new(|cx| {
                InputState::new(window, cx).placeholder("启动命令，例如 notepad.exe \"%1\"")
            }),
            add_scope: 0,
            detail_visible: true,
            toast: None,
        };
        if let Ok(ext) = std::env::var("CM_DEBUG_EXT")
            && view.variants.iter().any(|variant| variant.ext == ext)
        {
            view.variant = Some(ext);
        }
        view.reload(cx);
        view
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.items = match self.variant.as_deref() {
            Some(GLOBAL_CLASS) => registry::scan_scope(self.scope, None),
            None if self.scope == Scope::File => registry::scan_file_all(),
            ext => registry::scan_scope(self.scope, ext),
        };
        if let Some(selected) = &self.selected
            && !self.items.iter().any(|item| &item.id == selected)
        {
            self.selected = None;
        }
        cx.notify();
    }

    fn goto(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.picker_open = false;
        match page {
            Page::Scope(scope) => {
                self.scope = scope;
                self.filter = Filter::All;
                self.selected = None;
                if scope.has_types() {
                    // 进入场景默认停在「所有类型」，不替用户预选第一个格式。
                    let keep = self.variant.as_deref().is_some_and(|ext| {
                        ext == GLOBAL_CLASS || self.variants.iter().any(|v| v.ext == ext)
                    });
                    if !keep {
                        self.variant = None;
                    }
                }
                self.reload(cx);
            }
            _ => {
                self.items.clear();
                cx.notify();
            }
        }
    }

    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(item) = self.items.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        if item.locked {
            self.toast = Some(format!("「{}」是只读项", item.name));
            cx.notify();
            return;
        }
        // 需要取得所有权的改写会影响登记位置的权限，必须先确认
        let ownership = registry::needs_ownership(&item);
        if !item.related.is_empty() || ownership {
            self.pending = Some(PendingToggle {
                id: item.id.clone(),
                name: item.name.clone(),
                enabled: !item.enabled,
                count: item.related.len() + 1,
                ownership,
            });
            cx.notify();
            return;
        }
        self.perform_toggle(&item.id, cx);
    }

    fn toggle_multi(&mut self, id: &str, additive: bool, cx: &mut Context<Self>) {
        if additive {
            if !self.multi.remove(id) {
                self.multi.insert(id.to_string());
            }
        } else {
            self.multi.clear();
            self.multi.insert(id.to_string());
        }
        self.context_menu = None;
        cx.notify();
    }

    // 只对当前筛选后可见的条目执行批量启停。
    // 当前场景在注册表 / 文件系统里的位置，供「打开注册表位置」使用。
    fn current_scope_location(&self) -> crate::model::Location {
        if self.scope == Scope::OpenWith
            && let Some(ext) = self.variant.clone()
        {
            return crate::model::Location::Registry {
                machine: false,
                path: format!(
                    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}\\OpenWithList"
                ),
            };
        }
        if self.scope == Scope::SendTo
            && let Some(dir) = registry::sendto_dir()
        {
            return crate::model::Location::File(dir);
        }
        if self.scope == Scope::WinX
            && let Some(local) = dirs::data_local_dir()
        {
            return crate::model::Location::File(local.join("Microsoft\\Windows\\WinX"));
        }
        let root = self.scope.root_path();
        let (hive, rest) = match root.split_once('\\') {
            Some((hive, rest)) => (hive, rest),
            None => (root, ""),
        };
        let machine = matches!(hive, "HKLM" | "HKCR");
        let path = if hive == "HKCR" {
            format!("Classes\\{rest}")
        } else {
            rest.to_string()
        };
        crate::model::Location::Registry { machine, path }
    }

    fn batch_visible(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let targets: Vec<MenuEntry> = self
            .visible_items()
            .into_iter()
            .filter(|item| !item.locked && item.enabled != enabled)
            // 需要取得所有权的条目只在单独操作并确认后改写
            .filter(|item| !registry::needs_ownership(item))
            .collect();
        if targets.is_empty() {
            self.toast = Some("当前没有需要切换的条目".to_string());
            cx.notify();
            return;
        }

        let mut ok = 0usize;
        let mut failed = 0usize;
        for item in &targets {
            match registry::set_enabled(item, enabled, self.strategy) {
                Ok(()) => ok += 1,
                Err(_) => failed += 1,
            }
        }

        self.toast = Some(if failed == 0 {
            format!("已{} {ok} 项", if enabled { "启用" } else { "禁用" })
        } else {
            format!(
                "已{} {ok} 项，{failed} 项失败",
                if enabled { "启用" } else { "禁用" }
            )
        });
        self.multi.clear();
        self.context_menu = None;
        self.reload(cx);
    }

    fn batch_set(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let targets: Vec<MenuEntry> = self
            .items
            .iter()
            .filter(|item| self.multi.contains(&item.id))
            .cloned()
            .collect();
        if targets.is_empty() {
            self.context_menu = None;
            self.toast = Some("请先选择要操作的菜单项".to_string());
            cx.notify();
            return;
        }

        let mut ok = 0usize;
        let mut failed = 0usize;
        for item in &targets {
            if item.locked || item.enabled == enabled {
                continue;
            }
            match registry::set_enabled(item, enabled, self.strategy) {
                Ok(()) => ok += 1,
                Err(_) => failed += 1,
            }
        }

        self.context_menu = None;
        self.toast = Some(if failed == 0 {
            format!("已{} {ok} 项", if enabled { "启用" } else { "禁用" })
        } else {
            format!(
                "已{} {ok} 项，{failed} 项失败",
                if enabled { "启用" } else { "禁用" }
            )
        });
        self.multi.clear();
        self.reload(cx);
    }

    fn perform_toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(item) = self.items.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        self.pending = None;
        match registry::set_enabled(&item, !item.enabled, self.strategy) {
            Ok(()) => {
                self.toast = Some(if item.enabled {
                    format!("已禁用「{}」", item.name)
                } else {
                    format!("已启用「{}」", item.name)
                });
                self.reload(cx);
            }
            Err(err) => {
                self.toast = Some(format!("改写失败：{err}"));
                cx.notify();
            }
        }
    }

    fn visible_items(&self) -> Vec<MenuEntry> {
        let needle = self.query_text.trim().to_lowercase();
        self.items
            .iter()
            .filter(|item| self.filter.matches(item))
            .filter(|item| {
                if needle.is_empty() {
                    return true;
                }
                item.name.to_lowercase().contains(&needle)
                    // 值名本身常是程序标识，例如 OpenWithProgids 下的 Zed.ascx，只搜名称与命令会漏掉这类条目
                    || item
                        .raw_verb
                        .as_deref()
                        .is_some_and(|verb| verb.to_lowercase().contains(&needle))
                    || item
                        .command
                        .as_deref()
                        .is_some_and(|command| command.to_lowercase().contains(&needle))
                    || item.location.display().to_lowercase().contains(&needle)
            })
            .cloned()
            .collect()
    }

    fn selected_item(&self) -> Option<MenuEntry> {
        let id = self.selected.as_deref()?;
        self.items.iter().find(|item| item.id == id).cloned()
    }

    // 「全部」在文件页是全局项，在打开方式页是跨格式汇总，文案与数量都要区分。
    fn all_label(&self) -> &'static str {
        "所有类型"
    }

    fn all_meta(&self) -> String {
        format!("{} 种", self.variants.len())
    }

    fn current_variant(&self) -> Option<Variant> {
        let ext = self.variant.as_deref()?;
        self.variants.iter().find(|v| v.ext == ext).cloned()
    }
}

fn text(content: impl Into<SharedString>) -> Div {
    div().child(content.into())
}

// 权限表的一行：账户列占满剩余宽度并截断，权限列保持完整，表头行带底部分隔线。
fn permission_row(account: &str, access: &str, header: bool) -> AnyElement {
    let color = if header { text_3() } else { text_1() };
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(20.))
        .when(header, |el| el.border_b_1().border_color(stroke()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(color)
                .child(account.to_string()),
        )
        .child(
            div()
                .flex_none()
                .text_color(color)
                .child(access.to_string()),
        )
        .into_any_element()
}

// 副标题里的程序名：优先取启动命令的可执行文件名，取不到再退回来源类别。
fn brand_of(item: &MenuEntry) -> String {
    if let Some(command) = &item.command {
        let lower = command.to_lowercase();
        if let Some(index) = lower.find(".exe") {
            let head = &command[..index + 4];
            let path = head
                .trim_matches('"')
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(head)
                .trim_matches('"');
            if !path.is_empty() {
                return path
                    .trim_end_matches(".exe")
                    .trim_end_matches(".EXE")
                    .to_string();
            }
        }
    }
    match item.kind {
        Source::System => "Windows".to_string(),
        Source::ThirdParty => "第三方".to_string(),
        Source::User => "用户".to_string(),
        Source::Packaged => "打包应用".to_string(),
    }
}

fn tile_initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string())
}

fn tone_of(name: &str) -> f32 {
    let mut hash: u32 = 0;
    for byte in name.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(byte as u32);
    }
    (hash % 360) as f32 / 360.0
}

// 应用磁贴：按名称散列出色相，系统项固定为石墨灰，与原型 app-tile 一致。
// 行首图标：优先显示从 exe / 注册表 Icon 提取的真实图标，取不到再退回字母磁贴。
fn item_icon(item: &MenuEntry, size: f32) -> AnyElement {
    if let Some(image) = crate::icons::load(item.icon.as_deref()) {
        return gpui_kit::img(image)
            .flex_none()
            .w(px(size))
            .h(px(size))
            .into_any_element();
    }
    app_tile(&item.name, item.kind, size, size * 0.45).into_any_element()
}

fn app_tile(name: &str, kind: Source, size: f32, font: f32) -> Div {
    let radius = if size > 32.0 { 10.0 } else { 7.0 };
    let background = match kind {
        Source::System => linear_gradient(
            150.,
            linear_color_stop(hsla(0.58, 0.09, 0.65, 1.), 0.),
            linear_color_stop(hsla(0.58, 0.11, 0.47, 1.), 1.),
        ),
        _ => {
            let hue = tone_of(name);
            linear_gradient(
                150.,
                linear_color_stop(hsla(hue, 0.68, 0.56, 1.), 0.),
                linear_color_stop(hsla(hue + 0.078, 0.64, 0.42, 1.), 1.),
            )
        }
    };

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(radius))
        .bg(background)
        .text_size(px(font))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(0xFFFFFFFF))
        .child(tile_initial(name))
}

fn tag_colors(kind: Source) -> (Rgba, Rgba, Rgba) {
    match kind {
        Source::System => (text_2(), hover(), stroke()),
        Source::ThirdParty => (rgba(0x1B5C93FF), accent_bg(), accent_stroke()),
        Source::User => (rgba(0x8764B8FF), rgba(0x8764B81A), rgba(0x8764B83D)),
        Source::Packaged => (rgba(0x0B6A80FF), rgba(0x0B8CAA1A), rgba(0x0B8CAA38)),
    }
}

fn source_tag(kind: Source) -> Div {
    let (fg, bg, border) = tag_colors(kind);
    div()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(11.))
        .text_color(fg)
        .whitespace_nowrap()
        .flex_none()
        .child(kind.label())
}

fn dot(color: Rgba) -> Div {
    div().size(px(6.)).rounded(px(3.)).bg(color)
}

#[derive(Clone, Copy, PartialEq)]
enum ButtonKind {
    Outline,
    Accent,
    Subtle,
}

fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: &'static str,
    icon: IconName,
    kind: ButtonKind,
    handler: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> Stateful<Div> {
    let (bg, fg, border, icon_fg) = match kind {
        ButtonKind::Accent => (
            accent(),
            rgba(0xFFFFFFFF),
            rgba(0x00000000),
            rgba(0xFFFFFFFF),
        ),
        ButtonKind::Outline => (layer_strong(), text_1(), stroke(), text_2()),
        ButtonKind::Subtle => (transparent(), text_2(), transparent(), text_2()),
    };

    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .h(px(32.))
        .px(px(13.))
        .rounded(px(4.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .whitespace_nowrap()
        .cursor_pointer()
        .when(kind == ButtonKind::Outline, |el| {
            el.border_1().border_color(border)
        })
        .when(kind == ButtonKind::Subtle, |el| {
            el.border_1().border_color(transparent())
        })
        .hover(move |s| {
            if kind == ButtonKind::Accent {
                s.opacity(0.92)
            } else {
                s.bg(hover())
            }
        })
        .active(|s| s.bg(press()))
        .on_click(handler)
        .child(Icon::new(icon).size(px(15.)).text_color(icon_fg))
        .child(label)
}

fn icon_button(
    id: impl Into<gpui_kit::ElementId>,
    icon: IconName,
    pressed: bool,
    handler: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.))
        .rounded(px(4.))
        .bg(if pressed { hover() } else { transparent() })
        .text_color(text_2())
        .cursor_pointer()
        .hover(|s| s.bg(hover()))
        .active(|s| s.bg(press()))
        .on_click(handler)
        .child(Icon::new(icon).size(px(16.)).text_color(text_2()))
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toast = self.toast.clone();

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(mica())
            .text_color(text_1())
            .text_size(px(13.))
            .child(
                TitleBar::new().h(px(42.)).bg(transparent()).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .px(px(14.))
                        .child(img(self.app_icon.clone()).flex_none().w(px(22.)).h(px(22.)))
                        .child(
                            text("右键菜单管理器")
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(stroke())
                                .bg(layer_strong())
                                .text_size(px(10.5))
                                .text_color(text_2())
                                .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                        ),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(div().flex().flex_col().flex_1().min_w_0().min_h_0().child(
                        match self.page {
                            Page::Scope(_) => self.scope_page(cx),
                            Page::Review => self.review_page(cx),
                            Page::Enhance => self.enhance_page(cx),
                            Page::Rules => self.rules_page(cx),
                            Page::Settings => self.settings_page(cx),
                            Page::About => self.about_page(),
                        },
                    )),
            )
            .child(self.status_bar())
            .when(self.picker_open || self.context_menu.is_some(), |el| {
                el.child(
                    div()
                        .id("popup-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.picker_open = false;
                            this.context_menu = None;
                            cx.notify();
                        })),
                )
            })
            .when(self.add_open, |el| el.child(self.add_dialog(cx)))
            .when(self.snapshot_open, |el| el.child(self.snapshot_panel(cx)))
            .when_some(self.context_menu, |el, (x, y)| {
                el.child(self.context_menu_panel(x, y, cx))
            })
            .when_some(
                self.pending.as_ref().map(|pending| {
                    (
                        pending.id.clone(),
                        pending.name.clone(),
                        pending.enabled,
                        pending.count,
                        pending.ownership,
                    )
                }),
                |el, (id, name, enabled, count, ownership)| {
                    el.child(
                        div()
                            .id("confirm-mask")
                            .occlude()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rgba(0x00000026))
                            .child(
                                div()
                                    .w(px(380.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.))
                                    .p(px(18.))
                                    .rounded(px(8.))
                                    .bg(layer_strong())
                                    .border_1()
                                    .border_color(stroke())
                                    .shadow_lg()
                                    .child(
                                        text(if ownership {
                                            "需要取得所有权"
                                        } else {
                                            "批量操作"
                                        })
                                        .text_size(px(15.))
                                            .font_weight(FontWeight::SEMIBOLD),
                                    )
                                    .child(
                                        text(if ownership {
                                            format!(
                                                "「{name}」的登记位置当前账户只有读取权限，将临时取得所有权以{}，完成后恢复原有权限。该登记由系统维护，Windows 以后可能重新写入。确定吗？",
                                                if enabled { "启用" } else { "禁用" }
                                            )
                                        } else {
                                            format!(
                                                "将在 {count} 个扩展名下{}「{name}」，确定吗？",
                                                if enabled { "启用" } else { "禁用" }
                                            )
                                        })
                                        .text_size(px(12.5))
                                        .text_color(text_2()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .justify_end()
                                            .gap(px(8.))
                                            .child(button(
                                                "confirm-cancel",
                                                "取消",
                                                IconName::X,
                                                ButtonKind::Subtle,
                                                cx.listener(|this, _, _, cx| {
                                                    this.pending = None;
                                                    cx.notify();
                                                }),
                                            ))
                                            .child(button(
                                                "confirm-ok",
                                                "确定",
                                                IconName::Check,
                                                ButtonKind::Accent,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.perform_toggle(&id, cx);
                                                }),
                                            )),
                                    ),
                            ),
                    )
                },
            )
            .when_some(toast, |el, message| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(46.))
                        .left(px(0.))
                        .right(px(0.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px(px(14.))
                                .py(px(7.))
                                .rounded(px(6.))
                                .bg(rgba(0x2B2B2BF5))
                                .text_color(rgba(0xFFFFFFFF))
                                .text_size(px(12.))
                                .shadow_lg()
                                .child(message),
                        ),
                )
            })
    }
}

impl RootView {
    fn sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut scroll = div()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .id("nav-scroll")
            .pr(px(2.))
            .flex()
            .flex_col()
            .gap(px(4.));

        scroll = scroll.child(
            div()
                .mt(px(4.))
                .mb(px(4.))
                .px(px(12.))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text_3())
                .child("菜单场景"),
        );

        for scope in Scope::MENU {
            let count = self.counts.get(&scope).copied().unwrap_or(0);
            let page = Page::Scope(scope);
            scroll = scroll.child(self.nav_item(
                page,
                Some(count),
                self.page == page,
                Some(scope_icon(scope)),
                cx.listener(move |this, _, _, cx| this.goto(page, cx)),
            ));
        }

        scroll = scroll.child(
            div()
                .mt(px(14.))
                .mb(px(4.))
                .px(px(12.))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text_3())
                .child("增强与保护"),
        );

        for page in [Page::Enhance, Page::Rules, Page::Review] {
            let badge = if page == Page::Review {
                Some(crate::backup::pending_entries().len())
            } else {
                None
            };
            scroll = scroll.child(self.nav_item(
                page,
                badge,
                self.page == page,
                Some(page.icon()),
                cx.listener(move |this, _, _, cx| this.goto(page, cx)),
            ));
        }

        let mut footer = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(4.))
            .pt(px(8.))
            .mt(px(8.))
            .border_t_1()
            .border_color(stroke());

        for page in [Page::Settings, Page::About] {
            footer = footer.child(self.nav_item(
                page,
                None,
                self.page == page,
                Some(page.icon()),
                cx.listener(move |this, _, _, cx| this.goto(page, cx)),
            ));
        }

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(268.))
            .min_h_0()
            .px(px(8.))
            .pt(px(4.))
            .pb(px(8.))
            .gap(px(4.))
            .child(scroll)
            .child(footer)
            .into_any_element()
    }

    fn nav_item(
        &self,
        page: Page,
        count: Option<usize>,
        active: bool,
        icon: Option<IconName>,
        handler: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> AnyElement {
        let item = div()
            .id(SharedString::from(page.label()))
            .relative()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(38.))
            .px(px(12.))
            .rounded(px(4.))
            .bg(if active { hover() } else { transparent() })
            .cursor_pointer()
            .hover(move |s| s.bg(hover()))
            .active(|s| s.bg(press()))
            .on_click(handler)
            .when(active, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(9.))
                        .bottom(px(9.))
                        .w(px(3.))
                        .rounded(px(2.))
                        .bg(accent()),
                )
            })
            .when_some(icon, |el, icon| {
                el.child(Icon::new(icon).size(px(16.)).text_color(if active {
                    accent()
                } else {
                    text_2()
                }))
            })
            .child(
                text(page.label())
                    .text_size(px(13.5))
                    .text_color(text_1())
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .flex_1(),
            );

        match count {
            Some(n) if n > 0 => item
                .child(text(n.to_string()).text_size(px(11.5)).text_color(text_3()))
                .into_any_element(),
            _ => item.into_any_element(),
        }
    }

    fn scope_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let items = self.visible_items();
        let mut groups: Vec<(Layer, Vec<MenuEntry>)> = Vec::new();
        for item in items {
            match groups.last_mut() {
                Some((layer, bucket)) if *layer == item.layer => bucket.push(item),
                _ => groups.push((item.layer.clone(), vec![item])),
            }
        }

        let total = self
            .items
            .iter()
            .filter(|item| self.filter.matches(item))
            .count();
        let enabled = self.items.iter().filter(|item| item.enabled).count();

        let mut list_card = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(8.))
            .bg(layer())
            .border_1()
            .border_color(stroke())
            .shadow_sm()
            .child(self.list_head());

        let mut rows: Vec<Row> = Vec::new();
        for (layer, entries) in groups {
            if self.scope.has_types() {
                rows.push(Row::Header {
                    layer: layer.clone(),
                    count: entries.len(),
                });
            }
            rows.extend(entries.into_iter().map(|entry| Row::Item(Box::new(entry))));
        }
        self.rows = rows;

        if self.rows.is_empty() {
            list_card = list_card.child(self.empty_state());
        } else {
            let list = div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .id("item-list")
                .children((0..self.rows.len()).map(|index| self.render_row(index, cx)));
            list_card = list_card.child(list);
        }

        let mut body = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .gap(px(14.))
            .px(px(28.))
            .child(list_card);

        if self.detail_visible {
            body = body.child(self.detail(cx));
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(self.page_head(cx))
            .child(self.chips_row(total, enabled, cx))
            .when(self.scope.has_types(), |el| el.child(self.type_bar(cx)))
            .child(body)
            .into_any_element()
    }

    fn page_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let scope = self.scope;
        let query = self.query.clone();

        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(20.))
            .px(px(28.))
            .pt(px(16.))
            .pb(px(14.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        text(Page::Scope(scope).label())
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_1()),
                    )
                    .child(
                        div()
                            .mt(px(5.))
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(text_2())
                            .child(Page::Scope(scope).desc()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .h(px(32.))
                            .w(px(340.))
                            .px(px(9.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(stroke())
                            .bg(layer_strong())
                            .child(
                                Icon::new(IconName::Search)
                                    .size(px(15.))
                                    .text_color(text_3()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&query).appearance(false).cleanable(false)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(2.))
                                    .border_1()
                                    .border_color(stroke())
                                    .text_size(px(10.))
                                    .text_color(text_3())
                                    .child("Ctrl K"),
                            ),
                    )
                    .child(button(
                        "rescan",
                        "重新扫描",
                        IconName::RefreshCw,
                        ButtonKind::Outline,
                        cx.listener(|this, _, _, cx| {
                            this.variants = registry::scan_variants();
                            for scope in Scope::MENU {
                                let count = registry::count_scope(scope);
                                this.counts.insert(scope, count);
                            }
                            for variant in &this.variants {
                                let count = registry::count_format(&variant.ext);
                                this.format_counts.insert(variant.ext.clone(), count);
                            }
                            let count = registry::scan_scope(Scope::File, None).len();
                            this.format_counts.insert(GLOBAL_CLASS.to_string(), count);
                            registry::clear_permission_cache();
                            this.reload(cx);
                            this.toast = Some("已重新扫描注册表".to_string());
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        "backup",
                        "备份场景",
                        IconName::ScanLine,
                        ButtonKind::Outline,
                        cx.listener(|this, _, _, cx| {
                            let scope = this.scope;
                            match crate::registry::create_snapshot(scope, true, scope.label()) {
                                Ok(snapshot) => {
                                    this.toast = Some(format!(
                                        "已备份 {} 项到快照 {}",
                                        snapshot.entries, snapshot.created
                                    ));
                                    this.snapshots = crate::registry::list_snapshots();
                                }
                                Err(err) => this.toast = Some(format!("备份失败：{err}")),
                            }
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        "add",
                        "添加菜单项",
                        IconName::Plus,
                        ButtonKind::Accent,
                        cx.listener(|this, _, _, cx| {
                            this.add_open = true;
                            cx.notify();
                        }),
                    ))
                    .child(icon_button(
                        "detail-toggle",
                        IconName::PanelRight,
                        self.detail_visible,
                        cx.listener(|this, _, _, cx| {
                            this.detail_visible = !this.detail_visible;
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    }

    fn chips_row(&mut self, total: usize, enabled: usize, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(28.))
            .pb(px(10.));

        for filter in Filter::ALL {
            let active = self.filter == filter;
            row = row.child(
                div()
                    .id(SharedString::from(filter.label()))
                    .flex()
                    .items_center()
                    .h(px(26.))
                    .px(px(11.))
                    .rounded(px(13.))
                    .border_1()
                    .border_color(if active { accent_stroke() } else { stroke() })
                    .bg(if active { accent_bg() } else { layer_strong() })
                    .text_size(px(12.))
                    .text_color(if active { accent() } else { text_2() })
                    .cursor_pointer()
                    .hover(move |s| {
                        if active {
                            s
                        } else {
                            s.bg(hover()).text_color(text_1())
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter = filter;
                        cx.notify();
                    }))
                    .child(filter.label()),
            );
        }

        row = row
            .child(div().flex_1())
            .child(
                text(format!("共 {total} 项"))
                    .text_size(px(11.5))
                    .text_color(text_3()),
            )
            .child(
                div()
                    .id("enable-all")
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(px(4.))
                    .text_size(px(11.5))
                    .text_color(text_2())
                    .cursor_pointer()
                    .hover(|s| s.bg(hover()).text_color(text_1()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.batch_visible(true, cx);
                    }))
                    .child("全部启用"),
            )
            .child(
                div()
                    .id("disable-all")
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(px(4.))
                    .text_size(px(11.5))
                    .text_color(text_2())
                    .cursor_pointer()
                    .hover(|s| s.bg(hover()).text_color(text_1()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.batch_visible(false, cx);
                    }))
                    .child("全部禁用"),
            );

        let _ = enabled;
        row.into_any_element()
    }

    fn type_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // 「所有文件」只看全局 * 层，数量按登记项计，其余选项显示格式总数
        let global = self.variant.as_deref() == Some(GLOBAL_CLASS);
        let current = if global {
            "所有文件".to_string()
        } else {
            self.current_variant()
                .map(|v| format!("{} {}", v.ext, v.label))
                .unwrap_or_else(|| self.all_label().to_string())
        };
        let formats = self.variants.len();
        let meta = if global {
            format!(
                "{} 项",
                self.format_counts.get(GLOBAL_CLASS).copied().unwrap_or(0)
            )
        } else {
            format!("{formats} 种")
        };
        let open = self.picker_open;

        let trigger = div()
            .id("type-trigger")
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(30.))
            .w(px(268.))
            .px(px(10.))
            .rounded(px(4.))
            .border_1()
            .border_color(if open { accent() } else { stroke() })
            .bg(layer_strong())
            .cursor_pointer()
            .hover(|s| s.bg(hover()))
            .on_click(cx.listener(|this, _, window, cx| {
                this.picker_open = !this.picker_open;
                if this.picker_open {
                    // 打开即清空上次的筛选并聚焦搜索框，直接输入即可按类型过滤
                    this.picker_query.update(cx, |input, cx| {
                        input.set_value("", window, cx);
                        input.focus(window, cx);
                    });
                }
                cx.notify();
            }))
            .child(Icon::new(IconName::File).size(px(15.)).text_color(text_2()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(text_1())
                    .child(current),
            )
            .child(text(meta).text_size(px(11.)).text_color(text_3()))
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(px(13.))
                    .text_color(text_3()),
            );

        let mut wrap = div().relative().child(trigger);
        if open {
            wrap = wrap.child(gpui_kit::deferred(self.picker_panel(cx)).with_priority(20));
        }

        let mut quick = div().flex().items_center().gap(px(6.));
        for ext in [".txt", ".jpg", ".zip", ".pdf", ".mp4"] {
            let active = self.variant.as_deref() == Some(ext);
            let ext_owned: &'static str = ext;
            quick = quick.child(
                div()
                    .id(ext)
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .px(px(9.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(if active { accent_stroke() } else { stroke() })
                    .bg(if active { accent_bg() } else { layer_strong() })
                    .text_size(px(11.5))
                    .text_color(if active { accent() } else { text_2() })
                    .cursor_pointer()
                    .hover(move |s| if active { s } else { s.bg(hover()) })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.variant = Some(ext_owned.to_string());
                        this.picker_open = false;
                        this.selected = None;
                        this.reload(cx);
                    }))
                    .child(ext_owned),
            );
        }

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(28.))
            .pb(px(10.))
            .child(
                text("文件类型")
                    .flex_none()
                    .text_size(px(11.5))
                    .text_color(text_3()),
            )
            .child(wrap)
            .child(quick)
            .child(div().flex_1())
            .child(
                text(format!("共 {} 项", self.items.len()))
                    .text_size(px(11.))
                    .text_color(text_3()),
            )
            .into_any_element()
    }

    fn picker_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let needle = self
            .picker_query
            .read(cx)
            .value()
            .to_string()
            .to_lowercase();

        let mut rows: Vec<Option<Variant>> = vec![None];
        if self.scope == Scope::File {
            rows.push(Some(global_variant()));
        }
        for variant in self.variants.iter() {
            let matched = needle.is_empty()
                || variant.ext.to_lowercase().contains(&needle)
                || variant.label.to_lowercase().contains(&needle);
            if matched {
                rows.push(Some(variant.clone()));
            }
        }
        self.picker_rows = rows;

        let mut list = div()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .id("picker-list");
        for index in 0..self.picker_rows.len() {
            list = list.child(self.render_picker_row(index, cx));
        }

        div()
            .id("type-picker-panel")
            .occlude()
            .absolute()
            .top(px(34.))
            .left(px(0.))
            .w(px(420.))
            .h(px(366.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .rounded(px(6.))
            .bg(rgba(0xFCFCFDFF))
            .border_1()
            .border_color(stroke())
            .shadow_lg()
            .p(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(32.))
                    .px(px(8.))
                    .mb(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(stroke())
                    .bg(layer())
                    .child(
                        Icon::new(IconName::Search)
                            .size(px(14.))
                            .text_color(text_3()),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.picker_query)
                                .appearance(false)
                                .cleanable(false),
                        ),
                    ),
            )
            .child(list)
            .child(
                div()
                    .px(px(10.))
                    .pt(px(4.))
                    .text_size(px(10.5))
                    .text_color(text_3())
                    .child(format!(
                        "共 {} 种格式，输入以筛选",
                        self.picker_rows.len().saturating_sub(1)
                    )),
            )
            .into_any_element()
    }

    fn render_picker_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.picker_rows.get(index) else {
            return div().into_any_element();
        };

        let Some(variant) = row.clone() else {
            return div()
                .id("pick-all")
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(30.))
                .w(px(388.))
                .pl(px(10.))
                .pr(px(10.))
                .rounded(px(4.))
                .bg(if self.variant.is_none() {
                    selected_bg()
                } else {
                    transparent()
                })
                .cursor_pointer()
                .hover(|s| s.bg(hover()))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.variant = None;
                    this.picker_open = false;
                    this.selected = None;
                    this.reload(cx);
                }))
                .child(
                    div()
                        .w(px(64.))
                        .text_size(px(12.))
                        .text_color(accent())
                        .child("全部"),
                )
                .child(
                    div()
                        .w(px(224.))
                        .text_size(px(12.5))
                        .text_color(text_1())
                        .child(self.all_label()),
                )
                .child(
                    div().w(px(56.)).flex().justify_end().child(
                        text(self.all_meta())
                            .text_size(px(11.))
                            .text_color(text_3()),
                    ),
                )
                .into_any_element();
        };

        let active = self.variant.as_deref() == Some(variant.ext.as_str());
        let ext = variant.ext.clone();

        div()
            .id(format!("pick-{}", variant.ext))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(30.))
            .w(px(388.))
            .pl(px(10.))
            .pr(px(10.))
            .rounded(px(4.))
            .bg(if active { selected_bg() } else { transparent() })
            .cursor_pointer()
            .hover(move |s| if active { s } else { s.bg(hover()) })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.variant = Some(ext.clone());
                this.picker_open = false;
                this.selected = None;
                this.reload(cx);
            }))
            .child(
                div()
                    .w(px(64.))
                    .text_size(px(12.))
                    .text_color(accent())
                    .child(variant.ext.clone()),
            )
            .child(
                div()
                    .w(px(224.))
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(text_1())
                    .child(variant.label.clone()),
            )
            .child(
                div().w(px(56.)).flex().justify_end().child(
                    text(format!(
                        "{} 项",
                        self.format_counts.get(&variant.ext).copied().unwrap_or(0)
                    ))
                    .text_size(px(11.))
                    .text_color(text_3()),
                ),
            )
            .into_any_element()
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        match &self.rows[index] {
            Row::Header { layer, count } => self.group_head(layer, *count),
            Row::Item(item) => self.row(item, cx),
        }
    }

    fn list_head(&self) -> AnyElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(34.))
            .px(px(14.))
            .bg(layer_sunken())
            .border_b_1()
            .border_color(stroke())
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_3())
            .child(div().w(px(20.)))
            .child(div().flex_1().child("名称"))
            .child(div().w(px(84.)).child("来源"))
            .child(div().w(px(74.)).flex().justify_end().child("状态"))
            .into_any_element()
    }

    fn group_head(&self, layer: &Layer, count: usize) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(7.))
            .bg(layer_sunken())
            .border_b_1()
            .border_color(stroke())
            .child(
                text(layer.title())
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(text_2()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(10.5))
                    .text_color(text_3())
                    .child(layer.registry_hint()),
            )
            .child(
                text(format!("{count} 项"))
                    .text_size(px(10.5))
                    .text_color(text_3()),
            )
            .into_any_element()
    }

    fn row(&self, item: &MenuEntry, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected.as_deref() == Some(item.id.as_str());
        let marked = self.multi.contains(&item.id);
        let id_select = item.id.clone();
        let id_toggle = item.id.clone();
        let enabled = item.enabled;
        let locked = item.locked;
        let subtitle = format!("{} · {}", brand_of(item), item.location.display());

        let checkbox = div()
            .id(format!("cb-{}", item.id))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(18.))
            .rounded(px(4.))
            .border_1()
            .border_color(if enabled { accent() } else { stroke_control() })
            .bg(if enabled { accent() } else { layer_strong() })
            .cursor_pointer()
            .when(locked, |el| el.opacity(0.5))
            .when(enabled, |el| {
                el.child(
                    Icon::new(IconName::Check)
                        .size(px(12.))
                        .text_color(rgba(0xFFFFFFFF)),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle(&id_toggle, cx);
            }));

        div()
            .id(item.id.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(56.))
            .px(px(14.))
            .py(px(8.))
            .border_b_1()
            .border_color(stroke())
            .bg(if marked || selected {
                selected_bg()
            } else {
                transparent()
            })
            .cursor_pointer()
            .hover(move |s| if selected || marked { s } else { s.bg(hover()) })
            .on_click(cx.listener({
                let id = id_select.clone();
                move |this, event: &gpui_kit::ClickEvent, _, cx| {
                    let additive = event.modifiers().shift || event.modifiers().control;
                    if additive {
                        this.toggle_multi(&id, true, cx);
                    } else {
                        this.selected = Some(id.clone());
                        this.multi.clear();
                        this.context_menu = None;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener({
                    let id = id_select.clone();
                    move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                        if !this.multi.contains(&id) {
                            this.multi.clear();
                            this.multi.insert(id.clone());
                        }
                        this.selected = Some(id.clone());
                        let position = event.position;
                        this.context_menu = Some((f32::from(position.x), f32::from(position.y)));
                        cx.notify();
                    }
                }),
            )
            .when(selected, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .bottom(px(0.))
                        .w(px(2.))
                        .bg(accent()),
                )
            })
            .child(div().w(px(20.)).flex().justify_center().child(checkbox))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(item_icon(item, 28.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .min_w_0()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if enabled { text_1() } else { text_3() })
                                            .child(item.name.clone()),
                                    )
                                    .when(locked, |el| {
                                        el.child(
                                            Icon::new(IconName::Lock)
                                                .size(px(13.))
                                                .text_color(text_3()),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .font_family("Consolas")
                                    .text_size(px(11.))
                                    .text_color(text_3())
                                    .child(subtitle),
                            ),
                    ),
            )
            .child(
                div()
                    .w(px(84.))
                    .flex()
                    .items_center()
                    .child(source_tag(item.kind)),
            )
            .child(
                div()
                    .w(px(74.))
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .text_color(if locked {
                        text_3()
                    } else if enabled {
                        success()
                    } else {
                        text_3()
                    })
                    .child(dot(if locked {
                        text_3()
                    } else if enabled {
                        success()
                    } else {
                        rgba(0x8A8A8A80)
                    }))
                    .child(if locked {
                        "受保护"
                    } else if enabled {
                        "已启用"
                    } else {
                        "已禁用"
                    }),
            )
            .into_any_element()
    }

    fn empty_state(&self) -> AnyElement {
        let title = if self.scope == Scope::Custom {
            "还没有自定义项"
        } else {
            "没有找到匹配的菜单项"
        };
        let note = if self.scope == Scope::Custom {
            Some("点右上角「添加菜单项」登记，随时可以移除")
        } else {
            self.scope.pending_note()
        };

        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .py(px(60.))
            .child(
                Icon::new(IconName::Search)
                    .size(px(28.))
                    .text_color(text_3()),
            )
            .child(text(title).text_size(px(13.)).text_color(text_2()))
            .when_some(note, |el, note| {
                el.child(text(note).text_size(px(11.5)).text_color(text_3()))
            })
            .into_any_element()
    }

    fn detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .id("detail-panel")
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(8.))
            .bg(layer())
            .border_1()
            .border_color(stroke())
            .shadow_sm();

        match self.selected_item() {
            None => {
                let enabled = self.items.iter().filter(|item| item.enabled).count();
                let total = self.items.len();
                let third = self
                    .items
                    .iter()
                    .filter(|item| item.kind == Source::ThirdParty)
                    .count();
                let locked = self.items.iter().filter(|item| item.locked).count();

                let root_path = if self.scope == Scope::OpenWith {
                    self.variant
                        .as_deref()
                        .map(|ext| {
                            format!(
                                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}\\OpenWithList"
                            )
                        })
                        .unwrap_or_else(|| self.scope.root_path().to_string())
                } else {
                    self.scope.root_path().to_string()
                };

                let mut preview = div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .p(px(8.))
                    .rounded(px(6.))
                    .bg(layer_strong())
                    .border_1()
                    .border_color(stroke());

                for item in self.items.iter().take(7) {
                    preview = preview.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(24.))
                            .px(px(6.))
                            .rounded(px(4.))
                            .child(item_icon(item, 18.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(if item.enabled { text_1() } else { text_3() })
                                    .child(item.name.clone()),
                            )
                            .when(!item.enabled, |el| {
                                el.child(text("已隐藏").text_size(px(10.)).text_color(text_3()))
                            }),
                    );
                }

                panel = panel
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(app_tile(
                                Page::Scope(self.scope).label(),
                                Source::System,
                                42.,
                                17.,
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .child(
                                        text(Page::Scope(self.scope).label())
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(text_1()),
                                    )
                                    .child(
                                        div()
                                            .mt(px(2.))
                                            .text_size(px(11.5))
                                            .text_color(text_3())
                                            .child(format!(
                                                "{total} 个菜单项 · {enabled} 个已启用"
                                            )),
                                    ),
                            ),
                    )
                    .child(text("菜单预览").text_size(px(10.5)).text_color(text_3()))
                    .child(preview)
                    .child(self.detail_field("注册表根路径", &root_path))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .py(px(2.))
                            .child(text("第三方项").text_size(px(11.5)).text_color(text_2()))
                            .child(
                                text(format!("{third} 个"))
                                    .text_size(px(11.5))
                                    .text_color(text_1()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .py(px(2.))
                            .child(text("受保护项").text_size(px(11.5)).text_color(text_2()))
                            .child(
                                text(format!("{locked} 个"))
                                    .text_size(px(11.5))
                                    .text_color(text_1()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(warn_bg())
                            .border_1()
                            .border_color(rgba(0x9D5D0033))
                            .child(Icon::new(IconName::Info).size(px(14.)).text_color(warn()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.))
                                    .text_color(warn())
                                    .child("禁用只写入 LegacyDisable，不删除任何注册表键，随时可以恢复。"),
                            ),
                    )
                    .child({
                        let scope_location = self.current_scope_location();
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(button(
                                "open-regedit",
                                "打开注册表位置",
                                IconName::ExternalLink,
                                ButtonKind::Subtle,
                                cx.listener(move |this, _, _, cx| {
                                    match registry::reveal_location(&scope_location) {
                                        Ok(()) => {}
                                        Err(err) => {
                                            this.toast = Some(format!("打开失败：{err}"));
                                            cx.notify();
                                        }
                                    }
                                }),
                            ))
                            .child(button(
                                "snapshots",
                                "快照",
                                IconName::RotateCw,
                                ButtonKind::Subtle,
                                cx.listener(|this, _, _, cx| {
                                    this.snapshots = crate::registry::list_snapshots();
                                    this.snapshot_open = !this.snapshot_open;
                                    cx.notify();
                                }),
                            ))
                    });
            }
            Some(item) => {
                let (fg, bg, border) = tag_colors(item.kind);
                panel = panel
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(item_icon(&item, 42.))
                            .child(
                                div()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(text_1())
                                            .child(item.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .mt(px(2.))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .px(px(6.))
                                                    .rounded(px(3.))
                                                    .bg(bg)
                                                    .border_1()
                                                    .border_color(border)
                                                    .text_size(px(10.5))
                                                    .text_color(fg)
                                                    .child(item.kind.label()),
                                            )
                                            .child(
                                                text(if item.enabled {
                                                    "已启用"
                                                } else {
                                                    "已禁用"
                                                })
                                                .text_size(px(11.))
                                                .text_color(if item.enabled {
                                                    success()
                                                } else {
                                                    text_3()
                                                }),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(layer_sunken())
                            .border_1()
                            .border_color(stroke())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        text("在右键菜单中显示")
                                            .text_size(px(13.))
                                            .text_color(text_1()),
                                    )
                                    .child({
                                        // 打开方式改写的是登记值而非 LegacyDisable，只读项的原因在备注与权限信息里
                                        let hint = if item.locked {
                                            "只读项，原因见权限信息与备注"
                                        } else if self.scope == Scope::OpenWith {
                                            "移除或写回对应的登记值"
                                        } else {
                                            "写入或移除 LegacyDisable"
                                        };
                                        text(hint).text_size(px(11.)).text_color(text_3())
                                    }),
                            )
                            .child({
                                let id = item.id.clone();
                                let enabled = item.enabled;
                                div()
                                    .id(format!("sw-{}", id))
                                    .flex()
                                    .items_center()
                                    .w(px(40.))
                                    .h(px(20.))
                                    .px(px(3.))
                                    .rounded(px(10.))
                                    .bg(if enabled { accent() } else { rgba(0x0000004D) })
                                    .cursor_pointer()
                                    .when(enabled, |el| el.justify_end())
                                    .when(!enabled, |el| el.justify_start())
                                    .when(item.locked, |el| el.opacity(0.45))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle(&id, cx);
                                    }))
                                    .child(div().size(px(14.)).rounded(px(7.)).bg(rgba(0xFFFFFFFF)))
                            }),
                    );

                // 主操作独占一行占满宽度，次要操作小一号排在下一行
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child({
                            // 后面的字段还要用到 item，闭包只拿 id 的副本
                            let id = item.id.clone();
                            button(
                                "toggle-item",
                                if item.enabled {
                                    "禁用此项"
                                } else {
                                    "启用此项"
                                },
                                if item.enabled {
                                    IconName::CircleX
                                } else {
                                    IconName::CircleCheck
                                },
                                ButtonKind::Outline,
                                cx.listener(move |this, _, _, cx| this.toggle(&id, cx)),
                            )
                            .w_full()
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .when(item.scope == Scope::Custom, |el| {
                                    let remove_path = match &item.location {
                                        crate::model::Location::Registry { path, .. } => {
                                            path.clone()
                                        }
                                        crate::model::Location::File(path) => {
                                            path.display().to_string()
                                        }
                                    };
                                    el.child(button(
                                        "remove-custom",
                                        "移除",
                                        IconName::X,
                                        ButtonKind::Subtle,
                                        cx.listener(move |this, _, _, cx| {
                                            match registry::delete_registry_key(false, &remove_path)
                                            {
                                                Ok(()) => {
                                                    this.toast = Some("已移除自定义项".to_string());
                                                    this.selected = None;
                                                    this.reload(cx);
                                                }
                                                Err(err) => {
                                                    this.toast = Some(format!("移除失败：{err}"));
                                                    cx.notify();
                                                }
                                            }
                                        }),
                                    ))
                                })
                                .child({
                                    let location = item.location.clone();
                                    button(
                                        "open-item-location",
                                        "打开位置",
                                        IconName::ExternalLink,
                                        ButtonKind::Subtle,
                                        cx.listener(move |this, _, _, cx| {
                                            match registry::reveal_location(&location) {
                                                Ok(()) => {}
                                                Err(err) => {
                                                    this.toast = Some(format!("打开失败：{err}"));
                                                    cx.notify();
                                                }
                                            }
                                        }),
                                    )
                                })
                                .child({
                                    let path = item.location.display();
                                    button(
                                        "copy-path",
                                        "复制路径",
                                        IconName::Copy,
                                        ButtonKind::Subtle,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                path.clone(),
                                            ));
                                            this.toast = Some("路径已复制".to_string());
                                            cx.notify();
                                        }),
                                    )
                                }),
                        ),
                );

                panel = panel.child(self.detail_field("登记位置", &item.location.display()));
                if let Some(command) = item.command.clone() {
                    panel = panel.child(self.detail_field("启动命令", &command));
                }
                if let Some(note) = item.note.clone() {
                    panel = panel.child(self.detail_field("备注", &note));
                }
                if let Some(permissions) = registry::entry_permissions(&item) {
                    panel = panel.child(self.permission_table(&permissions));
                }
            }
        }

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(336.))
            .min_h_0()
            .overflow_hidden()
            .rounded(px(8.))
            .bg(layer())
            .border_1()
            .border_color(stroke())
            .shadow_sm()
            .child(panel)
            .into_any_element()
    }

    // 权限信息按账户逐行列出，账户名与长 SID 截断显示，避免撑破面板。
    fn permission_table(&self, locations: &[registry::KeyPermissions]) -> AnyElement {
        let mut body = div().flex().flex_col().gap(px(8.));
        for location in locations {
            let mut rows = div().flex().flex_col();
            rows = rows.child(permission_row("账户", "权限", true));
            for entry in &location.entries {
                let access = format!(
                    "{}{}",
                    if entry.allowed { "允许 " } else { "拒绝 " },
                    entry.access
                );
                rows = rows.child(permission_row(&entry.account, &access, false));
            }
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .gap(px(6.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(text_1())
                                    .child(location.title.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(text_3())
                                    .child(location.conclusion),
                            ),
                    )
                    .child(rows),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(text("权限信息").text_size(px(10.5)).text_color(text_3()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(9.))
                    .py(px(7.))
                    .rounded(px(4.))
                    .bg(layer_strong())
                    .border_1()
                    .border_color(stroke())
                    .text_size(px(11.))
                    .child(body),
            )
            .into_any_element()
    }

    fn detail_field(&self, label: &str, value: &str) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                text(label.to_string())
                    .text_size(px(10.5))
                    .text_color(text_3()),
            )
            .child(
                div()
                    .px(px(9.))
                    .py(px(7.))
                    .rounded(px(4.))
                    .bg(layer_strong())
                    .border_1()
                    .border_color(stroke())
                    .text_size(px(11.))
                    .text_color(text_1())
                    .child(value.to_string()),
            )
            .into_any_element()
    }

    // 待审核：列出备份文件里尚未恢复的条目，可逐条恢复或丢弃。
    fn review_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let entries = crate::backup::pending_entries();
        let mut list = div()
            .id("review-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .flex()
            .flex_col();

        if entries.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .py(px(80.))
                    .child(
                        Icon::new(IconName::ShieldAlert)
                            .size(px(28.))
                            .text_color(text_3()),
                    )
                    .child(
                        text("没有待恢复的条目")
                            .text_size(px(13.))
                            .text_color(text_2()),
                    )
                    .child(
                        text("使用「备份启停」禁用条目后，原始数据会出现在这里等待恢复")
                            .text_size(px(11.5))
                            .text_color(text_3()),
                    ),
            );
        } else {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(34.))
                    .px(px(14.))
                    .bg(layer_sunken())
                    .border_b_1()
                    .border_color(stroke())
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(text_3())
                    .child(div().flex_1().child("名称"))
                    .child(div().w(px(120.)).child("场景"))
                    .child(div().w(px(150.)).child("停用时间"))
                    .child(div().w(px(140.)).child("操作")),
            );
        }

        for entry in entries {
            let id_restore = entry.id.clone();
            let id_drop = entry.id.clone();
            let name = entry.name.clone();
            let scope = entry.scope.clone();
            let disabled_at = entry.disabled_at.clone();
            let hive = entry.hive.clone();
            let path = entry.path.clone();

            list = list.child(
                div()
                    .id(format!("review-{}", entry.id))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .min_h(px(52.))
                    .px(px(14.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(stroke())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().text_size(px(13.)).child(name))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(10.5))
                                    .text_color(text_3())
                                    .child(format!("{hive}\\{path}")),
                            ),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .text_size(px(12.))
                            .text_color(text_2())
                            .child(scope),
                    )
                    .child(
                        div()
                            .w(px(150.))
                            .text_size(px(11.5))
                            .text_color(text_3())
                            .child(disabled_at),
                    )
                    .child(
                        div()
                            .w(px(140.))
                            .flex()
                            .gap(px(6.))
                            .child(button(
                                "review-restore",
                                "恢复",
                                IconName::RotateCw,
                                ButtonKind::Outline,
                                cx.listener(move |this, _, _, cx| {
                                    let target = this
                                        .items
                                        .iter()
                                        .find(|item| item.id == id_restore)
                                        .cloned();
                                    let result = match target {
                                        Some(item) => crate::registry::set_enabled(
                                            &item,
                                            true,
                                            crate::backup::Strategy::Backup,
                                        ),
                                        None => crate::registry::restore_backup_entry(&id_restore),
                                    };
                                    match result {
                                        Ok(()) => {
                                            this.toast = Some("已恢复".to_string());
                                            cx.notify();
                                        }
                                        Err(err) => {
                                            this.toast = Some(format!("恢复失败：{err}"));
                                            cx.notify();
                                        }
                                    }
                                }),
                            ))
                            .child(button(
                                "review-drop",
                                "丢弃",
                                IconName::X,
                                ButtonKind::Subtle,
                                cx.listener(move |this, _, _, cx| {
                                    crate::backup::take(&id_drop);
                                    this.toast = Some("已丢弃该备份".to_string());
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .px(px(28.))
                    .pt(px(16.))
                    .pb(px(14.))
                    .child(
                        text("待审核")
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        div()
                            .mt(px(5.))
                            .text_size(px(12.5))
                            .text_color(text_2())
                            .child("被程序改写过、等待确认恢复的菜单项"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .mx(px(28.))
                    .mb(px(8.))
                    .rounded(px(8.))
                    .bg(layer())
                    .border_1()
                    .border_color(stroke())
                    .shadow_sm()
                    .overflow_hidden()
                    .child(list),
            )
            .into_any_element()
    }

    // 增强菜单：一键登记常用菜单项。
    fn enhance_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("enhance-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .flex()
            .flex_col();

        for item in crate::tweaks::ENHANCEMENTS.iter() {
            let enabled = item.enabled();
            let id = item.id;
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .min_h(px(64.))
                    .px(px(16.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(stroke())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                text(item.name)
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(text_3())
                                    .child(item.desc),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(10.5))
                                    .text_color(text_3())
                                    .child(format!("HKCU\\{}", item.path)),
                            ),
                    )
                    .child({
                        let target = crate::tweaks::ENHANCEMENTS
                            .iter()
                            .find(|entry| entry.id == id)
                            .map(|entry| entry.id);
                        let enabled_now = enabled;
                        div()
                            .id(format!("enh-{id}"))
                            .flex()
                            .items_center()
                            .w(px(40.))
                            .h(px(20.))
                            .px(px(3.))
                            .rounded(px(10.))
                            .bg(if enabled_now {
                                accent()
                            } else {
                                rgba(0x0000004D)
                            })
                            .cursor_pointer()
                            .when(enabled_now, |el| el.justify_end())
                            .when(!enabled_now, |el| el.justify_start())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let Some(target) = target else { return };
                                let Some(entry) = crate::tweaks::ENHANCEMENTS
                                    .iter()
                                    .find(|entry| entry.id == target)
                                else {
                                    return;
                                };
                                match crate::tweaks::set_enhancement(entry, !enabled_now) {
                                    Ok(()) => {
                                        this.toast = Some(format!(
                                            "已{}「{}」",
                                            if enabled_now { "移除" } else { "添加" },
                                            entry.name
                                        ));
                                    }
                                    Err(err) => this.toast = Some(format!("操作失败：{err}")),
                                }
                                cx.notify();
                            }))
                            .child(div().size(px(14.)).rounded(px(7.)).bg(rgba(0xFFFFFFFF)))
                    }),
            );
        }

        self.standard_page(
            "增强菜单",
            "把多级级联菜单合并成单层，减少鼠标移动成本",
            list,
        )
    }

    // 其他规则：细粒度的注册表开关。
    fn rules_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("rules-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .flex()
            .flex_col();

        for rule in crate::tweaks::RULES.iter() {
            let enabled = rule.enabled();
            let current = rule.current();
            let id = rule.id;
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .min_h(px(64.))
                    .px(px(16.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(stroke())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                text(rule.name)
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(text_3())
                                    .child(rule.desc),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(10.5))
                                    .text_color(text_3())
                                    .child(format!(
                                        "HKCU\\{}\\{} = {}",
                                        rule.path,
                                        rule.value,
                                        if current.is_empty() {
                                            "（未设置）"
                                        } else {
                                            &current
                                        }
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_2())
                            .child(if enabled {
                                rule.on_label
                            } else {
                                rule.off_label
                            }),
                    )
                    .child({
                        let enabled_now = enabled;
                        div()
                            .id(format!("rule-{id}"))
                            .flex()
                            .items_center()
                            .w(px(40.))
                            .h(px(20.))
                            .px(px(3.))
                            .rounded(px(10.))
                            .bg(if enabled_now {
                                accent()
                            } else {
                                rgba(0x0000004D)
                            })
                            .cursor_pointer()
                            .when(enabled_now, |el| el.justify_end())
                            .when(!enabled_now, |el| el.justify_start())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let Some(rule) =
                                    crate::tweaks::RULES.iter().find(|rule| rule.id == id)
                                else {
                                    return;
                                };
                                match crate::tweaks::set_rule(rule, !enabled_now) {
                                    Ok(()) => this.toast = Some(format!("已切换「{}」", rule.name)),
                                    Err(err) => this.toast = Some(format!("操作失败：{err}")),
                                }
                                cx.notify();
                            }))
                            .child(div().size(px(14.)).rounded(px(7.)).bg(rgba(0xFFFFFFFF)))
                    }),
            );
        }

        self.standard_page(
            "其他规则",
            "针对子菜单顺序、滚动、图标等细节的细粒度开关",
            list,
        )
    }

    // 设置：外观与策略。
    fn settings_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div()
            .id("settings-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(16.));

        body = body.child(self.setting_row(
            "启停策略",
            "传统方式用 LegacyDisable 与后缀改名；备份方式把原始数据存进 APPDATA 的 JSON",
            {
                let mut group = div().flex().gap(px(6.));
                for strategy in [
                    crate::backup::Strategy::Traditional,
                    crate::backup::Strategy::Backup,
                ] {
                    let active = self.strategy == strategy;
                    group = group.child(
                        div()
                            .id(format!("set-{}", strategy.label()))
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(px(13.))
                            .flex()
                            .items_center()
                            .border_1()
                            .border_color(if active { accent_stroke() } else { stroke() })
                            .bg(if active { accent_bg() } else { transparent() })
                            .text_size(px(12.))
                            .text_color(if active { accent() } else { text_2() })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.strategy = strategy;
                                let _ = crate::backup::save_strategy(strategy);
                                cx.notify();
                            }))
                            .child(strategy.label()),
                    );
                }
                group.into_any_element()
            },
        ));

        body = body.child(
            self.setting_row(
                "备份文件",
                "所有备份策略的原始数据都保存在这个文件里",
                div()
                    .text_size(px(11.))
                    .text_color(text_2())
                    .child(
                        crate::backup::backup_path()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| "找不到 APPDATA".to_string()),
                    )
                    .into_any_element(),
            ),
        );

        let counts = crate::registry::list_snapshots().len();
        body = body.child(
            self.setting_row(
                "场景快照",
                "整树导出某个场景的注册表内容，便于批量回滚",
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_2())
                            .child(format!("已有 {counts} 份快照")),
                    )
                    .child(button(
                        "settings-snapshot",
                        "打开快照",
                        IconName::RotateCw,
                        ButtonKind::Outline,
                        cx.listener(|this, _, _, cx| {
                            this.snapshots = crate::registry::list_snapshots();
                            this.snapshot_open = true;
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
            ),
        );

        self.standard_page("设置", "外观、强调色、密度与备份策略", body)
    }

    fn setting_row(
        &self,
        title: &'static str,
        desc: &'static str,
        control: AnyElement,
    ) -> AnyElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(20.))
            .p(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(stroke())
            .bg(layer_strong())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        text(title)
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(div().text_size(px(11.5)).text_color(text_3()).child(desc)),
            )
            .child(control)
            .into_any_element()
    }

    // 关于：版本与说明。
    fn about_page(&self) -> AnyElement {
        let mut body = div().flex().flex_col().gap(px(14.)).p(px(18.));

        body = body
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        gpui_kit::img(self.app_icon.clone())
                            .flex_none()
                            .w(px(56.))
                            .h(px(56.)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                text("右键菜单管理器")
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(text_3())
                                    .child(concat!("版本 v", env!("CARGO_PKG_VERSION"))),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(text_2())
                    .child("参考 BluePointLilac/ContextMenuManager 与 PLFJY/ContextMenuMgr 的功能结构，用 Rust 与 GPUI 实现。"),
            )
            .child(self.detail_field(
                "数据位置",
                &crate::backup::backup_path()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "找不到 APPDATA".to_string()),
            ))
            .child(self.detail_field(
                "权限",
                "启动时请求管理员权限，HKLM 与 HKCU 下的登记都能改写",
            ))
            .child(self.detail_field(
                "安全说明",
                "禁用一律可逆：传统方式写 LegacyDisable 或改后缀，备份方式把原始数据存入 JSON 后删除，可在待审核页恢复。",
            ));

        self.standard_page("关于", "版本信息与注册表操作说明", body)
    }

    // 统一的页面外壳，避免每个页面重复排版。
    fn standard_page(
        &self,
        title: &'static str,
        desc: &'static str,
        body: impl IntoElement,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .px(px(28.))
                    .pt(px(16.))
                    .pb(px(14.))
                    .child(
                        text(title)
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        div()
                            .mt(px(5.))
                            .text_size(px(12.5))
                            .text_color(text_2())
                            .child(desc),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .mx(px(28.))
                    .mb(px(8.))
                    .rounded(px(8.))
                    .bg(layer())
                    .border_1()
                    .border_color(stroke())
                    .shadow_sm()
                    .overflow_hidden()
                    .child(body),
            )
            .into_any_element()
    }

    // 添加菜单项对话框。
    fn add_dialog(&self, cx: &mut Context<Self>) -> AnyElement {
        let scopes = ["文件", "文件夹", "目录背景", "桌面背景"];
        let mut scope_row = div().flex().gap(px(6.));
        for (index, scope) in scopes.iter().enumerate() {
            let active = self.add_scope == index;
            scope_row = scope_row.child(
                div()
                    .id(format!("add-scope-{index}"))
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(13.))
                    .flex()
                    .items_center()
                    .border_1()
                    .border_color(if active { accent_stroke() } else { stroke() })
                    .bg(if active { accent_bg() } else { transparent() })
                    .text_size(px(12.))
                    .text_color(if active { accent() } else { text_2() })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.add_scope = index;
                        cx.notify();
                    }))
                    .child(*scope),
            );
        }

        div()
            .id("add-dialog")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000026))
            .child(
                div()
                    .w(px(440.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(18.))
                    .rounded(px(8.))
                    .bg(layer_strong())
                    .border_1()
                    .border_color(stroke())
                    .shadow_lg()
                    .child(
                        text("添加菜单项")
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(text_3())
                            .child("登记到 HKCU，可随时在「自定义项」中移除"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(text("名称").text_size(px(11.)).text_color(text_3()))
                            .child(
                                div()
                                    .h(px(32.))
                                    .px(px(9.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(stroke())
                                    .bg(layer_strong())
                                    .flex()
                                    .items_center()
                                    .child(
                                        Input::new(&self.add_name)
                                            .appearance(false)
                                            .cleanable(false),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(text("启动命令").text_size(px(11.)).text_color(text_3()))
                            .child(
                                div()
                                    .h(px(32.))
                                    .px(px(9.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(stroke())
                                    .bg(layer_strong())
                                    .flex()
                                    .items_center()
                                    .child(
                                        Input::new(&self.add_command)
                                            .appearance(false)
                                            .cleanable(false),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(text("作用范围").text_size(px(11.)).text_color(text_3()))
                            .child(scope_row),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(button(
                                "add-cancel",
                                "取消",
                                IconName::X,
                                ButtonKind::Subtle,
                                cx.listener(|this, _, _, cx| {
                                    this.add_open = false;
                                    cx.notify();
                                }),
                            ))
                            .child(button(
                                "add-confirm",
                                "添加",
                                IconName::Check,
                                ButtonKind::Accent,
                                cx.listener(|this, _, _, cx| {
                                    let name = this.add_name.read(cx).value().to_string();
                                    let command = this.add_command.read(cx).value().to_string();
                                    if name.trim().is_empty() || command.trim().is_empty() {
                                        this.toast = Some("名称与命令都不能为空".to_string());
                                        cx.notify();
                                        return;
                                    }
                                    let scope = ["文件", "文件夹", "目录背景", "桌面背景"]
                                        [this.add_scope]
                                        .to_string();
                                    let item = crate::tweaks::CustomItem {
                                        name: name.trim().to_string(),
                                        command: command.trim().to_string(),
                                        scope,
                                    };
                                    match crate::tweaks::add_custom(&item) {
                                        Ok(()) => {
                                            this.toast = Some(format!("已添加「{}」", item.name));
                                            this.add_open = false;
                                        }
                                        Err(err) => this.toast = Some(format!("添加失败：{err}")),
                                    }
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .into_any_element()
    }

    // 快照面板：列出已有备份，可还原或删除。
    fn snapshot_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("snapshot-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .gap(px(4.));

        if self.snapshots.is_empty() {
            list = list.child(
                div()
                    .p(px(12.))
                    .text_size(px(12.))
                    .text_color(text_3())
                    .child("还没有备份。点「备份场景」把当前场景的注册表内容存成快照。"),
            );
        }

        for snapshot in self.snapshots.clone() {
            let id_restore = snapshot.id.clone();
            let id_delete = snapshot.id.clone();
            list =
                list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .p(px(8.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(stroke())
                        .bg(layer())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div().truncate().text_size(px(12.5)).child(format!(
                                        "{} · {}",
                                        snapshot.scope, snapshot.created
                                    )),
                                )
                                .child(
                                    text(format!("{} 项", snapshot.entries))
                                        .text_size(px(11.))
                                        .text_color(text_3()),
                                ),
                        )
                        .child(button(
                            "snapshot-restore",
                            "还原",
                            IconName::RotateCw,
                            ButtonKind::Subtle,
                            cx.listener(move |this, _, _, cx| {
                                match crate::registry::restore_snapshot(&id_restore) {
                                    Ok(()) => {
                                        this.toast = Some("已从快照还原".to_string());
                                        this.snapshot_open = false;
                                        this.reload(cx);
                                    }
                                    Err(err) => {
                                        this.toast = Some(format!("还原失败：{err}"));
                                        cx.notify();
                                    }
                                }
                            }),
                        ))
                        .child(button(
                            "snapshot-delete",
                            "删除",
                            IconName::X,
                            ButtonKind::Subtle,
                            cx.listener(move |this, _, _, cx| {
                                let _ = crate::registry::delete_snapshot(&id_delete);
                                this.snapshots = crate::registry::list_snapshots();
                                cx.notify();
                            }),
                        )),
                );
        }

        div()
            .id("snapshot-panel")
            .occlude()
            .absolute()
            .top(px(90.))
            .right(px(28.))
            .w(px(420.))
            .max_h(px(420.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(rgba(0xFCFCFDFF))
            .border_1()
            .border_color(stroke())
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        text("场景快照")
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(button(
                        "snapshot-close",
                        "关闭",
                        IconName::X,
                        ButtonKind::Subtle,
                        cx.listener(|this, _, _, cx| {
                            this.snapshot_open = false;
                            cx.notify();
                        }),
                    )),
            )
            .child(list)
            .into_any_element()
    }

    // 右键菜单：绝对定位在点击处，点击其它区域即关闭。
    fn context_menu_panel(&self, x: f32, y: f32, cx: &mut Context<Self>) -> AnyElement {
        let count = self.multi.len();
        let enabled_targets = self
            .items
            .iter()
            .filter(|item| self.multi.contains(&item.id) && !item.enabled)
            .count();
        let disabled_targets = self
            .items
            .iter()
            .filter(|item| self.multi.contains(&item.id) && item.enabled)
            .count();

        let entry = |id: &'static str, label: String, handler: ContextMenuHandler| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(24.))
                .h(px(30.))
                .px(px(10.))
                .rounded(px(4.))
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(|style| style.bg(hover()))
                .on_click(cx.listener(move |this, _, _, cx| handler(this, cx)))
                .child(label)
        };

        div()
            .id("row-context-menu")
            .occlude()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(200.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p(px(4.))
            .rounded(px(6.))
            .bg(rgba(0xFCFCFDFF))
            .border_1()
            .border_color(stroke())
            .shadow_lg()
            .child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .text_size(px(11.))
                    .text_color(text_3())
                    .child(format!("已选择 {count} 项")),
            )
            .child(entry(
                "ctx-disable",
                format!("禁用选中的 {disabled_targets} 项"),
                Box::new(|this, cx| this.batch_set(false, cx)),
            ))
            .child(entry(
                "ctx-enable",
                format!("启用选中的 {enabled_targets} 项"),
                Box::new(|this, cx| this.batch_set(true, cx)),
            ))
            .child(div().h(px(1.)).mx(px(6.)).my(px(2.)).bg(stroke()))
            .child(entry(
                "ctx-clear",
                "取消选择".to_string(),
                Box::new(|this, cx| {
                    this.multi.clear();
                    this.context_menu = None;
                    cx.notify();
                }),
            ))
            .into_any_element()
    }

    fn status_bar(&self) -> AnyElement {
        let enabled = self.items.iter().filter(|item| item.enabled).count();
        let disabled = self.items.len() - enabled;

        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(32.))
            .px(px(18.))
            .border_t_1()
            .border_color(stroke())
            .text_size(px(11.5))
            .text_color(text_3())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(Page::Scope(self.scope).label())
                    .child("·")
                    .child(format!("启用 {enabled}"))
                    .child("·")
                    .child(format!("禁用 {disabled}")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Icon::new(IconName::ShieldAlert)
                            .size(px(13.))
                            .text_color(text_3()),
                    )
                    .child("写保护关闭 · 刚刚扫描"),
            )
            .into_any_element()
    }
}
