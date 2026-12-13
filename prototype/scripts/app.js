// scripts/app.js
// 原型交互：导航、筛选、启用状态、详情面板、主题与设置项。

(() => {
  const { scopes, items, typed, featuredIds, review, enhances, rules, levels } = window.CMM_DATA;
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  const KIND = {
    system: { label: '系统', cls: 'tag--system' },
    thirdparty: { label: '第三方', cls: 'tag--thirdparty' },
    user: { label: '自定义', cls: 'tag--user' },
    packaged: { label: 'Win11 包', cls: 'tag--packaged' },
  };

  const ACCENTS = [
    { name: '蓝', value: '#0067c0' },
    { name: '天蓝', value: '#0078d4' },
    { name: '青', value: '#038387' },
    { name: '紫', value: '#8764b8' },
    { name: '品红', value: '#c2393f' },
    { name: '橙', value: '#ca5010' },
    { name: '绿', value: '#498205' },
    { name: '玫红', value: '#c2186b' },
  ];

  const state = {
    page: 'manager',
    scope: 'file',
    type: 'all',
    typeQuery: '',
    typeFilter: 'all',
    flyout: false,
    filter: 'all',
    query: '',
    ruleQuery: '',
    selectedId: null,
    showDetail: true,
    theme: 'light',
    accent: '#0067c0',
    mica: true,
    density: 'default',
    protect: false,
    review: review.map((r) => ({ ...r, decided: null })),
    rules: rules.map((r) => ({ ...r })),
    enhances: enhances.map((e) => ({ ...e })),
  };

  const listEl = $('#item-list');
  const detailEl = $('#detail');
  const toastHost = $('#toast-host');

  const scopeItems = () => items[state.scope] || [];
  const currentScope = () => scopes.find((s) => s.id === state.scope);
  const variantOf = (typeId) => (currentScope().variants || []).find((v) => v.id === typeId);
  const typedOf = (typeId) => (typed[state.scope] && typed[state.scope][typeId]) || {};

  // 按 Windows 实际叠加顺序组装：全局 (*) → 感知类型 → 该格式 ProgID
  function groupsFor() {
    const scope = currentScope();
    const base = scopeItems();
    if (!scope.variants) return [{ id: 'base', title: '', short: '', path: '', items: base }];
    const v = variantOf(state.type);
    if (!v || v.id === 'all') return [{ id: 'base', title: '', short: '全部', path: '', items: base }];
    const t = typedOf(v.id);
    const groups = [];
    if (scope.inheritGlobal && base.length) {
      groups.push({ id: 'global', title: '全局 (*)', short: '全局 (*)', path: scope.root, items: base });
    }
    if (t.perceived && t.perceived.length) {
      groups.push({
        id: 'perceived',
        title: `感知类型 · ${v.perceived}`,
        short: `感知类型 ${v.perceived}`,
        path: `HKCU\\Software\\Classes\\SystemFileAssociations\\${v.perceived}\\shell`,
        items: t.perceived,
      });
    }
    if (t.format && t.format.length) {
      groups.push({
        id: 'format',
        title: scope.inheritGlobal ? `该格式 · ${v.ext} → ${v.progid}` : `打开方式 · ${v.ext}`,
        short: scope.inheritGlobal ? `${v.ext} 专属` : `${v.ext} 候选`,
        path: scope.inheritGlobal
          ? `HKCU\\Software\\Classes\\${v.progid}\\shell`
          : `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\${v.ext}\\OpenWithList`,
        items: t.format,
      });
    }
    return groups;
  }

  const viewItems = () => groupsFor().flatMap((g) => g.items);

  function locateItem(id) {
    for (const group of groupsFor()) {
      const item = group.items.find((i) => i.id === id);
      if (item) return { item, group };
    }
    return null;
  }

  function countScopeItems(scopeId) {
    let n = (items[scopeId] || []).length;
    const bucket = typed[scopeId] || {};
    Object.keys(bucket).forEach((k) => {
      n += (bucket[k].perceived || []).length + (bucket[k].format || []).length;
    });
    return n;
  }

  const esc = (v) =>
    String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  const hueOf = (text) => {
    let h = 0;
    for (const ch of String(text)) h = (h * 31 + ch.codePointAt(0)) % 360;
    return h;
  };

  const initialOf = (text) => {
    const trimmed = String(text || '?').trim();
    const ascii = trimmed.match(/[A-Za-z0-9]/);
    return (ascii ? ascii[0] : trimmed[0] || '?').toUpperCase();
  };

  const tile = (item, size = '') => {
    const cls = ['app-tile', size, item.kind === 'system' ? 'app-tile--system' : ''].filter(Boolean).join(' ');
    const tone = item.kind === 'system' ? '' : `style="--tone:${hueOf(item.brand)}"`;
    return `<span class="${cls}" ${tone}>${esc(initialOf(item.brand))}</span>`;
  };

  /* 提示条 */

  function toast(message, icon = 'i-check') {
    const el = document.createElement('div');
    el.className = 'toast';
    el.innerHTML = `<svg class="icon icon--16"><use href="#${icon}" /></svg><span>${esc(message)}</span>`;
    toastHost.append(el);
    setTimeout(() => {
      el.classList.add('is-out');
      setTimeout(() => el.remove(), 200);
    }, 2400);
  }

  /* 导航与页面 */

  function markNav() {
    $$('.nav-item').forEach((btn) => {
      const scope = btn.dataset.scope;
      const page = btn.dataset.page;
      const active = scope ? state.page === 'manager' && state.scope === scope : state.page === page;
      btn.classList.toggle('is-active', Boolean(active));
    });
  }

  function openPage(page) {
    state.page = page;
    $$('.page').forEach((el) => el.classList.toggle('is-active', el.dataset.page === page));
    markNav();
    if (page === 'review') renderReview();
  }

  function setScope(id) {
    const scope = scopes.find((s) => s.id === id);
    if (!scope) return;
    state.scope = id;
    state.selectedId = null;
    state.filter = 'all';
    state.query = '';
    state.typeQuery = '';
    state.typeFilter = 'all';
    closeFlyout();
    $$('#type-filter .chip').forEach((c) => c.classList.toggle('is-active', c.dataset.typeFilter === 'all'));
    if (scope.variants) {
      state.type = scope.inheritGlobal ? 'all' : scope.variants[0].id;
    }
    $('#search-input').value = '';
    $$('#filter-chips .chip').forEach((c) => c.classList.toggle('is-active', c.dataset.filter === 'all'));
    renderScopeHead();
    renderTypePicker();
    renderList();
    renderDetail();
    openPage('manager');
  }

  function renderScopeHead() {
    const scope = currentScope();
    $('#scope-title').textContent = scope.name;
    $('#scope-sub').textContent = scope.desc;
  }

  const PINNED_TYPES = ['txt', 'jpg', 'zip', 'pdf', 'mp4'];

  function typeItemCount(typeId) {
    if (typeId === 'all') return scopeItems().length;
    const t = typedOf(typeId);
    const base = currentScope().inheritGlobal ? scopeItems().length : 0;
    return base + (t.perceived || []).length + (t.format || []).length;
  }

  function renderTypePicker() {
    const scope = currentScope();
    const bar = $('#type-bar');
    if (!scope.variants) {
      bar.hidden = true;
      closeFlyout();
      return;
    }
    bar.hidden = false;
    $('#type-label').textContent = scope.inheritGlobal ? '文件类型' : '文件格式';
    const v = variantOf(state.type) || scope.variants[0];
    $('#type-trigger-ext').textContent = v.id === 'all' ? '*' : v.ext;
    $('#type-trigger-label').textContent = v.label;
    $('#type-trigger-meta').textContent = `${typeItemCount(v.id)} 项`;
    $('#type-hint').textContent = `已注册 ${scope.variants.length - 1} 种格式`;
    $('#type-quick').innerHTML = PINNED_TYPES.filter((id) => scope.variants.some((x) => x.id === id))
      .map((id) => {
        const p = variantOf(id);
        const active = id === state.type ? ' is-active' : '';
        return `<button class="type-chip${active}" type="button" data-quick-type="${id}" title="${esc(p.label)}">${esc(p.ext)}</button>`;
      })
      .join('');
    if (state.flyout) renderTypeList();
  }

  function renderTypeList() {
    const scope = currentScope();
    if (!scope.variants) return;
    const q = state.typeQuery.trim().toLowerCase();
    const pool = scope.variants.filter((v) => (scope.inheritGlobal ? true : v.id !== 'all'));

    const matches = pool.filter((v) => {
      if (state.typeFilter === 'featured' && !featuredIds.includes(v.id)) return false;
      if (!q) return true;
      return [v.ext, v.label, v.progid].some((x) => String(x).toLowerCase().includes(q));
    });

    let html = '';
    let category = null;
    matches.forEach((v) => {
      if (v.category !== category) {
        category = v.category;
        html += `<p class="type-group">${esc(category)}</p>`;
      }
      const active = v.id === state.type;
      html += `<button class="type-option${active ? ' is-active' : ''}" type="button" role="option" aria-selected="${active}" data-type-option="${v.id}">
        <span class="type-option__ext">${esc(v.id === 'all' ? '所有文件' : v.ext)}</span>
        <span class="type-option__label">${esc(v.label)}</span>
        <span class="type-option__count">${typeItemCount(v.id)}</span>
      </button>`;
    });

    const box = $('#type-list');
    box.innerHTML = html || '<p class="type-empty">没有匹配的格式，换个关键词或切换筛选</p>';
    box.scrollTop = 0;
    $('#type-count').textContent = `${matches.length} 种格式`;
  }

  function openFlyout() {
    if (state.flyout) return;
    state.flyout = true;
    $('#type-flyout').hidden = false;
    $('#type-trigger').setAttribute('aria-expanded', 'true');
    renderTypeList();
    const input = $('#type-search');
    input.focus();
    input.select();
  }

  function closeFlyout() {
    if (!state.flyout) return;
    state.flyout = false;
    state.typeQuery = '';
    const input = $('#type-search');
    if (input) input.value = '';
    $('#type-flyout').hidden = true;
    $('#type-trigger').setAttribute('aria-expanded', 'false');
  }

  function selectType(id) {
    state.type = id;
    state.selectedId = null;
    closeFlyout();
    renderScopeHead();
    renderTypePicker();
    renderList();
    renderDetail();
  }

  function renderNavCounts() {
    $$('.nav-item[data-scope]').forEach((btn) => {
      const el = btn.querySelector('[data-count]');
      if (el) el.textContent = countScopeItems(btn.dataset.scope);
    });
  }

  /* 列表 */

  function matchItem(item) {
    const q = state.query.trim().toLowerCase();
    if (state.filter === 'enabled' && !item.enabled) return false;
    if (state.filter === 'disabled' && item.enabled) return false;
    if (state.filter === 'thirdparty' && item.kind !== 'thirdparty') return false;
    if (state.filter === 'system' && item.kind !== 'system' && item.kind !== 'packaged') return false;
    if (!q) return true;
    return [item.name, item.brand, item.command, item.registry, item.clsid].some((v) => String(v).toLowerCase().includes(q));
  }

  function visibleItems() {
    return viewItems().filter(matchItem);
  }

  function filteredGroups() {
    return groupsFor()
      .map((g) => ({ ...g, items: g.items.filter(matchItem) }))
      .filter((g) => g.items.length > 0);
  }

  function rowHtml(item) {
    const kind = KIND[item.kind] || KIND.thirdparty;
    const selected = item.id === state.selectedId ? ' is-selected' : '';
    const off = item.enabled ? '' : ' is-off';
    const stateText = item.locked ? '受保护' : item.enabled ? '已启用' : '已禁用';
    const stateCls = item.locked ? 'is-locked' : item.enabled ? 'is-on' : '';
    const lock = item.locked ? '<svg class="icon"><use href="#i-lock" /></svg>' : '';
    return `
      <li class="row${selected}${off}" data-id="${item.id}">
        <span class="row__check">
          <label class="checkbox">
            <input type="checkbox" ${item.enabled ? 'checked' : ''} ${item.locked ? 'disabled' : ''} data-enable="${item.id}" aria-label="启用 ${esc(item.name)}" />
            <span></span>
          </label>
        </span>
        <div class="row__main">
          ${tile(item)}
          <div class="row__text">
            <p class="row__name">${esc(item.name)}${lock}</p>
            <p class="row__sub">${esc(item.brand)} · ${esc(item.registry)}</p>
          </div>
        </div>
        <span class="tag ${kind.cls}">${kind.label}</span>
        <span class="row__state ${stateCls}">${stateText}</span>
      </li>`;
  }

  function renderList() {
    const groups = filteredGroups();
    const total = groups.reduce((n, g) => n + g.items.length, 0);
    listEl.innerHTML = groups
      .map((g) => {
        const head = g.title
          ? `<li class="group-head"><span class="group-head__title">${esc(g.title)}</span><span class="group-head__path">${esc(g.path)}</span></li>`
          : '';
        return head + g.items.map(rowHtml).join('');
      })
      .join('');
    const empty = $('#empty-state');
    empty.hidden = total > 0;
    listEl.hidden = total === 0;
    $('#list-hint').textContent = `共 ${total} 项`;
    renderStatus();
  }

  function renderStatus() {
    const all = viewItems();
    const on = all.filter((i) => i.enabled).length;
    const scope = currentScope();
    const v = scope.variants ? variantOf(state.type) : null;
    $('#status-scope').textContent = scope ? (v && v.id !== 'all' ? `${scope.name} · ${v.ext}` : scope.name) : '文件';
    $('#status-count').textContent = `启用 ${on} · 禁用 ${all.length - on}`;
  }

  /* 详情面板 */

  function field(label, value, mono = false) {
    return `<div class="field"><span class="field__label">${label}</span><span class="field__value${mono ? ' is-mono' : ''}">${value ? esc(value) : '—'}</span></div>`;
  }

  function layerRow(label, list, active) {
    return `<div class="layer${active ? ' is-active' : ''}"><i></i><span>${esc(label)}</span><em>${list.length} 项</em></div>`;
  }

  // 格式视图：展示扩展名 → ProgID 的解析结果与三层菜单的叠加情况
  function renderTypedOverview(scope, v) {
    const base = scope.inheritGlobal ? scopeItems() : [];
    const t = typedOf(v.id);
    const perceived = t.perceived || [];
    const format = t.format || [];
    const merged = [...base, ...perceived, ...format];
    const total = merged.length;
    const on = merged.filter((i) => i.enabled).length;
    const formatPath = scope.inheritGlobal
      ? `HKCU\\Software\\Classes\\${v.progid}\\shell`
      : `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\${v.ext}\\OpenWithList`;

    detailEl.innerHTML = `
      <div class="detail__top">
        <span class="app-tile app-tile--lg" style="--tone:${hueOf(v.ext)}">${esc(v.ext.replace('.', ''))}</span>
        <div class="detail__id">
          <h2>${esc(v.label)}</h2>
          <p>${esc(v.ext)} · ${total} 个菜单项 · ${on} 个已启用</p>
        </div>
      </div>
      <div class="chain">
        <div class="chain__node"><b>${esc(v.ext)}</b><span>扩展名</span></div>
        <svg class="icon chain__arrow"><use href="#i-chevron" /></svg>
        <div class="chain__node"><b>${esc(v.progid)}</b><span>ProgID</span></div>
      </div>
      <div class="layer-list">
        ${scope.inheritGlobal ? layerRow('全局 (*) 作用于所有文件', base, false) : ''}
        ${perceived.length ? layerRow(`感知类型 · ${v.perceived}`, perceived, false) : ''}
        ${layerRow(scope.inheritGlobal ? `该格式 · ${v.ext}` : `候选程序 · ${v.ext}`, format, true)}
      </div>
      <div class="detail__fields">
        ${field('注册表位置', formatPath, true)}
        ${scope.inheritGlobal && perceived.length ? field('感知类型层', `HKCU\\Software\\Classes\\SystemFileAssociations\\${v.perceived}\\shell`, true) : ''}
      </div>
      <div class="detail__note">
        <svg class="icon"><use href="#i-info" /></svg>
        <span>${
          scope.inheritGlobal
            ? `${esc(v.ext)} 的右键菜单由 ${esc(
                [
                  base.length ? '全局 (*)' : '',
                  perceived.length ? `感知类型 ${v.perceived}` : '',
                  format.length ? `${v.ext} 专属项` : '',
                ]
                  .filter(Boolean)
                  .join('、')
              )} 叠加而成，在此处禁用只影响 ${esc(v.ext)}，其他格式不受影响。`
            : `打开方式按扩展名分别登记，调整 ${esc(v.ext)} 的候选程序不会影响其他格式。`
        }</span>
      </div>
      <div class="detail__actions">
        <button class="btn btn--subtle" type="button" data-scope-action="registry">打开注册表位置</button>
        <button class="btn btn--subtle" type="button" data-scope-action="backup">备份此格式</button>
      </div>`;
  }

  function renderDetail() {
    if (!state.showDetail) return;
    const located = state.selectedId ? locateItem(state.selectedId) : null;
    const item = located ? located.item : null;

    if (!item) {
      const scope = currentScope();
      const v = scope.variants ? variantOf(state.type) : null;
      if (v && v.id !== 'all') {
        renderTypedOverview(scope, v);
        return;
      }
      const all = scopeItems();
      const on = all.filter((i) => i.enabled).length;
      const enabledItems = all.filter((i) => i.enabled);
      const preview = [
        ...enabledItems.filter((i) => i.kind === 'system').slice(0, 2),
        ...enabledItems.filter((i) => i.kind !== 'system').slice(0, 3),
        all.find((i) => !i.enabled),
      ].filter(Boolean);
      const previewRows = preview
        .map((it, index) => {
          const isHidden = !it.enabled;
          const dotCls = `mp-dot${it.kind === 'system' ? ' mp-dot--system' : ''}`;
          const tone = it.kind === 'system' ? '' : ` style="--tone:${hueOf(it.brand)}"`;
          const sep = isHidden && index > 0 ? '<div class="mp-sep"></div>' : '';
          const tag = isHidden ? '<span class="mp-tag">已隐藏</span>' : '';
          return `${sep}<div class="mp-row${isHidden ? ' is-hidden' : ''}"><span class="${dotCls}"${tone}>${esc(initialOf(it.brand))}</span><span class="mp-name">${esc(it.name)}</span>${tag}</div>`;
        })
        .join('');
      detailEl.innerHTML = `
        <div class="detail__top">
          <span class="app-tile app-tile--lg app-tile--system"><svg class="icon"><use href="#${scope.icon}" /></svg></span>
          <div class="detail__id">
            <h2>${esc(scope.name)}</h2>
            <p>${all.length} 个菜单项 · ${on} 个已启用</p>
          </div>
        </div>
        <div class="menu-preview">
          <p class="menu-preview__label">菜单预览</p>
          <div class="menu-preview__surface" aria-hidden="true">${previewRows}</div>
        </div>
        <div class="detail__fields">
          ${field('注册表根路径', scope.root, true)}
          ${field('第三方项', `${all.filter((i) => i.kind === 'thirdparty').length} 个`, false)}
          ${field('受保护项', `${all.filter((i) => i.locked).length} 个`, false)}
        </div>
        <div class="detail__note">
          <svg class="icon"><use href="#i-info" /></svg>
          <span>${esc(scope.hint)}</span>
        </div>
        <div class="detail__actions">
          <button class="btn btn--subtle" type="button" data-scope-action="registry">打开注册表位置</button>
          <button class="btn btn--subtle" type="button" data-scope-action="backup">备份场景</button>
        </div>`;
      return;
    }

    const kind = KIND[item.kind] || KIND.thirdparty;
    const note = item.locked
      ? '该菜单项由系统保护，本程序只允许查看位置，不做启用或禁用。'
      : located && located.group.id === 'global'
        ? '该项注册在全局 (*) 下，改动会影响所有文件类型。'
        : '禁用使用系统提供的键值隐藏，不删除注册表项，随时可以恢复。';

    detailEl.innerHTML = `
      <div class="detail__top">
        ${tile(item, 'app-tile--lg')}
        <div class="detail__id">
          <h2>${esc(item.name)}</h2>
          <p>${esc(item.brand)} · ${kind.label}</p>
        </div>
      </div>
      <div class="detail__toggle">
        <div>
          <p>启用此菜单项</p>
          <span>${item.locked ? '受系统保护，不可修改' : '禁用后不会出现在右键菜单中'}</span>
        </div>
        <label class="switch">
          <input type="checkbox" ${item.enabled ? 'checked' : ''} ${item.locked ? 'disabled' : ''} data-detail-enable="${item.id}" aria-label="启用此菜单项" />
          <span></span>
        </label>
      </div>
      <div class="detail__fields">
        ${field('发布程序', item.brand)}
        ${field('作用域', levels[item.level] || '所有用户')}
        ${located && located.group.id !== 'base' ? field('生效层', located.group.short) : ''}
        ${item.command ? field('命令', item.command, true) : ''}
        ${field('注册表路径', item.registry, true)}
        ${item.clsid ? field('CLSID', item.clsid, true) : ''}
        ${item.pack ? field('程序包', item.pack, true) : ''}
      </div>
      <div class="detail__note">
        <svg class="icon"><use href="#${item.locked ? 'i-lock' : 'i-info'}" /></svg>
        <span>${note}</span>
      </div>
      <div class="detail__actions">
        <button class="btn btn--subtle" type="button" data-item-action="registry"><svg class="icon icon--14"><use href="#i-external" /></svg>注册表位置</button>
        <button class="btn btn--subtle" type="button" data-item-action="file"><svg class="icon icon--14"><use href="#i-folder" /></svg>文件位置</button>
        <button class="btn btn--subtle" type="button" data-item-action="edit" ${item.locked ? 'disabled' : ''}><svg class="icon icon--14"><use href="#i-edit" /></svg>编辑</button>
        <button class="btn btn--subtle btn--danger" type="button" data-item-action="delete" ${item.locked ? 'disabled' : ''}><svg class="icon icon--14"><use href="#i-trash" /></svg>删除</button>
      </div>`;
  }

  /* 待审核 */

  function renderReview() {
    const grid = $('#review-grid');
    const list = state.review.filter((r) => !r.decided);
    grid.innerHTML = list
      .map(
        (r) => `
      <article class="review-card" data-review="${r.id}">
        <div class="review-card__head">
          ${tile({ brand: r.brand, kind: 'thirdparty' })}
          <div class="review-card__title">
            <h3>${esc(r.name)}</h3>
            <p>${esc(r.brand)} · 检测于 ${esc(r.detected)}</p>
          </div>
          <span class="pill pill--success"><i></i>${esc(r.action)}</span>
        </div>
        <div class="review-card__meta">
          <span>来源进程：${esc(r.origin)}</span>
          <span>${esc(r.registry)}</span>
        </div>
        <div class="review-card__actions">
          <button class="btn btn--accent" type="button" data-review-do="allow">允许显示</button>
          <button class="btn" type="button" data-review-do="keep">保持禁用</button>
          <button class="btn btn--subtle btn--danger" type="button" data-review-do="remove">移除</button>
        </div>
      </article>`
      )
      .join('');

    if (!list.length) {
      grid.innerHTML = `
        <div class="empty" style="grid-column:1/-1;background:var(--layer);border:1px solid var(--stroke);border-radius:var(--radius-lg)">
          <svg class="icon icon--32"><use href="#i-shield" /></svg>
          <p>队列已清空</p>
          <span>没有待审核的新增菜单项</span>
        </div>`;
    }

    $('#review-badge').textContent = String(list.length);
    $('#review-badge').hidden = list.length === 0;
  }

  function decideReview(id, action) {
    const target = state.review.find((r) => r.id === id);
    if (!target) return;
    target.decided = action;
    renderReview();
    const msg = { allow: '已允许显示', keep: '已保持禁用', remove: '已移除并备份' }[action];
    toast(`${target.name}：${msg}`);
  }

  /* 增强与规则 */

  function renderEnhance() {
    const grid = $('#enhance-grid');
    grid.innerHTML = state.enhances
      .map(
        (e) => `
      <article class="switch-card${e.on ? ' is-on' : ''}" data-enhance="${e.id}">
        <div class="switch-card__head">
          <span class="switch-card__icon"><svg class="icon"><use href="#${e.icon}" /></svg></span>
          <h3 class="switch-card__title">${esc(e.title)}</h3>
          <label class="switch">
            <input type="checkbox" ${e.on ? 'checked' : ''} data-enhance-toggle="${e.id}" aria-label="${esc(e.title)}" />
            <span></span>
          </label>
        </div>
        <p class="switch-card__desc">${esc(e.desc)}</p>
        <p class="switch-card__path">${esc(e.path)}</p>
      </article>`
      )
      .join('');
    const on = state.enhances.filter((e) => e.on).length;
    $('#enhance-summary').textContent = `已启用 ${on} / ${state.enhances.length}`;
  }

  function renderRules() {
    const q = state.ruleQuery.trim().toLowerCase();
    const list = state.rules.filter((r) => !q || `${r.title}${r.desc}`.toLowerCase().includes(q));
    $('#rule-list').innerHTML = list
      .map(
        (r) => `
      <li class="rule">
        <div class="rule__text">
          <p class="rule__title">${esc(r.title)}</p>
          <p class="rule__desc">${esc(r.desc)}</p>
        </div>
        <label class="switch">
          <input type="checkbox" ${r.on ? 'checked' : ''} data-rule-toggle="${r.id}" aria-label="${esc(r.title)}" />
          <span></span>
        </label>
      </li>`
      )
      .join('');
  }

  /* 外观与设置 */

  function applyTheme() {
    const dark = state.theme === 'dark' || (state.theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  }

  function applyAccent() {
    document.documentElement.style.setProperty('--accent', state.accent);
  }

  function applyMica() {
    document.body.classList.toggle('no-mica', !state.mica);
  }

  function applyDensity() {
    const win = $('#window');
    win.classList.remove('density-compact', 'density-relaxed');
    if (state.density === 'compact') win.classList.add('density-compact');
    if (state.density === 'relaxed') win.classList.add('density-relaxed');
  }

  function renderAccents() {
    $('#swatches').innerHTML = ACCENTS.map(
      (a) =>
        `<button class="swatch${a.value === state.accent ? ' is-active' : ''}" type="button" style="background:${a.value};color:${a.value}" data-accent="${a.value}" title="${a.name}" aria-label="强调色 ${a.name}"></button>`
    ).join('');
  }

  function renderProtect() {
    const on = state.protect;
    $('#set-protect').checked = on;
    $('#protect-warning').hidden = !on;
    const el = $('#status-protect');
    el.classList.toggle('is-protect', on);
    el.innerHTML = `<svg class="icon icon--14"><use href="#i-lock" /></svg>写保护${on ? '开启' : '关闭'}`;
  }

  /* 事件绑定 */

  function bindNav() {
    $$('.nav-item').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (btn.dataset.page) openPage(btn.dataset.page);
        else if (btn.dataset.scope) setScope(btn.dataset.scope);
      });
    });
  }

  function bindList() {
    listEl.addEventListener('click', (e) => {
      const row = e.target.closest('.row');
      if (!row) return;
      state.selectedId = row.dataset.id;
      $$('.row', listEl).forEach((r) => r.classList.toggle('is-selected', r === row));
      if (!state.showDetail) {
        state.showDetail = true;
        document.body.classList.remove('no-detail');
        $('#btn-details').setAttribute('aria-pressed', 'true');
      }
      renderDetail();
    });

    listEl.addEventListener('change', (e) => {
      const input = e.target.closest('[data-enable]');
      if (!input) return;
      const item = locateItem(input.dataset.enable)?.item;
      if (!item || item.locked) return;
      item.enabled = input.checked;
      const row = input.closest('.row');
      row.classList.toggle('is-off', !item.enabled);
      const stateEl = row.querySelector('.row__state');
      stateEl.className = `row__state ${item.enabled ? 'is-on' : ''}`;
      stateEl.textContent = item.enabled ? '已启用' : '已禁用';
      renderStatus();
      if (state.selectedId === item.id) renderDetail();
      toast(`${item.name}：${item.enabled ? '已启用' : '已禁用'}`, item.enabled ? 'i-check' : 'i-lock');
    });
  }

  function bindDetail() {
    detailEl.addEventListener('change', (e) => {
      const input = e.target.closest('[data-detail-enable]');
      if (!input) return;
      const item = locateItem(input.dataset.detailEnable)?.item;
      if (!item || item.locked) return;
      item.enabled = input.checked;
      renderList();
      renderDetail();
      toast(`${item.name}：${item.enabled ? '已启用' : '已禁用'}`, item.enabled ? 'i-check' : 'i-lock');
    });

    detailEl.addEventListener('click', (e) => {
      const itemBtn = e.target.closest('[data-item-action]');
      if (itemBtn) {
        const item = locateItem(state.selectedId)?.item;
        if (!item) return;
        const action = itemBtn.dataset.itemAction;
        if (action === 'registry') toast(`定位注册表：${item.registry}`, 'i-external');
        if (action === 'file') toast(`定位文件：${item.brand} 的安装目录`, 'i-folder');
        if (action === 'edit') toast(`打开编辑面板：${item.name}`, 'i-edit');
        if (action === 'delete') toast(`已删除并备份：${item.name}`, 'i-trash');
        return;
      }
      const scopeBtn = e.target.closest('[data-scope-action]');
      if (scopeBtn) {
        if (scopeBtn.dataset.scopeAction === 'registry') toast('已在注册表编辑器中定位到场景根路径', 'i-external');
        else toast('已导出该场景的菜单项备份', 'i-check');
      }
    });
  }

  function bindTypePicker() {
    $('#type-trigger').addEventListener('click', (e) => {
      e.stopPropagation();
      if (state.flyout) closeFlyout();
      else openFlyout();
    });

    $('#type-flyout').addEventListener('click', (e) => e.stopPropagation());

    $('#type-list').addEventListener('click', (e) => {
      const option = e.target.closest('[data-type-option]');
      if (option) selectType(option.dataset.typeOption);
    });

    $('#type-quick').addEventListener('click', (e) => {
      const chip = e.target.closest('[data-quick-type]');
      if (chip) selectType(chip.dataset.quickType);
    });

    $('#type-search').addEventListener('input', (e) => {
      state.typeQuery = e.target.value;
      renderTypeList();
    });

    $('#type-search').addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      const first = $('#type-list .type-option');
      if (first) selectType(first.dataset.typeOption);
    });

    $('#type-filter').addEventListener('click', (e) => {
      const chip = e.target.closest('[data-type-filter]');
      if (!chip) return;
      state.typeFilter = chip.dataset.typeFilter;
      $$('#type-filter .chip').forEach((c) => c.classList.toggle('is-active', c === chip));
      renderTypeList();
    });

    document.addEventListener('click', () => closeFlyout());
  }

  function bindToolbar() {
    $('#filter-chips').addEventListener('click', (e) => {
      const chip = e.target.closest('.chip');
      if (!chip) return;
      state.filter = chip.dataset.filter;
      $$('#filter-chips .chip').forEach((c) => c.classList.toggle('is-active', c === chip));
      renderList();
    });

    $('#search-input').addEventListener('input', (e) => {
      state.query = e.target.value;
      renderList();
    });

    $('#btn-clear-filter').addEventListener('click', () => {
      state.query = '';
      state.filter = 'all';
      $('#search-input').value = '';
      $$('#filter-chips .chip').forEach((c) => c.classList.toggle('is-active', c.dataset.filter === 'all'));
      renderList();
    });

    const bulk = (enabled) => {
      const list = visibleItems().filter((i) => !i.locked);
      if (!list.length) {
        toast('当前筛选下没有可修改的菜单项', 'i-info');
        return;
      }
      list.forEach((i) => {
        i.enabled = enabled;
      });
      renderList();
      renderDetail();
      toast(`${list.length} 个菜单项已${enabled ? '启用' : '禁用'}`, enabled ? 'i-check' : 'i-lock');
    };

    $('#btn-enable-all').addEventListener('click', () => bulk(true));
    $('#btn-disable-all').addEventListener('click', () => bulk(false));

    $('#btn-refresh').addEventListener('click', (e) => {
      const btn = e.currentTarget;
      btn.disabled = true;
      const icon = btn.querySelector('.icon');
      icon.style.transition = 'transform 700ms linear';
      icon.style.transform = 'rotate(360deg)';
      setTimeout(() => {
        icon.style.transition = '';
        icon.style.transform = '';
        btn.disabled = false;
        $('#status-scan').textContent = '刚刚扫描';
        renderList();
        const sc = currentScope();
        const tv = sc.variants ? variantOf(state.type) : null;
        const label = tv && tv.id !== 'all' ? `${sc.name}（${tv.ext}）` : sc.name;
        toast(`已重新扫描 ${label} 场景，共 ${viewItems().length} 项`, 'i-refresh');
      }, 720);
    });

    $('#btn-add').addEventListener('click', () => toast('新增菜单项向导在原型中占位', 'i-add'));

    $('#btn-details').addEventListener('click', (e) => {
      state.showDetail = !state.showDetail;
      document.body.classList.toggle('no-detail', !state.showDetail);
      e.currentTarget.setAttribute('aria-pressed', String(state.showDetail));
      if (state.showDetail) renderDetail();
    });
  }

  function bindReview() {
    $('#review-grid').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-review-do]');
      if (!btn) return;
      const card = btn.closest('[data-review]');
      decideReview(card.dataset.review, btn.dataset.reviewDo);
    });

    $$('[data-review-all]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const pending = state.review.filter((r) => !r.decided);
        if (!pending.length) {
          toast('队列中没有待审核项', 'i-info');
          return;
        }
        const action = btn.dataset.reviewAll === 'allow' ? 'allow' : 'keep';
        pending.forEach((r) => {
          r.decided = action;
        });
        renderReview();
        toast(`${pending.length} 项已${action === 'allow' ? '允许显示' : '保持禁用'}`, action === 'allow' ? 'i-check' : 'i-shield');
      });
    });
  }

  function bindEnhance() {
    $('#enhance-grid').addEventListener('change', (e) => {
      const input = e.target.closest('[data-enhance-toggle]');
      if (!input) return;
      const item = state.enhances.find((x) => x.id === input.dataset.enhanceToggle);
      if (!item) return;
      item.on = input.checked;
      renderEnhance();
      toast(`${item.title}：${item.on ? '已开启' : '已关闭'}`, item.on ? 'i-check' : 'i-lock');
    });

    $$('[data-action="restart-explorer"]').forEach((btn) => {
      btn.addEventListener('click', () => toast('已请求重启资源管理器（原型不执行）', 'i-refresh'));
    });
  }

  function bindRules() {
    $('#rule-list').addEventListener('change', (e) => {
      const input = e.target.closest('[data-rule-toggle]');
      if (!input) return;
      const rule = state.rules.find((r) => r.id === input.dataset.ruleToggle);
      if (!rule) return;
      rule.on = input.checked;
      toast(`${rule.title}：${rule.on ? '已开启' : '已关闭'}`, rule.on ? 'i-check' : 'i-lock');
    });

    $('#rule-search').addEventListener('input', (e) => {
      state.ruleQuery = e.target.value;
      renderRules();
    });
  }

  function bindSettings() {
    $('#theme-picker').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-theme-set]');
      if (!btn) return;
      state.theme = btn.dataset.themeSet;
      $$('#theme-picker .theme-option').forEach((b) => b.classList.toggle('is-active', b === btn));
      applyTheme();
      toast(`主题：${btn.textContent.trim()}`);
    });

    $('#swatches').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-accent]');
      if (!btn) return;
      state.accent = btn.dataset.accent;
      applyAccent();
      renderAccents();
      toast('强调色已更新');
    });

    $('#set-mica').addEventListener('change', (e) => {
      state.mica = e.target.checked;
      applyMica();
      toast(`Mica 材质：${state.mica ? '已开启' : '已关闭'}`);
    });

    $('#density-picker').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-density]');
      if (!btn) return;
      state.density = btn.dataset.density;
      $$('#density-picker button').forEach((b) => b.classList.toggle('is-active', b === btn));
      applyDensity();
      toast('列表密度已更新');
    });

    $('#set-protect').addEventListener('change', (e) => {
      state.protect = e.target.checked;
      renderProtect();
      toast(`注册表写保护：${state.protect ? '已开启' : '已关闭'}`, state.protect ? 'i-shield' : 'i-lock');
    });

    $$('[data-action]').forEach((btn) => {
      const action = btn.dataset.action;
      if (action === 'restart-explorer') return;
      const tips = {
        service: '已请求修复后台服务（原型不执行）',
        'data-dir': '已打开数据目录（原型不执行）',
        export: '已导出配置 JSON（原型不执行）',
      };
      btn.addEventListener('click', () => toast(tips[action] || '原型未实现该操作', 'i-info'));
    });

    $$('[data-setting="autostart"]').forEach((input) => {
      input.addEventListener('change', () => toast(`随 Windows 启动：${input.checked ? '已开启' : '已关闭'}`));
    });

    $$('[data-setting="loglevel"]').forEach((select) => {
      select.addEventListener('change', () => toast(`日志等级：${select.value}`));
    });
  }

  function bindKeys() {
    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        openPage('manager');
        $('#search-input').focus();
        $('#search-input').select();
        return;
      }
      if (e.key === 'Escape' && state.flyout) {
        closeFlyout();
        $('#type-trigger').focus();
        return;
      }
      if (e.key === 'Escape' && document.activeElement === $('#search-input')) {
        state.query = '';
        $('#search-input').value = '';
        renderList();
      }
    });

    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
      if (state.theme === 'system') applyTheme();
    });
  }

  /* 启动 */

  function init() {
    applyTheme();
    applyAccent();
    applyMica();
    applyDensity();
    renderNavCounts();
    renderAccents();
    renderProtect();
    renderEnhance();
    renderRules();
    renderReview();
    bindNav();
    bindTypePicker();
    bindList();
    bindDetail();
    bindToolbar();
    bindReview();
    bindEnhance();
    bindRules();
    bindSettings();
    bindKeys();
    setScope('file');
  }

  init();
})();
