// src/ui/mod.rs

use std::collections::HashMap;

use gpui_kit::AppContext as _;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::component::{Icon, IconName, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Render, Rgba, SharedString, Window,
    div, px, rgba,
};
use gpui_kit::{
    InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
};

use crate::model::{Layer, MenuEntry, Scope, Source, Variant};
use crate::registry;

mod palette {
    use gpui_kit::{Rgba, rgba};

    pub fn app_bg() -> Rgba {
        rgba(0xF3F3F3FF)
    }
    pub fn sidebar_bg() -> Rgba {
        rgba(0xF7F7F7FF)
    }
    pub fn surface() -> Rgba {
        rgba(0xFFFFFFFF)
    }
    pub fn stroke() -> Rgba {
        rgba(0xE4E4E4FF)
    }
    pub fn stroke_soft() -> Rgba {
        rgba(0xEFEFEFff)
    }
    pub fn text_1() -> Rgba {
        rgba(0x1B1B1BFF)
    }
    pub fn text_2() -> Rgba {
        rgba(0x5D5D5DFF)
    }
    pub fn text_3() -> Rgba {
        rgba(0x8A8A8AFF)
    }
    pub fn accent() -> Rgba {
        rgba(0x0A67C2FF)
    }
    pub fn accent_soft() -> Rgba {
        rgba(0xE8F1FBFF)
    }
    pub fn hover() -> Rgba {
        rgba(0xF2F2F2FF)
    }
    pub fn track_off() -> Rgba {
        rgba(0xC7C7C7FF)
    }
}

use palette::*;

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
    query_text: String,
    filter: Filter,
    selected: Option<String>,
    detail_visible: bool,
    toast: Option<String>,
}

impl RootView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索名称、命令或注册表路径"));
        let picker_query = cx.new(|cx| InputState::new(window, cx).placeholder("搜索扩展名"));

        cx.subscribe_in(&query, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.query_text = this.query.read(cx).value().to_string();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe_in(&picker_query, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();

        let mut counts = HashMap::new();
        for scope in Scope::MENU {
            counts.insert(scope, registry::count_scope(scope));
        }

        let mut view = Self {
            page: Page::Scope(Scope::File),
            scope: Scope::File,
            variant: None,
            variants: registry::scan_variants(),
            items: Vec::new(),
            counts,
            query,
            picker_query,
            picker_open: false,
            query_text: String::new(),
            filter: Filter::All,
            selected: None,
            detail_visible: true,
            toast: None,
        };
        view.reload(cx);
        view
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.items = registry::scan_scope(self.scope, self.variant.as_deref());
        self.counts.insert(self.scope, self.items.len());
        if let Some(selected) = &self.selected {
            if !self.items.iter().any(|item| &item.id == selected) {
                self.selected = None;
            }
        }
        cx.notify();
    }

    fn goto(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.picker_open = false;
        match page {
            Page::Scope(scope) => {
                self.scope = scope;
                self.query_text = String::new();
                self.filter = Filter::All;
                self.selected = None;
                if scope.has_types() {
                    let keep = self
                        .variant
                        .as_deref()
                        .is_some_and(|ext| self.variants.iter().any(|v| v.ext == ext));
                    if !keep {
                        self.variant = self.variants.first().map(|v| v.ext.clone());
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
            self.toast = Some(format!("「{}」是只读项，本版本不允许改写", item.name));
            cx.notify();
            return;
        }
        match registry::set_enabled(&item, !item.enabled) {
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

    fn current_variant(&self) -> Option<Variant> {
        let ext = self.variant.as_deref()?;
        self.variants.iter().find(|v| v.ext == ext).cloned()
    }
}

fn text(content: impl Into<SharedString>) -> Div {
    div().child(content.into())
}

fn pill(label: impl Into<SharedString>, fg: Rgba, bg: Rgba) -> Div {
    div()
        .px(px(6.))
        .h(px(17.))
        .rounded(px(3.))
        .bg(bg)
        .text_size(px(11.))
        .text_color(fg)
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .child(label.into())
}

fn source_colors(kind: Source) -> (Rgba, Rgba) {
    match kind {
        Source::System => (rgba(0x2F6690FF), rgba(0xE6EFF7FF)),
        Source::ThirdParty => (rgba(0x8A5A16FF), rgba(0xFAF0DEFF)),
        Source::User => (rgba(0x2C6B4FFF), rgba(0xE3F3EAFF)),
        Source::Packaged => (rgba(0x6A4C93FF), rgba(0xF0EAFBFF)),
    }
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toast = self.toast.clone();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(app_bg())
            .text_color(text_1())
            .text_size(px(13.))
            .font_family("Microsoft YaHei UI")
            .child(
                TitleBar::new().child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(12.))
                        .child(
                            div()
                                .size(px(18.))
                                .rounded(px(4.))
                                .bg(accent())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    text("菜")
                                        .text_size(px(10.))
                                        .text_color(surface())
                                        .font_weight(FontWeight::SEMIBOLD),
                                ),
                        )
                        .child(text("右键菜单管理器").text_size(px(12.5)))
                        .child(pill("原型 → 实现", text_3(), rgba(0x00000000))),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(div().flex_1().min_w_0().p(px(12.)).child(match self.page {
                        Page::Scope(_) => self.scope_page(cx),
                        page => self.pending_page(page, cx),
                    })),
            )
            .when_some(toast, |el, message| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(20.))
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
                                .text_color(surface())
                                .text_size(px(12.))
                                .child(message),
                        ),
                )
            })
    }
}

impl RootView {
    fn sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut column = div()
            .w(px(226.))
            .h_full()
            .flex()
            .flex_col()
            .bg(sidebar_bg())
            .border_r_1()
            .border_color(stroke())
            .py(px(8.))
            .px(px(8.))
            .gap(px(1.));

        column = column.child(
            div()
                .px(px(10.))
                .pt(px(6.))
                .pb(px(4.))
                .text_size(px(11.))
                .text_color(text_3())
                .child("菜单场景"),
        );

        for scope in Scope::MENU {
            let count = self.counts.get(&scope).copied().unwrap_or(0);
            let active = self.page == Page::Scope(scope);
            let page = Page::Scope(scope);
            column = column.child(self.nav_item(
                scope.label(),
                Some(count),
                active,
                cx.listener(move |this, _, _, cx| this.goto(page, cx)),
            ));
        }

        column = column.child(
            div()
                .px(px(10.))
                .pt(px(10.))
                .pb(px(4.))
                .text_size(px(11.))
                .text_color(text_3())
                .child("增强与保护"),
        );

        for (page, badge) in [
            (Page::Enhance, None),
            (Page::Rules, None),
            (Page::Review, Some(3usize)),
            (Page::Settings, None),
            (Page::About, None),
        ] {
            let active = self.page == page;
            column = column.child(self.nav_item(
                page.label(),
                badge,
                active,
                cx.listener(move |this, _, _, cx| this.goto(page, cx)),
            ));
        }

        column.into_any_element()
    }

    fn nav_item(
        &self,
        label: &'static str,
        count: Option<usize>,
        active: bool,
        handler: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> AnyElement {
        let fg = if active { accent() } else { text_1() };
        let bg = if active {
            accent_soft()
        } else {
            rgba(0x00000000)
        };

        div()
            .id(label)
            .h(px(30.))
            .px(px(10.))
            .rounded(px(5.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .bg(bg)
            .hover(|s| s.bg(if active { accent_soft() } else { hover() }))
            .cursor_pointer()
            .on_click(handler)
            .child(text(label).text_color(fg).text_size(px(13.)))
            .when_some(count, |el, count| {
                if count == 0 {
                    el
                } else {
                    el.child(
                        text(count.to_string())
                            .text_size(px(11.))
                            .text_color(text_3()),
                    )
                }
            })
            .into_any_element()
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

        let mut card = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(surface())
            .rounded(px(8.))
            .border_1()
            .border_color(stroke());

        card = card.child(self.header(cx));
        card = card.child(self.toolbar(total, enabled, cx));

        let mut body = div().flex_1().min_h_0().flex().flex_row();
        let mut list = div()
            .id("item-list")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll();
        if groups.is_empty() {
            list = list.child(self.empty_state());
        } else {
            for (layer, entries) in groups {
                if self.scope.has_types() && !entries.is_empty() {
                    list = list.child(self.group_header(&layer, entries.len()));
                }
                for item in &entries {
                    list = list.child(self.row(item, cx));
                }
            }
        }
        body = body.child(list);
        if self.detail_visible {
            body = body.child(self.detail(cx));
        }
        card = card.child(body);
        card.into_any_element()
    }

    fn header(&self, cx: &mut Context<Self>) -> AnyElement {
        let scope = self.scope;
        let query = self.query.clone();

        div()
            .h(px(80.))
            .px(px(22.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(18.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        text(Page::Scope(scope).label())
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        text(Page::Scope(scope).desc())
                            .text_size(px(12.))
                            .text_color(text_2()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(32.))
                            .w(px(320.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(9.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(stroke())
                            .bg(surface())
                            .child(
                                Icon::new(IconName::Search)
                                    .size(px(14.))
                                    .text_color(text_3()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&query).appearance(false).cleanable(false)),
                            ),
                    )
                    .child(
                        Button::new("rescan")
                            .outline()
                            .small()
                            .icon(IconName::RefreshCw)
                            .label("重新扫描")
                            .tooltip("重新读取注册表")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.variants = registry::scan_variants();
                                this.reload(cx);
                                this.toast = Some("已重新扫描注册表".to_string());
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("add")
                            .primary()
                            .small()
                            .icon(IconName::Plus)
                            .label("添加菜单项")
                            .disabled(true)
                            .tooltip("自定义项将在后续版本开放"),
                    )
                    .child(
                        Button::new("detail")
                            .ghost()
                            .small()
                            .icon(IconName::PanelRight)
                            .tooltip("显示或隐藏详情面板")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.detail_visible = !this.detail_visible;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn toolbar(&mut self, total: usize, enabled: usize, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div()
            .h(px(44.))
            .px(px(22.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_t_1()
            .border_b_1()
            .border_color(stroke_soft());

        for filter in Filter::ALL {
            let active = self.filter == filter;
            row = row.child(
                div()
                    .id(filter.label())
                    .h(px(24.))
                    .px(px(10.))
                    .rounded(px(12.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .bg(if active {
                        accent_soft()
                    } else {
                        rgba(0x00000000)
                    })
                    .text_color(if active { accent() } else { text_2() })
                    .hover(|s| s.bg(if active { accent_soft() } else { hover() }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter = filter;
                        cx.notify();
                    }))
                    .child(text(filter.label()).text_size(px(12.))),
            );
        }

        row = row.child(
            div()
                .mx(px(6.))
                .text_size(px(11.5))
                .text_color(text_3())
                .child(format!("共 {total} 项 · {enabled} 项已启用")),
        );

        if self.scope.has_types() {
            row = row
                .child(
                    div()
                        .ml(px(4.))
                        .text_size(px(11.5))
                        .text_color(text_3())
                        .child("文件类型"),
                )
                .child(self.type_picker(cx));
        }

        row.into_any_element()
    }

    fn type_picker(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let current = self
            .current_variant()
            .map(|v| format!("{} {}", v.ext, v.label))
            .unwrap_or_else(|| "选择格式".to_string());
        let open = self.picker_open;

        let trigger = div()
            .id("type-trigger")
            .h(px(24.))
            .px(px(8.))
            .rounded(px(4.))
            .border_1()
            .border_color(if open { accent() } else { stroke() })
            .bg(surface())
            .hover(|s| s.bg(hover()))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.picker_open = !this.picker_open;
                cx.notify();
            }))
            .child(text(current).text_size(px(12.)).text_color(text_1()))
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(px(12.))
                    .text_color(text_3()),
            );

        let mut wrap = div().relative().child(trigger);
        if open {
            wrap = wrap.child(self.picker_panel(cx));
        }
        wrap.into_any_element()
    }

    fn picker_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let needle = self
            .picker_query
            .read(cx)
            .value()
            .to_string()
            .to_lowercase();
        let mut shown = 0usize;
        let cap = 160usize;

        let mut list = div()
            .id("picker-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .p(px(4.));

        let mut last_category = "";
        for variant in self.variants.clone() {
            if shown >= cap {
                break;
            }
            let matched = needle.is_empty()
                || variant.ext.to_lowercase().contains(&needle)
                || variant.label.to_lowercase().contains(&needle);
            if !matched {
                continue;
            }
            if variant.category != last_category {
                last_category = variant.category;
                list = list.child(
                    div()
                        .px(px(8.))
                        .pt(px(6.))
                        .pb(px(3.))
                        .text_size(px(11.))
                        .text_color(text_3())
                        .child(variant.category),
                );
            }
            let active = self.variant.as_deref() == Some(variant.ext.as_str());
            let ext = variant.ext.clone();
            list = list.child(
                div()
                    .id(format!("pick-{}", variant.ext))
                    .h(px(28.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .bg(if active {
                        accent_soft()
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(|s| s.bg(hover()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.variant = Some(ext.clone());
                        this.picker_open = false;
                        this.selected = None;
                        this.reload(cx);
                    }))
                    .child(
                        text(variant.ext.clone())
                            .text_size(px(12.))
                            .text_color(accent())
                            .w(px(64.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(if active { accent() } else { text_1() })
                            .child(variant.label.clone()),
                    )
                    .child(
                        text(variant.progid.clone())
                            .text_size(px(10.5))
                            .text_color(text_3()),
                    ),
            );
            shown += 1;
        }

        if shown == 0 {
            list = list.child(
                div()
                    .p(px(16.))
                    .text_size(px(12.))
                    .text_color(text_3())
                    .child("没有匹配的扩展名"),
            );
        }

        div()
            .absolute()
            .top(px(30.))
            .left(px(0.))
            .w(px(420.))
            .h(px(340.))
            .rounded(px(6.))
            .bg(surface())
            .border_1()
            .border_color(stroke())
            .shadow_lg()
            .flex()
            .flex_col()
            .p(px(6.))
            .child(
                div()
                    .h(px(30.))
                    .px(px(8.))
                    .mb(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(stroke())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Icon::new(IconName::Search)
                            .size(px(13.))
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
                    .px(px(8.))
                    .pt(px(4.))
                    .text_size(px(10.5))
                    .text_color(text_3())
                    .child(format!("共 {} 种格式，输入以筛选", self.variants.len())),
            )
            .into_any_element()
    }

    fn group_header(&self, layer: &Layer, count: usize) -> AnyElement {
        div()
            .px(px(14.))
            .pt(px(12.))
            .pb(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(rgba(0xF8F8F8FF))
            .child(
                text(layer.title())
                    .text_size(px(11.5))
                    .text_color(text_2())
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(
                text(layer.registry_hint())
                    .text_size(px(10.5))
                    .text_color(text_3()),
            )
            .child(
                div().flex_1().child(
                    text(format!("{count} 项"))
                        .text_size(px(10.5))
                        .text_color(text_3()),
                ),
            )
            .into_any_element()
    }

    fn row(&self, item: &MenuEntry, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected.as_deref() == Some(item.id.as_str());
        let (fg, bg) = source_colors(item.kind);
        let id_click = item.id.clone();
        let id_toggle = item.id.clone();
        let initial = item
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        let enabled = item.enabled;
        let locked = item.locked;

        div()
            .id(item.id.clone())
            .h(px(38.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(stroke_soft())
            .bg(if selected { accent_soft() } else { surface() })
            .hover(|s| s.bg(if selected { accent_soft() } else { hover() }))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = Some(id_click.clone());
                cx.notify();
            }))
            .child(
                div()
                    .size(px(22.))
                    .rounded(px(6.))
                    .bg(if enabled { accent_soft() } else { hover() })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        text(initial)
                            .text_size(px(10.5))
                            .text_color(if enabled { accent() } else { text_3() })
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(if enabled { text_1() } else { text_3() })
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(10.5))
                            .text_color(text_3())
                            .child(item.location.display()),
                    ),
            )
            .child(pill(item.kind.label(), fg, bg))
            .when(item.submenu, |el| {
                el.child(pill("子菜单", text_2(), hover()))
            })
            .when(item.extended, |el| {
                el.child(pill("Shift", text_2(), hover()))
            })
            .child(
                div()
                    .id(format!("sw-{}", id_toggle))
                    .w(px(38.))
                    .h(px(20.))
                    .rounded(px(10.))
                    .bg(if enabled { accent() } else { track_off() })
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .px(px(3.))
                    .when(enabled, |el| el.justify_end())
                    .when(!enabled, |el| el.justify_start())
                    .when(locked, |el| el.opacity(0.45))
                    .child(div().size(px(14.)).rounded(px(7.)).bg(surface()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle(&id_toggle, cx);
                    })),
            )
            .child(
                text(if enabled { "已启用" } else { "已禁用" })
                    .w(px(46.))
                    .text_size(px(11.))
                    .text_color(if enabled { text_2() } else { text_3() }),
            )
            .into_any_element()
    }

    fn empty_state(&self) -> AnyElement {
        let note = self.scope.pending_note();
        let title = if note.is_some() {
            "本场景尚未接入数据"
        } else {
            "没有匹配的菜单项"
        };

        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(220.))
            .child(text(title).text_size(px(13.)).text_color(text_2()))
            .when_some(note, |el, note| {
                el.child(text(note).text_size(px(11.5)).text_color(text_3()))
            })
            .into_any_element()
    }

    fn detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut panel = div()
            .w(px(300.))
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(stroke_soft())
            .bg(rgba(0xFAFAFAFF))
            .p(px(14.))
            .gap(px(10.));

        panel = panel.child(
            text("菜单项详情")
                .text_size(px(12.))
                .text_color(text_2())
                .font_weight(FontWeight::MEDIUM),
        );

        match self.selected_item() {
            None => {
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            text("选择左侧任意菜单项查看注册表位置与启动命令")
                                .text_size(px(11.5))
                                .text_color(text_3()),
                        )
                        .child(self.detail_field("注册表根路径", self.scope.root_path())),
                );
            }
            Some(item) => {
                let (fg, bg) = source_colors(item.kind);
                panel = panel
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                text(item.name.clone())
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(pill(item.kind.label(), fg, bg)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(pill(
                                if item.enabled {
                                    "已启用"
                                } else {
                                    "已禁用"
                                },
                                if item.enabled {
                                    rgba(0x2C6B4FFF)
                                } else {
                                    text_3()
                                },
                                if item.enabled {
                                    rgba(0xE3F3EAFF)
                                } else {
                                    hover()
                                },
                            ))
                            .when(item.locked, |el| el.child(pill("只读", text_3(), hover())))
                            .when(item.extended, |el| {
                                el.child(pill("Shift 扩展项", text_2(), hover()))
                            }),
                    )
                    .child(self.detail_field("登记位置", &item.location.display()))
                    .when_some(item.command.clone(), |el, command| {
                        el.child(self.detail_field("启动命令", &command))
                    })
                    .when_some(item.note.clone(), |el, note| {
                        el.child(self.detail_field("备注", &note))
                    })
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .pt(px(4.))
                            .child(
                                Button::new("toggle-item")
                                    .outline()
                                    .small()
                                    .icon(if item.enabled {
                                        IconName::CircleX
                                    } else {
                                        IconName::CircleCheck
                                    })
                                    .label(if item.enabled {
                                        "禁用此项"
                                    } else {
                                        "启用此项"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle(&item.id, cx);
                                    })),
                            )
                            .child(
                                Button::new("copy-path")
                                    .ghost()
                                    .small()
                                    .icon(IconName::Copy)
                                    .label("复制路径")
                                    .on_click(cx.listener({
                                        let path = item.location.display();
                                        move |this, _, _, cx| {
                                            cx.write_to_clipboard(
                                                gpui_kit::ClipboardItem::new_string(path.clone()),
                                            );
                                            this.toast = Some("路径已复制".to_string());
                                            cx.notify();
                                        }
                                    })),
                            ),
                    );
            }
        }

        panel.into_any_element()
    }

    fn detail_field(&self, label: &str, value: &str) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                text(label.to_string())
                    .text_size(px(10.5))
                    .text_color(text_3()),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(4.))
                    .bg(surface())
                    .border_1()
                    .border_color(stroke_soft())
                    .text_size(px(11.))
                    .text_color(text_1())
                    .child(value.to_string()),
            )
            .into_any_element()
    }

    fn pending_page(&self, page: Page, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(surface())
            .rounded(px(8.))
            .border_1()
            .border_color(stroke())
            .child(
                div()
                    .h(px(80.))
                    .px(px(22.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(2.))
                    .child(
                        text(page.label())
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(text(page.desc()).text_size(px(12.)).text_color(text_2())),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .child(
                        text("这一页还没有接入功能")
                            .text_size(px(13.))
                            .text_color(text_2()),
                    )
                    .child(
                        text("当前版本已实现：菜单场景的注册表扫描、搜索筛选、启用与禁用改写")
                            .text_size(px(11.5))
                            .text_color(text_3()),
                    ),
            )
            .into_any_element()
    }
}
