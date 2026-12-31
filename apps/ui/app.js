/* DL Family Save Editors — frontend (vanilla JS, shared by the three apps) */
(function () {
  "use strict";

  const { invoke } = window.__TAURI__.core;

  // ---------------------------------------------------------------------
  // State
  // ---------------------------------------------------------------------

  const LIST_FIELDS = ["name", "type", "rarity", "damage", "durability", "armor", "quantity", "level", "repairs", "sockets", "seed", "id"];
  const FIELD_LABELS = {
    name: ["Название", "Name"],
    type: ["Тип", "Type"],
    rarity: ["Редкость", "Rarity"],
    damage: ["Урон", "Damage"],
    durability: ["Прочность", "Durability"],
    armor: ["Броня", "Armor"],
    quantity: ["Количество", "Quantity"],
    level: ["Уровень", "Level"],
    repairs: ["Ремонты", "Repairs"],
    sockets: ["Сокеты", "Sockets"],
    seed: ["Сид", "Seed"],
    id: ["ID", "ID"],
  };
  const GLYPH = { weapon: "⚔", armor: "⛨", consumable: "✚", ammo: "•", craft: "⚒", other: "◆" };

  const S = {
    boot: null,
    game: "dl1",
    view: null,
    tab: "overview",
    settings: null,
    profiles: null,
    slots: null,
    slotsLoading: false,
    backups: [],
    presets: [],
    catalog: null,
    catalogPromise: null,
    dl1Options: null,
    dl1OptionsPromise: null,
    dl1Pick: { q: "", cat: "all" },
    inv: { q: "", group: "all", cat: "all", section: "all", lang: "ru" },
    il: { selected: new Set(), fields: new Set(), language: "ru", format: "lines", q: "", cat: "all" },
    ilConfigured: false,
    ilTok: 0,
    previewText: "",
    previewInfo: "",
    skillBranch: "power",
    modal: null,
    confirmResolve: null,
    coverCandidates: [],
    profiles: null,
    busy: false,
  };

  // ---------------------------------------------------------------------
  // Helpers
  // ---------------------------------------------------------------------

  const $ = (sel, root) => (root || document).querySelector(sel);
  const $$ = (sel, root) => Array.from((root || document).querySelectorAll(sel));

  function esc(s) {
    return String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  function fmtSize(n) {
    if (n == null) return "—";
    if (n < 1024) return `${n} Б`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} КБ`;
    return `${(n / (1024 * 1024)).toFixed(2)} МБ`;
  }

  function samePath(a, b) {
    if (!a || !b) return false;
    return String(a).toLowerCase().replace(/\//g, "\\") === String(b).toLowerCase().replace(/\//g, "\\");
  }

  function ownerHtml(s, withId = true) {
    if (!s || !s.steam_id) return "";
    const name = s.steam_name ? esc(s.steam_name) : `аккаунт ${esc(s.steam_id)}`;
    const id = withId && s.steam_name ? ` <span class="muted">(${esc(s.steam_id)})</span>` : "";
    return `<span class="owner-badge" title="Steam-аккаунт ${esc(s.steam_id)}">Steam: <b>${name}</b>${id}</span>`;
  }

  function tagsHtml(tags) {
    const list = (tags || []).filter(Boolean);
    if (!list.length) return "";
    return `<span class="label-tags">` + list.map((t) => `<span class="tag label-tag">${esc(t)}</span>`).join("") + `</span>`;
  }

  function slotIcon(name) {
    const m = /_(\d+)\.sav$/i.exec(String(name || ""));
    const icons = ["①", "②", "③", "④", "⑤"];
    return m ? icons[Number(m[1])] || "▤" : "▤";
  }

  function activeProfile() {
    const p = S.profiles || { active: "", profiles: [] };
    const list = p.profiles || [];
    return list.find((x) => x.id === p.active) || list[0] || null;
  }

  function steamUrl(v) {
    const s = String(v || "").trim();
    if (!s) return "";
    return /^\d+$/.test(s)
      ? `https://steamcommunity.com/profiles/${s}`
      : `https://steamcommunity.com/id/${encodeURIComponent(s)}`;
  }

  function authorUrl(authorId) {
    const id = String(authorId || "");
    if (id.startsWith("steam:")) return steamUrl(id.slice(6));
    if (id.startsWith("github:")) {
      const v = id.slice(7);
      return v ? `https://github.com/${encodeURIComponent(v)}` : "";
    }
    return "";
  }

  function authorBadgeHtml(name, authorId) {
    if (!name) return "";
    const url = authorUrl(authorId);
    const label = `Автор: ${esc(name)}`;
    if (url) {
      return `<a class="author-badge" href="${esc(url)}" target="_blank" rel="noopener noreferrer" title="${esc(authorId || "")}">${label}</a>`;
    }
    return `<span class="author-badge" title="${esc(authorId || "")}">${label}</span>`;
  }

  function fmtDate(iso) {
    if (!iso) return "—";
    const d = new Date(iso);
    if (isNaN(d.getTime())) return iso;
    return d.toLocaleString("ru-RU", { year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" });
  }

  function toast(msg, kind = "info", ms = 4200) {
    const root = $("#toast-root");
    const icons = { ok: "✔", err: "✖", warn: "▲", info: "●" };
    const el = document.createElement("div");
    el.className = `toast ${kind}`;
    el.innerHTML = `<span class="t-ico">${icons[kind] || icons.info}</span><span>${esc(msg)}</span>`;
    root.appendChild(el);
    while (root.children.length > 5) root.removeChild(root.firstChild);
    setTimeout(() => {
      el.classList.add("out");
      setTimeout(() => el.remove(), 220);
    }, ms);
  }

  function handleError(e) {
    const msg = typeof e === "string" ? e : e && e.message ? e.message : String(e);
    toast(msg, "err", 6500);
  }

  const profile = () => (S.boot ? S.boot.info.profile : {});
  const gameTitle = () => (S.boot ? S.boot.info.profile.short_title : "");
  const saveOpen = () => !!S.view;
  const readOnly = () => !!(S.view && S.view.read_only);

  function gameKey() {
    return S.game;
  }

  // ---------------------------------------------------------------------
  // Boot
  // ---------------------------------------------------------------------

  async function boot() {
    try {
      const b = await invoke("bootstrap");
      S.boot = b;
      S.game = b.game;
      S.settings = b.info.settings;
      S.profiles = b.profiles || { active: "", profiles: [] };
      S.il.language = S.settings.export_language || "ru";
      S.il.format = S.settings.export_format || "lines";
    } catch (e) {
      document.body.innerHTML = `<pre style="padding:30px;color:#fca5a5">Ошибка запуска: ${esc(String(e))}</pre>`;
      return;
    }
    document.documentElement.dataset.game = S.game;
    document.title = profile().title;
    const brandIcon = $("#brand-icon");
    brandIcon.src = `icons/${S.game}.png`;
    brandIcon.onload = () => brandIcon.classList.add("loaded");
    brandIcon.onerror = () => brandIcon.classList.remove("loaded");
    $("#brand-title").textContent = profile().title;
    $("#brand-sub").innerHTML = `${esc(profile().short_title)} <b>·</b> редактор сохранений и Item List`;
    renderHeader();
    await loadCover();
    render();
    ensureSlots();
    loadBackups();
    loadPresets();
  }

  async function reloadBoot() {
    try {
      S.boot = await invoke("bootstrap");
      S.settings = S.boot.info.settings;
      S.profiles = S.boot.profiles || S.profiles;
      renderHeader();
    } catch (e) {
      handleError(e);
    }
  }

  function setProfilesState(res) {
    S.profiles = res || { active: "", profiles: [] };
    if (S.boot) S.boot.profiles = S.profiles;
    renderHeader();
  }

  async function loadCover() {
    const el = $("#bg-cover");
    let url = null;
    try {
      url = await invoke("get_cover");
    } catch (_) {
      url = null;
    }
    if (url) {
      el.style.backgroundImage = `url("${url}")`;
      el.classList.add("loaded");
      document.documentElement.classList.remove("no-cover");
    } else {
      el.classList.remove("loaded");
      el.style.backgroundImage = "";
      document.documentElement.classList.add("no-cover");
    }
  }

  function installedMatchesSupported() {
    const inst = S.boot && S.boot.installed_display;
    if (!inst || inst === "не определена") return null;
    const sup = S.boot.supported_display;
    const exe = inst.split(" · ")[0];
    if (!sup.startsWith(exe)) return false;
    const m = inst.match(/Steam build (\d+)/);
    if (m && !sup.includes(m[1])) return false;
    return true;
  }

  function renderHeader() {
    if (!S.boot) return;
    $("#ver-supported").textContent = S.boot.supported_display;
    $("#ver-installed").textContent = S.boot.installed_display;
    $("#ver-supported").title = S.boot.supported_display;
    $("#ver-installed").title = S.boot.installed_display;
    const chip = $("#ver-status");
    const v = S.view;
    if (v) {
      if (v.version_status === "supported") {
        chip.className = "chip ok";
        chip.textContent = "Сейв поддерживается";
      } else if (v.read_only) {
        chip.className = "chip err";
        chip.textContent = "Только чтение";
      } else {
        chip.className = "chip warn";
        chip.textContent = "Версия не определена";
      }
    } else {
      const m = installedMatchesSupported();
      if (m === true) {
        chip.className = "chip ok";
        chip.textContent = "Игра поддерживается";
      } else if (m === false) {
        chip.className = "chip warn";
        chip.textContent = "Версия игры отличается";
      } else {
        chip.className = "chip warn";
        chip.textContent = "Игра не найдена";
      }
    }
    const ap = activeProfile();
    const profileChip = $("#profile-chip");
    if (profileChip) {
      profileChip.textContent = ap ? ap.name || "без имени" : "—";
      const btn = $("#btn-profile");
      if (btn) {
        const parts = [];
        if (ap && ap.steam_id) parts.push(`Steam: ${ap.steam_id}`);
        if (ap && ap.github) parts.push(`GitHub: ${ap.github}`);
        btn.title = ap
          ? `Профиль автора меток: ${ap.name}${parts.length ? " · " + parts.join(" · ") : ""}`
          : "Профиль автора меток";
      }
    }
    const controls = !v || readOnly() || S.busy;
    $("#btn-save").disabled = controls;
    $("#btn-save-as").disabled = controls;
    $("#status-file").textContent = v ? `${v.file_name} — ${v.path}` : "Сейв не открыт";
    $("#status-file").title = v ? v.path : "";
    $("#status-note").textContent = v ? v.status_note || "" : "Откройте сохранение, чтобы начать";
    $("#status-right").textContent = S.boot.game_dir ? `Игра: ${S.boot.game_dir}` : "Игра не найдена — доступны заглушки";
  }

  // ---------------------------------------------------------------------
  // Sidebar & navigation
  // ---------------------------------------------------------------------

  function tabs() {
    const counts = {
      items: S.view ? S.view.items.length : null,
      backups: S.backups.length || null,
      presets: S.presets.length || null,
    };
    return [
      { id: "overview", icon: "◈", label: "Обзор" },
      { id: "items", icon: "▤", label: "Инвентарь", count: counts.items, needsSave: true },
      { id: "skills", icon: "✦", label: "Навыки", needsSave: true, hide: S.game === "dl1" ? false : !S.view || (S.view.skills || []).length === 0 },
      { id: "presets", icon: "❖", label: "Пресеты", count: counts.presets },
      { id: "itemlist", icon: "≡", label: "Item List", needsSave: true },
      { id: "backups", icon: "⟲", label: "Бэкапы", count: counts.backups },
      { id: "settings", icon: "⚙", label: "Настройки" },
    ];
  }

  function renderSidebar() {
    const nav = $("#sidebar");
    const items = tabs().filter((t) => !t.hide);
    if (!items.some((t) => t.id === S.tab)) S.tab = "overview";
    let html = `<div class="nav-title">Редактор · ${esc(gameTitle())}</div>`;
    for (const t of items) {
      html += `<button class="nav-item ${S.tab === t.id ? "active" : ""}" data-action="nav" data-tab="${t.id}">
        <span class="ico">${t.icon}</span><span>${esc(t.label)}</span>${t.count != null ? `<span class="count">${t.count}</span>` : ""}
      </button>`;
    }
    html += `<div class="nav-sep"></div>`;
    html += `<div class="sidebar-foot">
      <b>${esc(profile().title)}</b><br/>
      v0.1.0 · отдельное приложение<br/>
      <span title="${esc(S.boot ? S.boot.info.data_dir : "")}">Данные: ${esc(shortPath(S.boot ? S.boot.info.data_dir : ""))}</span>
    </div>`;
    nav.innerHTML = html;
  }

  function shortPath(p) {
    if (!p) return "";
    const parts = p.split(/[\\/]/);
    return parts.length > 3 ? "…\\" + parts.slice(-2).join("\\") : p;
  }

  function switchTab(tab) {
    S.tab = tab;
    closeModal();
    render();
    $("#main").scrollTop = 0;
  }

  // ---------------------------------------------------------------------
  // Save opening / closing
  // ---------------------------------------------------------------------

  function resetItemList() {
    const view = S.view;
    S.il.selected = new Set(view ? view.items.map((i) => i.uid) : []);
    S.il.fields = new Set();
    if (view) {
      for (const f of LIST_FIELDS) {
        if (view.items.some((i) => i.list_fields_ru[f] || i.list_fields_en[f])) S.il.fields.add(f);
      }
    }
    S.il.q = "";
    S.il.cat = "all";
    S.ilConfigured = !!view;
    S.previewText = "";
    S.previewInfo = "";
  }

  function applyView(view, opts = {}) {
    const prevPath = S.view ? S.view.path : null;
    S.view = view || null;
    if (!view) {
      resetItemList();
    } else if (opts.newFile || view.path !== prevPath || !S.ilConfigured) {
      resetItemList();
    } else {
      // keep selection, drop vanished items
      const alive = new Set(view.items.map((i) => i.uid));
      for (const u of Array.from(S.il.selected)) if (!alive.has(u)) S.il.selected.delete(u);
      if (opts.selectAll) view.items.forEach((i) => S.il.selected.add(i.uid));
      if (opts.keepFields !== true && S.il.fields.size === 0) {
        for (const f of LIST_FIELDS) {
          if (view.items.some((i) => i.list_fields_ru[f] || i.list_fields_en[f])) S.il.fields.add(f);
        }
      }
    }
    renderHeader();
  }

  async function openSavePath(path) {
    if (!path) return;
    setBusy(true);
    try {
      const view = await invoke("open_save", { path });
      applyView(view, { newFile: true });
      skillDirty.clear();
      S.tab = "overview";
      toast(`Сейв открыт: ${view.file_name}`, "ok");
      render();
      $("#main").scrollTop = 0;
      if (S.tab === "itemlist") updatePreview();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function openSaveDialog() {
    try {
      const path = await invoke("pick_file", { kind: "save" });
      if (path) await openSavePath(path);
    } catch (e) {
      handleError(e);
    }
  }

  function setBusy(b) {
    S.busy = b;
    renderHeader();
  }

  async function ensureSlots(force) {
    if (S.slots !== null && !force) return;
    if (S.slotsLoading) return;
    S.slotsLoading = true;
    try {
      S.slots = await invoke("list_slots");
    } catch (e) {
      S.slots = [];
    }
    S.slotsLoading = false;
    const root = $("#slots-root");
    if (root) root.innerHTML = slotsHtml();
    const root2 = $("#install-root");
    if (root2) root2.innerHTML = installHtml();
    const root3 = $("#swap-root");
    if (root3) root3.innerHTML = swapHtml();
    renderSidebar();
  }

  async function loadBackups() {
    try {
      S.backups = await invoke("list_backups");
    } catch (e) {
      S.backups = [];
    }
    const root = $("#backups-root");
    if (root) root.innerHTML = backupsHtml();
    renderSidebar();
    if (S.tab === "overview" && saveOpen()) {
      const el = $("#ov-backups-count");
      if (el) el.textContent = S.backups.length;
    }
  }

  async function loadPresets() {
    try {
      S.presets = await invoke("list_presets");
    } catch (e) {
      S.presets = [];
    }
    const root = $("#presets-root");
    if (root) root.innerHTML = presetsHtml();
    renderSidebar();
  }

  async function ensureCatalog() {
    if (S.catalog) return S.catalog;
    if (S.catalogPromise) return S.catalogPromise;
    S.catalogPromise = invoke("item_catalog")
      .then((c) => {
        S.catalog = c || [];
        return S.catalog;
      })
      .catch(() => {
        S.catalog = [];
        return S.catalog;
      });
    return S.catalogPromise;
  }

  async function ensureDl1Options() {
    if (S.dl1Options) return S.dl1Options;
    if (S.dl1OptionsPromise) return S.dl1OptionsPromise;
    S.dl1OptionsPromise = invoke("dl1_item_options")
      .then((o) => {
        S.dl1Options = o || { available: false, catalog: [], craftplans: [], upgrades: [], ammo: [] };
        return S.dl1Options;
      })
      .catch(() => {
        S.dl1Options = { available: false, catalog: [], craftplans: [], upgrades: [], ammo: [] };
        return S.dl1Options;
      });
    return S.dl1OptionsPromise;
  }

  // ---------------------------------------------------------------------
  // Rendering: dispatcher
  // ---------------------------------------------------------------------

  const PAGES = {
    overview: pageOverview,
    items: pageItems,
    skills: pageSkills,
    presets: pagePresets,
    itemlist: pageItemList,
    backups: pageBackups,
    settings: pageSettings,
  };

  function render() {
    renderSidebar();
    renderHeader();
    const main = $("#main");
    const fn = PAGES[S.tab] || pageOverview;
    main.innerHTML = fn();
    if (S.tab === "itemlist" && saveOpen()) {
      const list = $("#il-items");
      if (list) list.innerHTML = ilItemsHtml();
      updatePreview();
    }
    if (S.tab === "presets") {
      const root = $("#presets-root");
      if (root) root.innerHTML = presetsHtml();
    }
    if (S.tab === "backups") {
      const root = $("#backups-root");
      if (root) root.innerHTML = backupsHtml();
    }
  }

  // ---------------------------------------------------------------------
  // Page: Overview / welcome
  // ---------------------------------------------------------------------

  function pageOverview() {
    if (!saveOpen()) return welcomeHtml();
    const v = S.view;
    const it = v.items.length;
    const editableItems = v.items.filter((i) => i.editable && i.editable.length).length;
    const lbl = v.label || { name: "", tags: [] };
    const hasLabel = !!(lbl.name || (lbl.tags && lbl.tags.length));
    const owner = ownerHtml(v, true);
    const statusChip =
      v.version_status === "supported"
        ? `<span class="chip ok">Поддерживается</span>`
        : v.read_only
          ? `<span class="chip err">Только чтение</span>`
          : `<span class="chip warn">Версия не определена</span>`;
    let html = `
      <div class="page-head">
        <div>
          <h1 class="page-title">Обзор сейва</h1>
          <div class="page-sub">${lbl.name ? `<b>${esc(lbl.name)}</b> · ` : ""}${esc(v.file_name)}${v.steam_id ? ` · ${owner}` : ""} · ${esc(v.path)}</div>
          ${lbl.tags && lbl.tags.length ? `<div class="slot-tags" style="margin-top:6px">${tagsHtml(lbl.tags)}</div>` : ""}
        </div>
        <div class="page-actions">
          <button class="btn" data-action="create-backup-quick" ${readOnly() ? "disabled" : ""}>Создать бэкап</button>
          <button class="btn" data-action="goto" data-tab="items" ${it === 0 ? "disabled" : ""}>Инвентарь</button>
          <button class="btn" data-action="goto" data-tab="itemlist">Item List</button>
        </div>
      </div>
      <div class="grid cols-4" style="margin-bottom:16px">
        <div class="stat">
          <div class="stat-label">Версия сейва</div>
          <div class="stat-value accent">${esc(v.game_version)}</div>
          <div class="stat-note">${statusChip}</div>
        </div>
        <div class="stat">
          <div class="stat-label">Поддерживаемая версия</div>
          <div class="stat-value">${esc(v.supported_version)}</div>
          <div class="stat-note">проверено на этой сборке</div>
        </div>
        <div class="stat">
          <div class="stat-label">Предметы</div>
          <div class="stat-value">${it}</div>
          <div class="stat-note">${editableItems} с редактируемыми полями</div>
        </div>
        <div class="stat">
          <div class="stat-label">Навыки · Бэкапы</div>
          <div class="stat-value">${(v.skills || []).length} · <span id="ov-backups-count">${S.backups.length}</span></div>
          <div class="stat-note">${v.can_add_item ? "можно добавлять предметы" : "фиксированные слоты"}</div>
        </div>
      </div>`;
    if (v.read_only) {
      html += `<div class="note err"><b>Только чтение.</b> ${esc(v.status_note)} Редактирование и запись заблокированы; Item List, просмотр и экспорт пресетов доступны.</div>`;
    } else if (v.status_note) {
      html += `<div class="note info">${esc(v.status_note)}</div>`;
    }
    if (v.warnings && v.warnings.length) {
      html += `<div class="card tight"><div class="card-title"><span class="dot"></span>Важно знать</div><div style="margin-top:10px">` +
        v.warnings.map((w) => `<div class="note warn">${esc(w)}</div>`).join("") +
        `</div></div>`;
    }
    const storageBadge = hasLabel
      ? (v.label_embedded
          ? `<span class="tag embedded">вшито в gzip-заголовок файла</span>`
          : `<span class="tag local">только локально</span>`)
      : `<span class="muted">метка не задана</span>`;
    html += `
      <div class="card">
        <div class="card-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>Метка и владелец сейва</h3>
            <p class="card-desc">Своё название и теги для этого сохранения. Метка хранится локально; её можно вшить в gzip-заголовок файла, не изменяя данные сейва.</p>
          </div>
          <button class="btn small" data-action="edit-label" data-path="${esc(v.path)}" data-scope="view">Изменить метку</button>
        </div>
        <div class="label-box">
          <div class="label-row"><span class="muted">Название:</span> <b>${lbl.name ? esc(lbl.name) : "—"}</b></div>
          <div class="label-row"><span class="muted">Теги:</span> ${lbl.tags && lbl.tags.length ? tagsHtml(lbl.tags) : `<span class="muted">—</span>`}</div>
          <div class="label-row"><span class="muted">Автор метки:</span> ${lbl.author ? authorBadgeHtml(lbl.author, lbl.author_id) : `<span class="muted">—</span>`}</div>
          <div class="label-row"><span class="muted">Игрок Steam:</span> ${v.steam_id ? owner : `<span class="muted">не определён (файл не из Steam userdata)</span>`}</div>
          <div class="label-row"><span class="muted">Хранение метки:</span> ${storageBadge}</div>
        </div>
      </div>
      <div class="card">
        <div class="card-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>Сохранить изменения</h3>
            <p class="card-desc">«Сохранить» перезапишет открытый файл, предварительно сделав бэкап (если автобэкапы включены). «Сохранить как…» создаст копию и продолжит работу с ней.</p>
          </div>
        </div>
        <div class="flex">
          <button class="btn primary" data-action="save" ${readOnly() ? "disabled" : ""}>Сохранить</button>
          <button class="btn" data-action="save-as" ${readOnly() ? "disabled" : ""}>Сохранить как…</button>
          <button class="btn" data-action="create-backup-quick">Создать бэкап</button>
          <button class="btn ghost" data-action="close-save">Закрыть сейв</button>
        </div>
      </div>
      <div class="card">
        <div class="card-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>Установить в слот</h3>
            <p class="card-desc">Записать текущие изменения в другой слот сохранения. Существующий файл слота сначала попадёт в бэкап.</p>
          </div>
          <button class="btn small ghost" data-action="refresh-slots">Обновить список</button>
        </div>
        <div id="install-root">${installHtml()}</div>
      </div>
      <div class="card">
        <div class="card-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>Свап сохранений</h3>
            <p class="card-desc">Когда игровых слотов не хватает: поменять местами содержимое двух сохранений .sav. Оба файла сначала попадут в бэкап.</p>
          </div>
        </div>
        <div id="swap-root">${swapHtml()}</div>
      </div>`;
    return html;
  }

  function welcomeHtml() {
    const b = S.boot;
    const steps = `<div class="steps">
        <div class="step"><div class="step-num">1</div><div class="step-text"><b>Бэкап</b>Перед первой правкой сохраните оригинал — редактор делает автобэкапы, но лишняя копия не помешает.</div></div>
        <div class="step"><div class="step-num">2</div><div class="step-text"><b>Откройте сейв</b>Выберите слот из найденных или укажите файл вручную. Игра при этом должна быть закрыта.</div></div>
        <div class="step"><div class="step-num">3</div><div class="step-text"><b>Проверьте в игре</b>После записи загрузите копию в игре. Steam Cloud может перезаписать файл — играйте офлайн или отключите синхронизацию.</div></div>
      </div>`;
    return `
      <div class="welcome">
        <div class="welcome-hero">
          <div class="welcome-kicker">${esc(profile().short_title)} · Save Editor</div>
          <h1 class="welcome-title">${esc(profile().title)}</h1>
          <p class="welcome-text">Самостоятельный редактор сохранений и встроенный экспорт Item List. Обложка и версия игры берутся из вашей локальной установки, справочник ID — из проверенных таблиц редактора. Иконки предметов — тематические заглушки: ресурсы Techland в программу не вшиваются.</p>
          <div class="welcome-actions">
            <button class="btn primary" data-action="open-file">Открыть сейв…</button>
            <button class="btn" data-action="refresh-slots">Найти сохранения ещё раз</button>
            <button class="btn ghost" data-action="goto" data-tab="settings">Настройки</button>
          </div>
          <div class="flex" style="justify-content:center;margin-top:14px">
            <span class="chip ${b && b.info.covers_available ? "ok" : "warn"} no-dot">Фон: ${b && b.info.covers_available ? "обложка игры найдена" : "тематический фон (обложка не найдена)"}</span>
            <span class="chip ${b && b.game_dir ? "ok" : "warn"} no-dot">Игра: ${b && b.game_dir ? "найдена" : "не найдена"}</span>
            ${S.game === "dl1" ? `<span class="chip ${b && b.helper_available ? "ok" : "err"} no-dot">DL1-конвертер: ${b && b.helper_available ? "на месте" : "не найден"}</span>` : ""}
          </div>
        </div>

        <div class="card">
          <div class="card-head">
            <div>
              <h3 class="card-title"><span class="dot"></span>Найденные сохранения</h3>
              <p class="card-desc">Слоты из Steam, «Документов» и вашей папки. Файлы проверяются на формат ${esc(gameTitle())}. У Steam-сейвов показан ник игрока и аккаунт: одинаковые имена файлов у разных аккаунтов — это разные сохранения.</p>
            </div>
            <div class="flex">
              <span class="chip accent no-dot">${esc(profile().supported_version)}</span>
            </div>
          </div>
          <div id="slots-root">${slotsHtml()}</div>
        </div>

        <div class="card">
          <div class="card-head">
            <h3 class="card-title"><span class="dot"></span>С чего начать</h3>
          </div>
          ${steps}
        </div>
      </div>`;
  }

  function slotsHtml() {
    if (S.slots === null) return `<div class="empty"><div class="big">⌛</div>Ищу сохранения…</div>`;
    if (!S.slots.length) {
      return `<div class="empty"><div class="big">📂</div><b>Сохранения не найдены автоматически.</b><br/>Нажмите «Открыть сейв…» и укажите файл вручную — например, из папки <span class="mono">Steam\\userdata\\&lt;id&gt;\\${esc(String(profile().steam_app_id || ""))}\\remote\\out\\save</span>.</div>`;
    }
    return (
      `<div class="slot-list">` +
      S.slots
        .map((s) => {
          const hasLabel = !!(s.label_name || (s.label_tags && s.label_tags.length));
          const labelName = s.label_name
            ? `<span class="slot-label-name">${esc(s.label_name)}</span> <span class="slot-file-name">${esc(s.file_name)}</span>`
            : `<span class="slot-file-name">${esc(s.file_name)}</span>`;
          const badge = hasLabel
            ? `<span class="tag ${s.label_embedded ? "embedded" : "local"}">${s.label_embedded ? "вшито в сейв" : "локально"}</span>`
            : "";
          const owner = ownerHtml(s, true);
          const where = s.steam_id ? "Steam" : s.source;
          const meta = `${where} · ${fmtSize(s.size)} · изменён ${esc(s.modified)}`;
          return `<div class="slot">
        <div class="slot-ico">${slotIcon(s.file_name)}</div>
        <div class="slot-main">
          <div class="slot-name">${labelName} ${owner} ${s.label_author ? authorBadgeHtml(s.label_author, s.label_author_id) : ""} ${badge}</div>
          ${s.label_tags && s.label_tags.length ? `<div class="slot-tags">${tagsHtml(s.label_tags)}</div>` : ""}
          <div class="slot-meta" title="${esc(s.path)}">${esc(meta)} · ${esc(s.path)}</div>
        </div>
        <div class="slot-actions">
          <button class="btn small ghost" data-action="edit-label" data-path="${esc(s.path)}" data-scope="slot">Метка</button>
          <button class="btn primary small" data-action="open-slot" data-path="${esc(s.path)}">Открыть</button>
        </div>
      </div>`;
        })
        .join("") +
      `</div>`
    );
  }

  function installHtml() {
    if (!saveOpen()) return `<div class="empty">Сначала откройте сейв.</div>`;
    if (S.slots === null) return `<div class="empty">Ищу слоты…</div>`;
    const v = S.view;
    const others = (S.slots || []).filter((s) => !samePath(s.path, v.path));
    if (!others.length) return `<div class="empty">Других слотов не найдено — можно воспользоваться «Сохранить как…».</div>`;
    const slotOpt = (s) => {
      const who = s.steam_id ? `Steam: ${s.steam_name || "аккаунт " + s.steam_id}${s.steam_name ? " (" + s.steam_id + ")" : ""}` : s.source;
      const lbl = s.label_name ? `[${s.label_name}] ` : "";
      return `${who} · ${lbl}${s.file_name} · ${s.modified} · ${fmtSize(s.size)}`;
    };
    return (
      `<div class="flex" style="margin-bottom:10px">
        <span class="muted" style="font-size:12.5px">Слот назначения:</span>
        <select class="input" id="install-select" style="max-width:520px;flex:1 1 320px">
          ${others.map((s) => `<option value="${esc(s.path)}">${esc(slotOpt(s))}</option>`).join("")}
        </select>
        <button class="btn" data-action="install-slot" ${readOnly() ? "disabled" : ""}>Установить в слот</button>
      </div>
      <div class="note">Исходный слот назначения будет сохранён в бэкап. После установки закройте игру, если она была запущена, и запустите её заново.</div>`
    );
  }

  // ---------------------------------------------------------------------
  // Page: Inventory
  // ---------------------------------------------------------------------

  const INV_GROUP_EN = {
    "player.inventory.items1": "Backpack · tab 1",
    "player.inventory.items2": "Backpack · tab 2",
    "player.inventory.items3": "Backpack · tab 3",
    "player.inventory.equipmentSlots": "Equipment",
    "player.inventory.quickSlots": "Quick slots",
    "player.storage.items1": "Storage · tab 1",
    "player.storage.items2": "Storage · tab 2",
    "player.storage.items3": "Storage · tab 3",
  };
  const INV_SECTIONS = [
    { key: "all", ru: "Все", en: "All", ico: "▦" },
    { key: "backpack", ru: "Рюкзак", en: "Backpack", ico: "▤" },
    { key: "storage", ru: "Хранилище", en: "Storage", ico: "▣" },
    { key: "equip", ru: "Экипировка", en: "Equipment", ico: "⛨" },
    { key: "quick", ru: "Быстрый доступ", en: "Quick slots", ico: "⚡" },
  ];
  const INV_FIELD_LABELS_EN = {
    quantity: "Quantity",
    condition: "Condition (durability)",
    repairs: "Repairs",
    color: "Rarity (quality)",
    craftPlan: "Blueprint (craft plan)",
    upgradeSockets: "Upgrade slots",
    ammoId: "Ammo (ammoId)",
    id: "Numeric ID",
    name: "Internal item name (item ID)",
  };
  const DL1_CAT_LABELS = {
    weapon: ["Оружие", "Weapons"],
    armor: ["Броня", "Armor"],
    consumable: ["Расходники", "Consumables"],
    ammo: ["Патроны", "Ammo"],
    craft: ["Материалы и чертежи", "Craft items"],
    other: ["Другое", "Other"],
  };

  function invLang() {
    return S.inv && S.inv.lang === "en" ? "en" : "ru";
  }

  function setInvLang(lang) {
    S.inv.lang = lang === "en" ? "en" : "ru";
    try {
      window.localStorage.setItem("dlfamily_inv_lang", S.inv.lang);
    } catch (_) {}
  }

  function invItemName(it) {
    if (invLang() === "en") return (it.list_fields_en && it.list_fields_en.name) || it.display_name;
    return (it.list_fields_ru && it.list_fields_ru.name) || it.display_name;
  }

  function invCatLabel(it) {
    return invLang() === "en" ? it.category_en || it.category : it.category_ru || it.category;
  }

  function invTypeLabel(it) {
    return invLang() === "en" ? it.type_en || "" : it.type_ru || "";
  }

  function invGroupLabel(group, fallback) {
    if (invLang() !== "en") return fallback;
    return INV_GROUP_EN[group] || fallback;
  }

  function invSectionOf(group) {
    const g = String(group || "");
    if (g.startsWith("player.inventory.items")) return "backpack";
    if (g.startsWith("player.storage.items")) return "storage";
    if (g === "player.inventory.equipmentSlots") return "equip";
    if (g === "player.inventory.quickSlots") return "quick";
    return "other";
  }

  function invSectionLabel(key) {
    const s = INV_SECTIONS.find((x) => x.key === key);
    if (!s) return key;
    return invLang() === "en" ? s.en : s.ru;
  }

  function invIsCosmeticsSection() {
    return S.game === "dl1" && S.inv.section === "cosmetics";
  }

  function glyphFor(item) {
    return GLYPH[item.category] || "◆";
  }

  function itemCategories(view) {
    const map = new Map();
    for (const it of view.items) {
      if (!map.has(it.category)) map.set(it.category, invLang() === "en" ? it.category_en || it.category : it.category_ru || it.category);
    }
    return Array.from(map.entries());
  }

  function itemGroups(view) {
    const map = new Map();
    for (const it of view.items) {
      if (!map.has(it.group)) map.set(it.group, { key: it.group, label: it.group_label, items: [] });
      map.get(it.group).items.push(it);
    }
    return Array.from(map.values());
  }

  function invScopeItems() {
    if (!S.view) return [];
    const isDl1 = S.game === "dl1";
    return S.view.items.filter((it) => {
      if (isDl1) {
        if (S.inv.section === "all") return true;
        if (S.inv.section === "cosmetics") return false;
        return invSectionOf(it.group) === S.inv.section;
      }
      return S.inv.group === "all" || it.group === S.inv.group;
    });
  }

  function invSectionCounts(view) {
    const counts = { all: view.items.length, backpack: 0, storage: 0, equip: 0, quick: 0, other: 0 };
    for (const it of view.items) {
      const s = invSectionOf(it.group);
      counts[s] = (counts[s] || 0) + 1;
    }
    const cos = view.cosmetics || [];
    return { ...counts, cosmetics: cos.filter((c) => c.unlocked).length, cosmeticsTotal: cos.length };
  }

  function invTabsHtml(v) {
    if (S.game !== "dl1") return "";
    const counts = invSectionCounts(v);
    const cur = S.inv.section || "all";
    let html = `<div class="inv-sections" role="tablist" aria-label="Разделы инвентаря">`;
    for (const s of INV_SECTIONS) {
      if (s.key === "other" || (s.key === "all" && !counts.all)) continue;
      const n = counts[s.key] || 0;
      html += `<button class="inv-section ${cur === s.key ? "active" : ""}" role="tab" aria-selected="${cur === s.key ? "true" : "false"}" data-action="inv-section" data-section="${s.key}">
        <span class="inv-section-ico">${s.ico}</span>
        <span class="inv-section-body"><span class="inv-section-name">${esc(invLang() === "en" ? s.en : s.ru)}</span><span class="inv-section-count">${n}</span></span>
      </button>`;
    }
    html += `<button class="inv-section ${cur === "cosmetics" ? "active" : ""}" role="tab" aria-selected="${cur === "cosmetics" ? "true" : "false"}" data-action="inv-section" data-section="cosmetics">
        <span class="inv-section-ico">✦</span>
        <span class="inv-section-body"><span class="inv-section-name">${invLang() === "en" ? "Cosmetics" : "Косметика"}</span><span class="inv-section-count">${counts.cosmetics} / ${counts.cosmeticsTotal}</span></span>
      </button>`;
    html += `</div>`;
    return html;
  }

  function invLangToggleHtml() {
    const lang = invLang();
    return `<div class="seg-toggle" role="group" aria-label="Язык названий предметов" title="Язык названий предметов и косметики (русский / английский)">
      <button class="seg-btn ${lang === "ru" ? "active" : ""}" data-action="inv-lang" data-lang="ru">RU</button>
      <button class="seg-btn ${lang === "en" ? "active" : ""}" data-action="inv-lang" data-lang="en">EN</button>
    </div>`;
  }

  function pageItems() {
    if (!saveOpen()) {
      return `<div class="page-head"><div><h1 class="page-title">Инвентарь</h1></div></div>
        <div class="empty"><div class="big">▤</div><b>Сейв не открыт.</b><br/>Откройте сохранение, чтобы увидеть предметы.</div>`;
    }
    const v = S.view;
    const isDl1 = S.game === "dl1";
    if (isDl1 && S.inv.section !== "cosmetics" && !INV_SECTIONS.some((s) => s.key === S.inv.section)) S.inv.section = "all";
    const cats = itemCategories(v);
    const groups = itemGroups(v);
    const showCat = !invIsCosmeticsSection();
    const showGroups = !isDl1;
    const sub = isDl1
      ? `Предметы, хранилище, экипировка и косметика в одном месте. «Изменить» открывает карточку с полями предмета.`
      : `${v.items.length} предмет(ов). «Изменить» открывает карточку с полями предмета. ${v.can_add_item ? "Доступны изменение, дублирование и удаление." : "Доступны изменение статов/ID (в пределах длины слота) и удаление; новые предметы не добавляются — слоты фиксированные."}`;
    return `
      <div class="page-head">
        <div>
          <h1 class="page-title">Инвентарь</h1>
          <div class="page-sub">${esc(sub)}</div>
        </div>
        <div class="page-actions">
          ${invLangToggleHtml()}
          ${v.read_only ? `<span class="chip err">Только чтение</span>` : ""}
        </div>
      </div>
      ${invTabsHtml(v)}
      <div class="card tight inv-toolbar-card">
        <div class="toolbar" style="margin-bottom:0">
          <div class="search"><input class="input" id="inv-q" placeholder="${invLang() === "en" ? "Search by name or item ID…" : "Поиск по названию или ID предмета…"}" value="${esc(S.inv.q)}" autocomplete="off" spellcheck="false" /></div>
          ${showGroups ? `<label class="select-group">Папка/раздел
            <select class="input" id="inv-group">
              <option value="all">Все разделы (${groups.length})</option>
              ${groups.map((g) => `<option value="${esc(g.key)}" ${S.inv.group === g.key ? "selected" : ""}>${esc(invGroupLabel(g.key, g.label))} (${g.items.length})</option>`).join("")}
            </select>
          </label>` : ""}
          ${showCat ? `<label class="select-group">${invLang() === "en" ? "Category" : "Категория"}
            <select class="input" id="inv-cat">
              <option value="all">${invLang() === "en" ? "All categories" : "Все категории"}</option>
              ${cats.map(([k, l]) => `<option value="${esc(k)}" ${S.inv.cat === k ? "selected" : ""}>${esc(l)}</option>`).join("")}
            </select>
          </label>` : ""}
          <button class="btn ghost small" data-action="inv-reset">${invLang() === "en" ? "Reset" : "Сбросить"}</button>
        </div>
      </div>
      <div id="inv-count" class="muted" style="font-size:12px;margin:0 2px 10px">${invCountText()}</div>
      <div id="inv-list">${invListHtml()}</div>`;
  }

  function invFiltered() {
    if (!S.view) return [];
    const q = S.inv.q.trim().toLowerCase();
    return invScopeItems().filter((it) => {
      if (S.inv.cat !== "all" && it.category !== S.inv.cat) return false;
      if (!q) return true;
      const names = [invItemName(it), it.display_name, it.name, it.list_fields_ru && it.list_fields_ru.name, it.list_fields_en && it.list_fields_en.name];
      return names.some((n) => String(n || "").toLowerCase().includes(q));
    });
  }

  function invCountText() {
    if (invIsCosmeticsSection()) {
      const total = (S.view && S.view.cosmetics ? S.view.cosmetics : []).length;
      const unlocked = (S.view && S.view.cosmetics ? S.view.cosmetics : []).filter((c) => c.unlocked).length;
      return invLang() === "en" ? `Unlocked ${unlocked} of ${total} cosmetics` : `Открыто ${unlocked} из ${total} обликов`;
    }
    const total = invScopeItems().filter((it) => S.inv.cat === "all" || it.category === S.inv.cat).length;
    const shown = invFiltered().length;
    if (invLang() === "en") {
      return shown === total ? `Showing all items: ${total}` : `Showing ${shown} of ${total}`;
    }
    return shown === total ? `Показаны все предметы: ${total}` : `Показано ${shown} из ${total}`;
  }

  function itemCardHtml(it) {
    const stats = (it.stats || []).slice(0, 5);
    const canEdit = !readOnly();
    const name = invItemName(it);
    const cat = invCatLabel(it);
    const type = invTypeLabel(it);
    const editLabel = invLang() === "en" ? "Edit" : "Изменить";
    const dupLabel = invLang() === "en" ? "Copy" : "Дубль";
    const noStats = invLang() === "en" ? "no displayable stats" : "нет отображаемых статов";
    return `<div class="item-card" data-uid="${esc(it.uid)}">
      <div class="item-ico">${it.icon ? `<img src="${esc(it.icon)}" alt=""/>` : glyphFor(it)}</div>
      <div style="min-width:0">
        <div class="item-name" title="${esc(name)}">${esc(name)}</div>
        <div class="item-id" title="${esc(it.name)}">${esc(it.name)}</div>
        <div class="item-tags">
          <span class="tag cat">${esc(cat)}</span>
          ${type ? `<span class="tag">${esc(type)}</span>` : ""}
        </div>
      </div>
      <div class="item-stats">
        ${stats.map((s) => `<span>${esc(s[0])}: <b>${esc(s[1])}</b></span>`).join("") || `<span class="faint">${noStats}</span>`}
      </div>
      <div class="item-actions">
        <button class="btn small" data-action="edit-item" data-uid="${esc(it.uid)}" ${canEdit ? "" : "disabled"}>${editLabel}</button>
        ${it.can_duplicate ? `<button class="btn small" data-action="duplicate-item" data-uid="${esc(it.uid)}" ${canEdit ? "" : "disabled"} title="Создать копию предмета">${dupLabel}</button>` : ""}
        ${it.can_delete ? `<button class="btn small danger" data-action="ask-delete-item" data-uid="${esc(it.uid)}" ${canEdit ? "" : "disabled"} title="Удалить предмет">✕</button>` : ""}
      </div>
    </div>`;
  }

  function cosmeticName(c) {
    return invLang() === "en" ? c.name_en || c.internal : c.name_ru || c.internal;
  }

  function cosmeticCatName(c) {
    return invLang() === "en" ? c.category_en || c.category : c.category_ru || c.category;
  }

  function cosItemHtml(c) {
    const name = cosmeticName(c);
    const dis = readOnly() ? "disabled" : "";
    const cls = c.unlocked ? "unlocked" : "locked";
    return `<button class="cos-item ${cls}" data-action="cos-toggle" data-uid="${esc(c.uid)}" ${dis} title="${esc(c.internal)} · ID ${c.id}" aria-pressed="${c.unlocked ? "true" : "false"}">
      <span class="cos-ico">${c.unlocked ? "✓" : "+"}</span>
      <span class="cos-text">
        <span class="cos-name">${esc(name)}</span>
        <span class="cos-id">ID ${c.id} · ${esc(c.internal)}</span>
      </span>
    </button>`;
  }

  function cosmeticsHtml() {
    const all = (S.view && S.view.cosmetics) || [];
    const lang = invLang();
    if (!all.length) {
      return `<div class="empty"><div class="big">✦</div><b>${lang === "en" ? "Cosmetics are unavailable." : "Косметика недоступна."}</b><br/>${
        S.game === "dl1"
          ? lang === "en"
            ? "The Dying Light game folder with Data0/DataEn/DataRu.pak was not found — set it in Settings."
            : "Не найдена папка игры Dying Light с Data0/DataEn/DataRu.pak — укажите её в настройках."
          : "Раздел доступен только для Dying Light 1."
      }</div>`;
    }
    const q = S.inv.q.trim().toLowerCase();
    let html = "";
    for (const kind of ["player", "vehicle"]) {
      let list = all.filter((c) => c.kind === kind);
      if (!list.length) continue;
      const totalKind = list.length;
      const unlockedKind = list.filter((c) => c.unlocked).length;
      if (q) list = list.filter((c) => [cosmeticName(c), c.name_ru, c.name_en, c.internal, String(c.id)].some((x) => String(x || "").toLowerCase().includes(q)));
      const title = kind === "player" ? (lang === "en" ? "Player outfits & masks" : "Косметика игрока") : lang === "en" ? "Buggy paint jobs & decor" : "Косметика багги";
      const sub = kind === "player" ? (lang === "en" ? "Outfits, masks and event sets" : "Одежда, маски и праздничные наборы") : lang === "en" ? "Liveries and vehicle decorations" : "Ливреи и декор багги";
      const cats = new Map();
      for (const c of list) {
        const key = c.category || c.category_ru || "other";
        if (!cats.has(key)) cats.set(key, { ru: c.category_ru || key, en: c.category_en || key, items: [] });
        cats.get(key).items.push(c);
      }
      html += `<div class="card cos-card">
        <div class="card-head cos-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>${esc(title)}</h3>
            <p class="card-desc">${esc(sub)} · <b>${lang === "en" ? "unlocked" : "открыто"} ${unlockedKind} / ${totalKind}</b></p>
          </div>
          <button class="btn small primary" data-action="cos-unlock-all" data-kind="${kind}" ${readOnly() || unlockedKind === totalKind ? "disabled" : ""}>${lang === "en" ? "Unlock all" : "Открыть всё"}</button>
        </div>
        ${
          list.length
            ? Array.from(cats.values())
                .map(
                  (cat) => `<div class="cos-group">
              <div class="cos-group-title">${esc(lang === "en" ? cat.en : cat.ru)} <span class="muted">${cat.items.filter((c) => c.unlocked).length} / ${cat.items.length}</span></div>
              <div class="cos-grid">${cat.items.map(cosItemHtml).join("")}</div>
            </div>`
                )
                .join("")
            : `<div class="empty" style="padding:18px">${lang === "en" ? "Nothing matched the search." : "По запросу ничего не найдено."}</div>`
        }
      </div>`;
    }
    html += `<div class="note">${
      lang === "en"
        ? "Unlocked cosmetics are written into the save (SgAppearances / SgVehicleAppearances) when you save. Make a backup first; in-game verification is recommended."
        : "Открытая косметика записывается в сейв (SgAppearances / SgVehicleAppearances) при сохранении. Сделайте бэкап; после записи проверьте в игре."
    }</div>`;
    return html;
  }

  function invListHtml() {
    if (invIsCosmeticsSection()) return cosmeticsHtml();
    const items = invFiltered();
    if (!items.length) {
      return `<div class="empty"><div class="big">⌕</div><b>Ничего не найдено.</b><br/>Измените запрос или сбросьте фильтры.</div>`;
    }
    const groups = new Map();
    for (const it of items) {
      if (!groups.has(it.group)) groups.set(it.group, { label: invGroupLabel(it.group, it.group_label), items: [] });
      groups.get(it.group).items.push(it);
    }
    let html = "";
    for (const g of Object.values(Object.fromEntries(groups))) {
      html += `<div class="group-block">
        <div class="group-head"><span class="group-title">${esc(g.label)}</span><span class="group-count">${g.items.length} ${invLang() === "en" ? "pcs." : "шт."}</span></div>
        ${g.items.map(itemCardHtml).join("")}
      </div>`;
    }
    return html;
  }

  function refreshInvList() {
    const list = $("#inv-list");
    if (list) list.innerHTML = invListHtml();
    const cnt = $("#inv-count");
    if (cnt) cnt.textContent = invCountText();
  }

  // ---- Item editor modal ----

  function findItem(uid) {
    return S.view ? S.view.items.find((i) => i.uid === uid) : null;
  }

  function dl1ChoiceLabel(c) {
    const en = invLang() === "en";
    return en ? c.label_en || c.label_ru || c.value : c.label_ru || c.label_en || c.value;
  }

  function dl1ChoicesForField(f) {
    if (f.choices && f.choices.length) return f.choices.slice();
    const o = S.dl1Options || {};
    const list = [];
    if (f.key === "craftPlan") {
      list.push({ value: "None", label_ru: "— нет —", label_en: "— none —" });
      for (const c of o.craftplans || []) {
        list.push({ value: c.internal, label_ru: c.name_ru || c.internal, label_en: c.name_en || c.internal });
      }
    } else if (f.key === "ammoId") {
      list.push({ value: "-1", label_ru: "— нет —", label_en: "— none —" });
      for (const a of o.ammo || []) {
        const val = String(a.id);
        if (!list.some((x) => x.value === val)) {
          list.push({ value: val, label_ru: a.name_ru || a.internal, label_en: a.name_en || a.internal });
        }
      }
    }
    if (!list.some((c) => String(c.value) === String(f.value))) {
      list.unshift({ value: f.value, label_ru: f.value, label_en: f.value });
    }
    return list;
  }

  function dl1CatLabel(cat) {
    const l = DL1_CAT_LABELS[cat];
    if (!l) return cat || "";
    return invLang() === "en" ? l[1] : l[0];
  }

  function dl1SocketOptionsHtml(selected) {
    const en = invLang() === "en";
    const list = [{ value: "None", label_ru: "— пусто —", label_en: "— empty —" }];
    const up = (S.dl1Options && S.dl1Options.upgrades) || [];
    for (const u of up) list.push({ value: u.internal, label_ru: u.name_ru || u.internal, label_en: u.name_en || u.internal });
    if (!list.some((c) => c.value === selected)) list.push({ value: selected, label_ru: selected, label_en: selected });
    return list
      .map((c) => `<option value="${esc(c.value)}" ${c.value === selected ? "selected" : ""}>${esc(en ? c.label_en || c.label_ru : c.label_ru || c.label_en)}</option>`)
      .join("");
  }

  function dl1SocketRowsHtml(values) {
    const en = invLang() === "en";
    if (!values.length) return `<div class="muted socket-empty">${en ? "No upgrade slots" : "Слотов улучшений нет"}</div>`;
    return values
      .map(
        (v, i) => `<div class="socket-row">
          <select class="input socket-select" data-socket-select>${dl1SocketOptionsHtml(v)}</select>
          <button type="button" class="btn small danger" data-action="socket-remove" data-index="${i}" title="${en ? "Remove slot" : "Убрать слот"}">×</button>
        </div>`
      )
      .join("");
  }

  function currentSocketValues() {
    return $$(".modal [data-socket-select]").map((s) => s.value);
  }

  function setSocketValues(vals) {
    const hidden = $('.modal input[data-edit-key="upgradeSockets"]');
    if (!hidden) return;
    hidden.value = vals.join(",");
    const list = $(".modal [data-sockets]");
    if (list) list.innerHTML = dl1SocketRowsHtml(vals);
    const cnt = $(".modal [data-socket-count]");
    if (cnt) cnt.textContent = `${vals.length} / 6`;
  }

  function dl1FilteredCatalog() {
    const o = S.dl1Options || {};
    const q = String(S.dl1Pick.q || "").trim().toLowerCase();
    const cat = S.dl1Pick.cat || "all";
    return (o.catalog || []).filter((p) => {
      if (cat !== "all" && (p.category || "other") !== cat) return false;
      if (!q) return true;
      return [p.name_ru, p.name_en, p.internal, String(p.id)].some((x) => String(x || "").toLowerCase().includes(q));
    });
  }

  function dl1CatalogListHtml() {
    const en = invLang() === "en";
    const all = dl1FilteredCatalog();
    const shown = all.slice(0, 150);
    if (!shown.length) return `<div class="empty" style="padding:16px">${en ? "Nothing matched the search." : "По запросу ничего не найдено."}</div>`;
    const rows = shown
      .map((p) => {
        const name = en ? p.name_en || p.name_ru || p.internal : p.name_ru || p.name_en || p.internal;
        return `<button type="button" class="dl1-cat-row" data-action="choose-dl1-item" data-name="${esc(p.internal)}" data-id="${p.id}">
          <span class="dl1-cat-name">${esc(name)}</span>
          <span class="dl1-cat-meta"><span class="tag">${esc(dl1CatLabel(p.category))}</span> ${esc(p.internal)} · ID ${p.id}</span>
        </button>`;
      })
      .join("");
    const more = all.length > shown.length
      ? `<div class="field-hint">${en ? `Showing first ${shown.length} of ${all.length}; refine the search to narrow it down.` : `Показаны первые ${shown.length} из ${all.length}; уточните поиск, чтобы сузить список.`}</div>`
      : "";
    return rows + more;
  }

  function dl1PickerHtml() {
    const en = invLang() === "en";
    const o = S.dl1Options;
    if (!o || !o.available || !(o.catalog || []).length) {
      return `<div class="note warn">${
        en
          ? "Item catalog is unavailable: the Dying Light game folder with Data0/DataEn/DataRu.pak was not found. Set it in Settings."
          : "Каталог предметов недоступен: не найдена папка игры Dying Light с Data0/DataEn/DataRu.pak. Укажите её в настройках."
      }</div>`;
    }
    const cats = Array.from(new Set(o.catalog.map((p) => p.category || "other")));
    const catOpts =
      `<option value="all" ${S.dl1Pick.cat === "all" ? "selected" : ""}>${en ? "All categories" : "Все категории"}</option>` +
      cats.map((c) => `<option value="${esc(c)}" ${S.dl1Pick.cat === c ? "selected" : ""}>${esc(dl1CatLabel(c))}</option>`).join("");
    return `<div class="dl1-picker">
      <div class="dl1-picker-head">
        <div><b>${en ? "Item catalog" : "Каталог предметов"}</b>
          <span class="muted">${en ? "Pick a prototype to replace the internal name and numeric ID, then press Apply." : "Выберите прототип, чтобы заменить внутреннее имя и числовой ID, затем нажмите «Применить»."}</span>
        </div>
        <button type="button" class="btn small" data-action="toggle-dl1-picker">${en ? "Choose from catalog" : "Выбрать из каталога"}</button>
      </div>
      <div class="dl1-picker-body hidden" id="dl1-picker-body">
        <div class="dl1-picker-controls">
          <input class="input" id="dl1-cat-q" value="${esc(S.dl1Pick.q)}" placeholder="${en ? "Search name or internal ID" : "Поиск: название или внутренний ID"}" autocomplete="off" spellcheck="false"/>
          <select class="input" id="dl1-cat-cat">${catOpts}</select>
        </div>
        <div class="dl1-cat-list" id="dl1-cat-list">${dl1CatalogListHtml()}</div>
        <div class="field-hint" id="dl1-pick-selected"></div>
      </div>
    </div>`;
  }

  async function openItemEditor(uid) {
    const item = findItem(uid);
    if (!item) return;
    S.modal = { type: "item", uid };
    if (S.game !== "dl1") {
      await ensureCatalog();
      if (!S.modal || S.modal.uid !== uid) return;
    } else {
      await ensureDl1Options();
      if (!S.modal || S.modal.uid !== uid) return;
    }
    const catalogHtml =
      S.game !== "dl1" && S.catalog && S.catalog.length
        ? `<datalist id="id-catalog">${S.catalog
            .flatMap((t) => t.ids.map((id) => `<option value="${esc(id)}">${esc(t.tab)}</option>`))
            .join("")}</datalist>`
        : "";
    const lang = invLang();
    const en = lang === "en";
    const fields = (item.editable || [])
      .map((f) => {
        const limits = [];
        if (f.soft_max != null) limits.push(`${en ? "usually" : "обычно"} ≤ ${f.soft_max}`);
        if (f.hard_max != null) limits.push(`${en ? "max" : "максимум"} ${f.hard_max}`);
        const listAttr = f.key === "name" && S.game !== "dl1" ? `list="id-catalog"` : "";
        const label = (en && INV_FIELD_LABELS_EN[f.key]) || f.label;
        const labelHtml = `<label class="field-label">${esc(label)}
            ${limits.length && f.kind !== "sockets" ? `<span class="field-limit">${esc(limits.join(" · "))}</span>` : ""}
            <span class="over-tag hidden">${en ? "outside the usual limits" : "за рамками обычных лимитов"}</span>
          </label>`;
        const hintHtml = f.hint ? `<div class="field-hint">${esc(f.hint)}</div>` : "";
        if (f.kind === "select") {
          const choices =
            S.game === "dl1"
              ? dl1ChoicesForField(f)
              : f.choices && f.choices.length
              ? f.choices.slice()
              : [{ value: f.value, label_ru: f.value, label_en: f.value }];
          if (!choices.some((c) => String(c.value) === String(f.value))) {
            choices.unshift({ value: f.value, label_ru: f.value, label_en: f.value });
          }
          const opts = choices
            .map((c) => `<option value="${esc(c.value)}" ${String(c.value) === String(f.value) ? "selected" : ""}>${esc(dl1ChoiceLabel(c))}</option>`)
            .join("");
          return `<div class="field" data-field="${esc(f.key)}">
            ${labelHtml}
            <select class="input edit-select" data-edit-key="${esc(f.key)}" data-kind="select" data-original="${esc(f.value)}">${opts}</select>
            ${hintHtml}
          </div>`;
        }
        if (f.kind === "sockets") {
          const cur = String(f.value || "").split(",").filter((x) => x.length);
          return `<div class="field field-wide" data-field="${esc(f.key)}">
            ${labelHtml}
            <input type="hidden" data-edit-key="${esc(f.key)}" data-kind="sockets" data-original="${esc(f.value)}" value="${esc(f.value)}" />
            <div class="socket-list" data-sockets>${dl1SocketRowsHtml(cur)}</div>
            <div class="socket-actions">
              <button type="button" class="btn small" data-action="socket-add">${en ? "+ Add slot" : "+ Добавить слот"}</button>
              <span class="muted" data-socket-count>${cur.length} / 6</span>
            </div>
            ${hintHtml}
          </div>`;
        }
        return `<div class="field" data-field="${esc(f.key)}">
          ${labelHtml}
          <input class="input ${f.kind === "text" ? "mono" : ""}" data-edit-key="${esc(f.key)}" data-kind="${esc(f.kind)}" data-original="${esc(f.value)}" data-soft="${f.soft_max == null ? "" : f.soft_max}" data-hard="${f.hard_max == null ? "" : f.hard_max}" value="${esc(f.value)}" ${listAttr} autocomplete="off" spellcheck="false" />
          ${hintHtml}
        </div>`;
      })
      .join("");
    const stats = (item.stats || []).map((s) => `<span>${esc(s[0])}: <b>${esc(s[1])}</b></span>`).join(" ");
    const pickerHtml = S.game === "dl1" ? dl1PickerHtml() : "";
    const body = `
      <div class="item-editor-head">
        <div class="item-ico">${item.icon ? `<img src="${esc(item.icon)}" alt=""/>` : glyphFor(item)}</div>
        <div style="min-width:0">
          <div class="name">${esc(invItemName(item))}</div>
          <div class="ident">${esc(item.name)}</div>
          <div class="item-tags" style="margin-top:5px">
            <span class="tag cat">${esc(invCatLabel(item))}</span>
            <span class="tag">${esc(invTypeLabel(item))}</span>
            <span class="tag">${esc(invGroupLabel(item.group, item.group_label))}</span>
          </div>
        </div>
      </div>
      ${stats ? `<div class="note"><span class="item-stats">${stats}</span></div>` : ""}
      <div class="spacer"></div>
      ${pickerHtml}
      <div class="form-grid">${fields || `<div class="note warn">${en ? "This item has no editable fields." : "У этого предмета нет редактируемых полей."}</div>`}</div>
      ${catalogHtml}`;
    const foot = `
      <div class="left">
        ${item.can_duplicate && !readOnly() ? `<button class="btn small" data-action="duplicate-item" data-uid="${esc(item.uid)}">${en ? "Duplicate" : "Дублировать"}</button>` : ""}
        ${item.can_delete && !readOnly() ? `<button class="btn small danger" data-action="ask-delete-item" data-uid="${esc(item.uid)}">${en ? "Delete item" : "Удалить предмет"}</button>` : ""}
      </div>
      <button class="btn" data-action="close-modal">${en ? "Cancel" : "Отмена"}</button>
      <button class="btn primary" data-action="apply-item" data-uid="${esc(item.uid)}" ${readOnly() ? "disabled" : ""}>${en ? "Apply" : "Применить"}</button>`;
    openModal(
      `<div class="modal-head"><h3 class="modal-title">${en ? "Edit item" : "Редактирование предмета"}</h3><button class="x-btn" data-action="close-modal">×</button></div>
       <div class="modal-body">${body}</div>
       <div class="modal-foot">${foot}</div>`
    );
    evaluateLimits();
  }

  function evaluateLimits() {
    $$(".field[data-field]").forEach((fieldEl) => {
      const input = $("input[data-edit-key]", fieldEl);
      if (!input) return;
      const kind = input.dataset.kind;
      const v = parseFloat(String(input.value).replace(",", "."));
      const soft = input.dataset.soft === "" ? null : parseFloat(input.dataset.soft);
      const over = Number.isFinite(v) && soft != null && Math.abs(v) > soft;
      fieldEl.classList.toggle("over", over);
      const tag = $(".over-tag", fieldEl);
      if (tag) tag.classList.toggle("hidden", !over);
      void kind;
    });
  }

  async function applyItemEdits(uid) {
    const item = findItem(uid);
    if (!item) return;
    const edits = [];
    $$(".modal [data-edit-key]").forEach((input) => {
      const key = input.dataset.editKey;
      const orig = input.dataset.original;
      const val = input.value.trim();
      if (val === String(orig).trim()) return;
      const kind = input.dataset.kind;
      if (kind === "int") {
        if (!/^-?\d+$/.test(val)) {
          throw new Error(`Поле «${key}»: ожидается целое число`);
        }
      } else if (kind === "float") {
        if (!/^-?\d+([.,]\d+)?$/.test(val)) {
          throw new Error(`Поле «${key}»: ожидается число`);
        }
      }
      edits.push({ uid, key, value: kind === "float" ? val.replace(",", ".") : val });
    });
    if (!edits.length) {
      toast("Значения не изменились", "info", 2000);
      return;
    }
    setBusy(true);
    try {
      const view = await invoke("apply_changes", { req: { item_edits: edits } });
      applyView(view);
      toast("Предмет изменён. Не забудьте сохранить сейв.", "ok");
      closeModal();
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function duplicateItem(uid) {
    setBusy(true);
    try {
      const view = await invoke("apply_changes", { req: { duplicate_uids: [uid] } });
      applyView(view);
      toast("Создана копия предмета. Не забудьте сохранить сейв.", "ok");
      closeModal();
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function deleteItemConfirmed(uid) {
    const item = findItem(uid);
    if (!item) return;
    closeModal();
    const ok = await confirmDialog({
      title: "Удалить предмет?",
      text: `Предмет «${item.display_name}» (${item.name}) будет удалён из сейва. Пока изменения не сохранены, файл на диске не меняется; после сохранения вернуть предмет можно только из бэкапа.`,
      confirmLabel: "Удалить",
      danger: true,
    });
    if (!ok) return;
    setBusy(true);
    try {
      const view = await invoke("apply_changes", { req: { delete_uids: [uid] } });
      applyView(view);
      toast("Предмет удалён. Не забудьте сохранить сейв.", "ok");
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function toggleCosmetic(uid) {
    if (readOnly()) return;
    const all = (S.view && S.view.cosmetics) || [];
    const c = all.find((x) => x.uid === uid);
    if (!c) return;
    setBusy(true);
    try {
      const view = await invoke("apply_changes", {
        req: { cosmetic_edits: [{ uid, unlocked: !c.unlocked }] },
      });
      applyView(view);
      const en = invLang() === "en";
      toast(
        en
          ? `${!c.unlocked ? "Unlocked" : "Locked"}: ${cosmeticName(c)}. Remember to save the save file.`
          : `${!c.unlocked ? "Открыто" : "Закрыто"}: ${cosmeticName(c)}. Не забудьте сохранить сейв.`,
        "ok"
      );
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function unlockAllCosmetics(kind) {
    if (readOnly()) return;
    const en = invLang() === "en";
    const all = (S.view && S.view.cosmetics) || [];
    const pending = all.filter((c) => c.kind === kind && !c.unlocked);
    if (!pending.length) {
      toast(en ? "Everything is already unlocked." : "Всё уже открыто.", "info", 2000);
      return;
    }
    const kindTitle =
      kind === "player"
        ? en
          ? "all player cosmetics"
          : "всю косметику игрока"
        : en
          ? "all buggy cosmetics"
          : "всю косметику багги";
    const ok = await confirmDialog({
      title: en ? "Unlock everything?" : "Открыть всё?",
      text: en
        ? `Unlock ${pending.length} item(s) of ${kindTitle}? The changes are written into the save only after you save the file; make a backup first.`
        : `Открыть ${pending.length} облик(ов): ${kindTitle}? Изменения попадут в сейв только после сохранения файла; сначала сделайте бэкап.`,
      confirmLabel: en ? "Unlock all" : "Открыть всё",
    });
    if (!ok) return;
    setBusy(true);
    try {
      const view = await invoke("apply_changes", {
        req: { cosmetic_edits: pending.map((c) => ({ uid: c.uid, unlocked: true })) },
      });
      applyView(view);
      toast(
        en
          ? `Unlocked ${pending.length} cosmetic(s). Remember to save the save file.`
          : `Открыто обликов: ${pending.length}. Не забудьте сохранить сейв.`,
        "ok"
      );
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  // ---- Save slots swap ----

  function swapHtml() {
    if (S.slots === null) return `<div class="empty">Ищу слоты…</div>`;
    const savs = (S.slots || []).filter((s) => /\.sav$/i.test(s.file_name || s.path || ""));
    if (savs.length < 2) return `<div class="empty">Нужно минимум два слота .sav, чтобы поменять их местами.</div>`;
    const opt = (s) => {
      const who = s.steam_id ? `Steam: ${s.steam_name || "аккаунт " + s.steam_id}${s.steam_name ? " (" + s.steam_id + ")" : ""}` : s.source;
      const lbl = s.label_name ? `[${s.label_name}] ` : "";
      return `${s.file_name} · ${lbl}${who} · ${s.modified} · ${fmtSize(s.size)}`;
    };
    return `<div class="flex" style="margin-bottom:10px">
        <select class="input" id="swap-a" style="flex:1 1 240px;min-width:200px" aria-label="Первый слот">
          ${savs.map((s, i) => `<option value="${esc(s.path)}" ${i === 0 ? "selected" : ""}>${esc(opt(s))}</option>`).join("")}
        </select>
        <span class="swap-arrow" aria-hidden="true">⇄</span>
        <select class="input" id="swap-b" style="flex:1 1 240px;min-width:200px" aria-label="Второй слот">
          ${savs.map((s, i) => `<option value="${esc(s.path)}" ${i === 1 ? "selected" : ""}>${esc(opt(s))}</option>`).join("")}
        </select>
        <button class="btn" data-action="swap-slots">Поменять местами</button>
      </div>
      <div class="note">Полезно, когда игровые слоты ограничены: содержимое двух файлов .sav меняется местами, метки переезжают вместе с содержимым, а оба исходных слота сохраняются в бэкапах. Закройте игру перед свапом.</div>`;
  }

  async function swapSlots() {
    const a = ($("#swap-a") || {}).value;
    const b = ($("#swap-b") || {}).value;
    if (!a || !b) return;
    if (samePath(a, b)) {
      toast("Выберите два разных слота", "warn");
      return;
    }
    const nameA = String(a).split(/[\\/]/).pop();
    const nameB = String(b).split(/[\\/]/).pop();
    const ok = await confirmDialog({
      title: "Поменять слоты местами?",
      text: `Содержимое ${nameA} и ${nameB} поменяется местами. Оба исходных файла будут сохранены в бэкапах (если включён бэкап перед установкой). Игра должна быть закрыта.`,
      confirmLabel: "Поменять",
    });
    if (!ok) return;
    setBusy(true);
    try {
      const res = await invoke("swap_slots", { a, b });
      if (res && res.view) applyView(res.view);
      else if (res && res.closed) {
        applyView(null);
        S.tab = "overview";
      }
      S.slots = null;
      await ensureSlots(true);
      await loadBackups();
      toast((res && res.message) || "Слоты поменялись местами.", "ok", 6000);
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  // ---------------------------------------------------------------------
  // Page: Skills
  // ---------------------------------------------------------------------

  const DL1_SKILL_TREES = [
    {
      key: "power",
      label: "Сила",
      kind: "grid",
      cols: 7,
      rows: 6,
      nodes: [
        { name: "Health2", ru: "Здоровье II", col: 4, row: 3, reqs: ["combatprof1"], reqLevel: 7 },
        { name: "Health1", ru: "Здоровье I", col: 3, row: 1, reqs: ["StunAttacks"], reqLevel: 4 },
        { name: "Multithrow", ru: "Мультиброс", col: 4, row: 0, reqs: ["StunAttacks"], reqLevel: 3 },
        { name: "Stunning", ru: "Оглушение", col: 2, row: 0, reqs: ["StunAttacks"], reqLevel: 3 },
        { name: "combatprof1", ru: "Боевое мастерство I", col: 3, row: 2, reqLevel: 5, major: true },
        { name: "WeaponProficiency", ru: "Владение оружием", col: 2, row: 2, reqs: ["combatprof1"], reqLevel: 6 },
        { name: "Stomp", ru: "Топот", col: 3, row: 3, reqs: ["combatprof1"], reqLevel: 9 },
        { name: "ChargeAttack", ru: "Атака с разбега", col: 4, row: 2, reqs: ["combatprof1"], reqLevel: 6 },
        { name: "Overpowered2b", ru: "Сокрушающий удар", col: 1, row: 2, reqs: ["WeaponProficiency"], reqLevel: 8 },
        { name: "ThrowableDamage", ru: "Урон метательного оружия", col: 5, row: 0, reqs: ["Multithrow"], reqLevel: 9 },
        { name: "GroundPound2", ru: "Удар по земле II", col: 0, row: 3, reqs: ["DeathFromAbove"], reqLevel: 12 },
        { name: "combatprof2", ru: "Боевое мастерство II", col: 3, row: 4, reqLevel: 12, major: true },
        { name: "SpinAttack", ru: "Круговая атака", col: 5, row: 2, reqs: ["ChargeAttack"], reqLevel: 8 },
        { name: "GroundPound", ru: "Удар по земле", col: 2, row: 3, reqs: ["combatprof1"], reqLevel: 7 },
        { name: "Health3", ru: "Здоровье III", col: 2, row: 4, reqs: ["combatprof2"], reqLevel: 13 },
        { name: "KillFrenzy", ru: "Жажда убийства", col: 0, row: 2, reqs: ["Overpowered2b"], reqLevel: 11 },
        { name: "SilentKill", ru: "Бесшумное убийство", col: 4, row: 4, reqs: ["combatprof2"], reqLevel: 13 },
        { name: "SpinAttack2", ru: "Круговая атака II", col: 6, row: 2, reqs: ["SpinAttack"], reqLevel: 11 },
        { name: "StunAttacks", ru: "Оглушающие удары", col: 3, row: 0, reqLevel: 2, major: true },
        { name: "Finisher", ru: "Добивание", col: 1, row: 0, reqs: ["Stunning"], reqLevel: 12 },
        { name: "DeathFromAbove", ru: "Смерть свыше", col: 1, row: 3, reqs: ["GroundPound"], reqLevel: 10 },
        { name: "UltimateFighter", ru: "Идеальный боец", col: 3, row: 5, reqs: ["combatprof2"], reqLevel: 24 },
        { name: "WeaponThrow", ru: "Бросок оружия", col: 4, row: 1, reqs: ["StunAttacks"], reqLevel: 4 }
      ],
    },
    {
      key: "agility",
      label: "Ловкость",
      kind: "grid",
      cols: 6,
      rows: 6,
      nodes: [
        { name: "Dodge", ru: "Уклонение", col: 3, row: 0, reqLevel: 2, major: true },
        { name: "FastBreak", ru: "Быстрый рывок", col: 2, row: 2, reqs: ["runningprof1"], reqLevel: 6 },
        { name: "Slide", ru: "Подкат", col: 4, row: 0, reqs: ["Dodge"], reqLevel: 3 },
        { name: "HealthRegen1", ru: "Регенерация здоровья I", col: 3, row: 1, reqs: ["Dodge"], reqLevel: 5 },
        { name: "runningprof1", ru: "Бегун I", col: 3, row: 2, reqLevel: 5, major: true },
        { name: "NageWaza", ru: "Броски", col: 2, row: 0, reqs: ["Dodge"], reqLevel: 3 },
        { name: "SafeLanding", ru: "Безопасное приземление", col: 4, row: 2, reqs: ["runningprof1"], reqLevel: 6 },
        { name: "Lookback", ru: "Взгляд назад", col: 4, row: 3, reqs: ["runningprof1"], reqLevel: 7 },
        { name: "FastBreak2", ru: "Быстрый рывок II", col: 1, row: 2, reqs: ["FastBreak"], reqLevel: 9 },
        { name: "Tackle", ru: "Толчок", col: 3, row: 3, reqs: ["runningprof1"], reqLevel: 10 },
        { name: "LegBreaker", ru: "Перелом ног", col: 5, row: 0, reqs: ["Slide"], reqLevel: 6 },
        { name: "NageWaza2", ru: "Броски II", col: 1, row: 0, reqs: ["NageWaza"], reqLevel: 9 },
        { name: "runningprof2", ru: "Бегун II", col: 3, row: 4, reqLevel: 12, major: true },
        { name: "SafeLanding2", ru: "Безопасное приземление II", col: 5, row: 2, reqs: ["SafeLanding"], reqLevel: 9 },
        { name: "Tackle2", ru: "Толчок II", col: 2, row: 3, reqs: ["Tackle"], reqLevel: 11 },
        { name: "DropKick2", ru: "Удар с ноги в прыжке II", col: 1, row: 1, reqs: ["DropKick"], reqLevel: 7 },
        { name: "FastBreak3", ru: "Быстрый рывок III", col: 0, row: 2, reqs: ["FastBreak2"], reqLevel: 14 },
        { name: "WallRun", ru: "Бег по стенам", col: 2, row: 4, reqs: ["runningprof2"], reqLevel: 13 },
        { name: "DropKick", ru: "Удар с ноги в прыжке", col: 2, row: 1, reqs: ["Dodge"], reqLevel: 4 },
        { name: "HealthRegen2", ru: "Регенерация здоровья II", col: 4, row: 4, reqs: ["runningprof2"], reqLevel: 13 },
        { name: "UltimateRunner", ru: "Идеальный бегун", col: 3, row: 5, reqs: ["runningprof2"], reqLevel: 24 },
        { name: "JumpOverZombie", ru: "Прыжок через зомби", col: 4, row: 1, reqs: ["Dodge"], reqLevel: 4 },
        { name: "JumpOverZombie2", ru: "Прыжок через зомби II", col: 5, row: 1, reqs: ["JumpOverZombie"], reqLevel: 8 }
      ],
    },
    {
      key: "survivor",
      label: "Выживание",
      kind: "grid",
      cols: 6,
      rows: 6,
      nodes: [
        { name: "Survival101", ru: "Выживание 101", col: 3, row: 0, reqLevel: 2, major: true },
        { name: "BackpackUpgrade2", ru: "Улучшение рюкзака II", col: 2, row: 0, reqs: ["Survival101"], reqLevel: 3 },
        { name: "BlueprintsKnives", ru: "Чертежи ножей", col: 2, row: 1, reqs: ["Survival101"], reqLevel: 4 },
        { name: "Potions", ru: "Зелья", col: 4, row: 0, reqs: ["Survival101"], reqLevel: 3 },
        { name: "ShopDiscount1", ru: "Скидка у торговцев I", col: 3, row: 1, reqs: ["Survival101"], reqLevel: 4 },
        { name: "StatusHook", ru: "Крюк", col: 3, row: 4, reqLevel: 12, major: true },
        { name: "BackpackUpgrade3", ru: "Улучшение рюкзака III", col: 1, row: 0, reqs: ["BackpackUpgrade2"], reqLevel: 6 },
        { name: "BlueprintsGrenades", ru: "Чертежи гранат", col: 1, row: 1, reqs: ["BlueprintsKnives"], reqLevel: 8 },
        { name: "StatusTraps1", ru: "Ловушки I", col: 2, row: 2, reqs: ["craftingexpertise"], reqLevel: 7 },
        { name: "ShopDiscount2", ru: "Скидка у торговцев II", col: 4, row: 1, reqs: ["ShopDiscount1"], reqLevel: 8 },
        { name: "RepairLuck", ru: "Удача при ремонте", col: 4, row: 2, reqs: ["craftingexpertise"], reqLevel: 7 },
        { name: "StatusCamouflage", ru: "Маскировка", col: 2, row: 3, reqs: ["craftingexpertise"], reqLevel: 9 },
        { name: "BlueprintsFirecrackers", ru: "Чертежи петард", col: 0, row: 1, reqs: ["BlueprintsGrenades"], reqLevel: 11 },
        { name: "StatusTraps2", ru: "Ловушки II", col: 1, row: 2, reqs: ["StatusTraps1"], reqLevel: 10 },
        { name: "StatusShield", ru: "Щит", col: 3, row: 3, reqs: ["craftingexpertise"], reqLevel: 8 },
        { name: "ShopDiscount3", ru: "Скидка у торговцев III", col: 5, row: 1, reqs: ["ShopDiscount2"], reqLevel: 11 },
        { name: "NimbleHands", ru: "Ловкие руки", col: 5, row: 2, reqs: ["RepairLuck"], reqLevel: 10 },
        { name: "craftingexpertise", ru: "Мастерство крафта", col: 3, row: 2, reqLevel: 5, major: true },
        { name: "StatusShieldCrafting", ru: "Крафт щита", col: 4, row: 3, reqs: ["StatusShield"], reqLevel: 11 },
        { name: "BoostsExtender", ru: "Продление усилителей", col: 5, row: 0, reqs: ["Potions"], reqLevel: 6 },
        { name: "ElementalCrit", ru: "Стихийный крит", col: 4, row: 4, reqs: ["StatusHook"], reqLevel: 13 },
        { name: "StatusCamouflage2", ru: "Маскировка II", col: 1, row: 3, reqs: ["StatusCamouflage"], reqLevel: 12 },
        { name: "CraftingMaster", ru: "Мастер крафта", col: 2, row: 4, reqs: ["StatusHook"], reqLevel: 14 },
        { name: "UltimateSurvivor", ru: "Идеальный выживший", col: 3, row: 5, reqs: ["StatusHook"], reqLevel: 25 }
      ],
    },
    {
      key: "buggy",
      label: "Багги",
      kind: "grid",
      cols: 6,
      rows: 6,
      nodes: [
        { name: "CarParts1", ru: "Запчасти для багги I", col: 3, row: 0, reqLevel: 2, major: true },
        { name: "CarNitro1", ru: "Нитро I", col: 2, row: 0, reqs: ["CarParts1"], reqLevel: 3 },
        { name: "CarNitro2", ru: "Нитро II", col: 1, row: 0, reqs: ["CarNitro1"], reqLevel: 5 },
        { name: "CarAlarm", ru: "Сигнализация багги", col: 4, row: 0, reqs: ["CarParts1"], reqLevel: 3 },
        { name: "CarRemoteControl", ru: "Дистанционное управление", col: 5, row: 0, reqs: ["CarAlarm"], reqLevel: 5 },
        { name: "CarCage1", ru: "Каркас багги I", col: 2, row: 1, reqs: ["CarParts1"], reqLevel: 4 },
        { name: "CarCage2", ru: "Каркас багги II", col: 1, row: 1, reqs: ["CarCage1"], reqLevel: 6 },
        { name: "CarCage3", ru: "Каркас багги III", col: 0, row: 1, reqs: ["CarCage2"], reqLevel: 10 },
        { name: "CarParts2", ru: "Запчасти для багги II", col: 3, row: 1, reqs: ["CarParts1"], reqLevel: 3 },
        { name: "CarMineLauncher", ru: "Миномёт", col: 4, row: 1, reqs: ["CarParts1"], reqLevel: 4 },
        { name: "CarParts3", ru: "Запчасти для багги III", col: 3, row: 2, reqs: ["CarParts2"], reqLevel: 5, major: true },
        { name: "CarRammingBar1", ru: "Тараны I", col: 2, row: 2, reqs: ["CarParts3"], reqLevel: 6 },
        { name: "CarRammingBar2", ru: "Тараны II", col: 1, row: 2, reqs: ["CarRammingBar1"], reqLevel: 10 },
        { name: "CarUVLights1", ru: "УФ-фары I", col: 4, row: 2, reqs: ["CarParts3"], reqLevel: 6 },
        { name: "CarUVLights2", ru: "УФ-фары II", col: 5, row: 2, reqs: ["CarUVLights1"], reqLevel: 10 },
        { name: "CarFuelTank1", ru: "Топливный бак I", col: 2, row: 3, reqs: ["CarParts3"], reqLevel: 7 },
        { name: "CarFuelTank2", ru: "Топливный бак II", col: 1, row: 3, reqs: ["CarFuelTank1"], reqLevel: 10 },
        { name: "CarSuspension", ru: "Подвеска", col: 3, row: 3, reqs: ["CarParts3"], reqLevel: 6 },
        { name: "CarRepair1", ru: "Ремонт багги I", col: 4, row: 3, reqs: ["CarParts3"], reqLevel: 7 },
        { name: "CarParts4", ru: "Запчасти для багги IV", col: 3, row: 4, reqs: ["CarParts3"], reqLevel: 8, major: true },
        { name: "CarElectricCage", ru: "Электрическая клетка", col: 2, row: 4, reqs: ["CarParts4"], reqLevel: 9 },
        { name: "CarFlamethrower", ru: "Огнемёт", col: 4, row: 4, reqs: ["CarParts4"], reqLevel: 9 },
        { name: "CarParts5", ru: "Запчасти для багги V", col: 3, row: 5, reqs: ["CarParts4"], reqLevel: 12 }
      ],
    },
    {
      key: "legend",
      label: "Легенда",
      kind: "legend",
      cols: 2,
      rows: 5,
      nodes: [
        { name: "LegendSkill_UnarmedDamage", ru: "Урон без оружия", col: 0, row: 0, maxLevel: 25 },
        { name: "LegendSkill_OneHandedDamage", ru: "Урон одноручным оружием", col: 0, row: 1, maxLevel: 25 },
        { name: "LegendSkill_TwoHandedDamage", ru: "Урон двуручным оружием", col: 0, row: 2, maxLevel: 25 },
        { name: "LegendSkill_BowDamage", ru: "Урон из лука", col: 0, row: 3, maxLevel: 25 },
        { name: "LegendSkill_FirearmsDamage", ru: "Урон огнестрелом", col: 0, row: 4, maxLevel: 25 },
        { name: "LegendSkill_ThrowingDamage", ru: "Урон метательным оружием", col: 1, row: 0, maxLevel: 25 },
        { name: "LegendSkill_MaxStamina", ru: "Макс. выносливость", col: 1, row: 1, maxLevel: 25 },
        { name: "LegendSkill_MaxHealth", ru: "Макс. здоровье", col: 1, row: 2, maxLevel: 25 },
        { name: "LegendSkill_HealthRegeneration", ru: "Регенерация здоровья", col: 1, row: 3, maxLevel: 25 },
        { name: "LegendSkill_HealingEfficiency", ru: "Эффективность лечения", col: 1, row: 4, maxLevel: 25 }
      ],
    },
  ];

  const DL1_EXTRA_SKILLS = [
    { name: "AutoSkill_ReputationLevel2", ru: "Автонавык: репутация 2", branch: "survivor" },
    { name: "AutoSkill_ReputationLevel3", ru: "Автонавык: репутация 3", branch: "survivor" },
    { name: "AutoSkill_ReputationLevel4", ru: "Автонавык: репутация 4", branch: "survivor" }
  ];

  const DL1_KNOWN_SKILLS = new Set([...DL1_SKILL_TREES.flatMap((b) => b.nodes.map((n) => n.name)), ...DL1_EXTRA_SKILLS.map((n) => n.name)]);

  const skillDirty = new Map();
  const DL1_BRANCH_ICONS = { power: "⚔", agility: "➤", survivor: "✚", buggy: "⚙", legend: "★" };
  const DL1_INFO = new Map();
  for (const b of DL1_SKILL_TREES) for (const n of b.nodes) DL1_INFO.set(n.name, { ru: n.ru, branch: b.key });
  for (const x of DL1_EXTRA_SKILLS) DL1_INFO.set(x.name, { ru: x.ru, branch: x.branch });

  function dl1SkillValue(s) {
    if (skillDirty.has(s.uid)) return skillDirty.get(s.uid);
    return String(s.points);
  }

  function dl1SkillPoints(s) {
    if (!s) return 0;
    if (skillDirty.has(s.uid)) {
      const v = skillDirty.get(s.uid);
      return /^\d+$/.test(v) ? Number(v) : 0;
    }
    return s.points;
  }

  function dl1BranchStats(branch, map) {
    let total = branch.nodes.length;
    let learned = 0;
    for (const n of branch.nodes) {
      const s = map.get(n.name);
      if (s && dl1SkillPoints(s) > 0) learned++;
    }
    if (branch.key === "survivor") {
      for (const x of DL1_EXTRA_SKILLS) {
        total++;
        const s = map.get(x.name);
        if (s && dl1SkillPoints(s) > 0) learned++;
      }
    }
    return { learned, total, pct: total ? Math.round((learned / total) * 100) : 0 };
  }

  function dl1LegendLevel(skills) {
    const vals = skills
      .filter((s) => /^AutoSkill_LegendLevel\d+$/.test(s.name))
      .map((s) => ({ s, n: Number(s.name.replace(/\D+/g, "")) }));
    if (!vals.length) return 0;
    const maxEntry = Math.max(...vals.map((v) => v.n));
    const learned = vals.filter((v) => dl1SkillPoints(v.s) > 0).map((v) => v.n);
    if (!learned.length) return 0;
    const top = Math.max(...learned);
    // In saves without the 250 threshold entry, the top 225 tier is the maximum legend level 250.
    if (top === maxEntry && maxEntry <= 225) return 250;
    return top;
  }

  function dl1LegendProgress(skills) {
    const level = dl1LegendLevel(skills);
    return { learned: level, total: 250, pct: Math.round((level / 250) * 100) };
  }

  function dl1SetLegendLevel(level) {
    if (readOnly()) return;
    const input = $("input[data-legend-level]");
    const raw = Number(String(level).replace(",", "."));
    if (!Number.isFinite(raw) || String(level).trim() === "") {
      if (input) input.value = String(dl1LegendLevel(S.view.skills || []));
      toast("Введите уровень легенды от 0 до 250", "warn", 2200);
      return;
    }
    const target = Math.max(0, Math.min(250, Math.round(raw)));
    if (input) input.value = String(target);
    for (const s of S.view.skills || []) {
      const m = /^AutoSkill_LegendLevel(\d+)$/.exec(s.name);
      if (!m || !s.editable) continue;
      const tier = Number(m[1]);
      const want = tier <= target ? "1" : "0";
      if (String(s.points) === want) skillDirty.delete(s.uid);
      else skillDirty.set(s.uid, want);
    }
    render();
  }

  function dl1SetBranchCount(branchKey, count) {
    if (readOnly()) return;
    const branch = DL1_SKILL_TREES.find((b) => b.key === branchKey);
    if (!branch) return;
    const map = new Map((S.view.skills || []).map((s) => [s.name, s]));
    const names = branch.nodes.map((n) => n.name);
    if (branch.key === "survivor") for (const x of DL1_EXTRA_SKILLS) names.push(x.name);
    const items = names.map((name) => map.get(name)).filter((s) => s && s.editable);
    const input = $("input[data-skill-count]");
    const raw = Number(String(count).replace(",", "."));
    if (!Number.isFinite(raw) || String(count).trim() === "") {
      if (input) input.value = String(dl1BranchStats(branch, map).learned);
      toast(`Введите число от 0 до ${items.length}`, "warn", 2200);
      return;
    }
    const target = Math.max(0, Math.min(items.length, Math.round(raw)));
    if (input) input.value = String(target);
    const learned = items.filter((s) => dl1SkillPoints(s) > 0);
    const unlearned = items.filter((s) => dl1SkillPoints(s) <= 0);
    const keep = new Set();
    if (target <= learned.length) {
      for (const s of learned.slice(0, target)) keep.add(s.uid);
      for (const s of learned) {
        if (!keep.has(s.uid)) {
          if (s.points === 0) skillDirty.delete(s.uid);
          else skillDirty.set(s.uid, "0");
        }
      }
    } else {
      for (const s of learned) keep.add(s.uid);
      for (const s of unlearned.slice(0, target - learned.length)) keep.add(s.uid);
    }
    for (const s of unlearned) {
      if (keep.has(s.uid)) {
        if (s.points === 1) skillDirty.delete(s.uid);
        else skillDirty.set(s.uid, "1");
      } else if (s.points === 0) {
        skillDirty.delete(s.uid);
      } else {
        skillDirty.set(s.uid, "0");
      }
    }
    render();
  }

  function dl1SkillInput(s, extraClass = "") {
    return `<input class="input sk-lvl-input ${extraClass}" type="number" inputmode="numeric" min="0" max="65535" step="1" data-skill-uid="${esc(s.uid)}" data-original="${s.points}" value="${esc(dl1SkillValue(s))}" />`;
  }

  function dl1ToggleBtn(s, learned, label = "") {
    return `<button class="sk-toggle ${learned ? "on" : ""}" data-action="skill-toggle" data-uid="${esc(s.uid)}" title="${learned ? "Сбросить в 0" : "Установить 1"}" aria-label="Переключить ${esc(label || "навык")}">${learned ? "✓" : "○"}</button>`;
  }

  function dl1SpecialRow(s, displayName, sub, toggle) {
    const pts = dl1SkillPoints(s);
    const learned = pts > 0;
    const dirty = skillDirty.has(s.uid);
    const raw = dl1SkillValue(s);
    const valid = /^\d+$/.test(raw) && Number(raw) <= 65535;
    const editable = s.editable && !readOnly();
    return `<div class="sk-special-row ${learned ? "learned" : ""} ${dirty ? "dirty" : ""} ${valid ? "" : "invalid"}" title="${esc(s.name)}">
      <div class="sk-special-name">${esc(displayName)}${sub ? `<span class="sk-special-sub">${esc(sub)}</span>` : ""}</div>
      <div class="sk-special-edit">
        ${
          editable
            ? `<span class="sk-node-lvl-cap">ур.</span>${dl1SkillInput(s)}${toggle ? dl1ToggleBtn(s, learned, displayName) : ""}`
            : `<div class="num">${s.points}</div><span class="sk-missing">только просмотр</span>`
        }
      </div>
    </div>`;
  }

  function dl1TreeHtml(branch, map) {
    const wide = branch.key === "legend";
    const P = 18, W = wide ? 300 : 134, H = wide ? 88 : 98, GX = wide ? 40 : 14, GY = 12;
    const stepX = W + GX, stepY = H + GY;
    const width = P * 2 + branch.cols * W + (branch.cols - 1) * GX;
    const height = P * 2 + branch.rows * H + (branch.rows - 1) * GY;
    const pos = new Map();
    for (const n of branch.nodes) {
      const x = P + n.col * stepX;
      const y = P + n.row * stepY;
      pos.set(n.name, { x, y, cx: x + W / 2, cy: y + H / 2 });
    }
    const clip = (cx, cy, dx, dy) => {
      if (!dx && !dy) return [cx, cy];
      const sc = Math.min(dx ? W / 2 / Math.abs(dx) : Infinity, dy ? H / 2 / Math.abs(dy) : Infinity);
      return [cx + dx * sc, cy + dy * sc];
    };
    let edges = "";
    for (const n of branch.nodes) {
      const to = pos.get(n.name);
      for (const r of n.reqs || []) {
        const from = pos.get(r);
        if (!from) continue;
        const dx = to.cx - from.cx;
        const dy = to.cy - from.cy;
        const len = Math.hypot(dx, dy) || 1;
        const p1 = clip(from.cx, from.cy, dx, dy);
        const p2 = clip(to.cx, to.cy, -dx, -dy);
        const tx = p2[0] - (dx / len) * 4;
        const ty = p2[1] - (dy / len) * 4;
        const active = dl1SkillPoints(map.get(n.name)) > 0 && dl1SkillPoints(map.get(r)) > 0;
        edges += `<line x1="${p1[0].toFixed(1)}" y1="${p1[1].toFixed(1)}" x2="${tx.toFixed(1)}" y2="${ty.toFixed(1)}" class="sk-edge ${active ? "active" : ""}" marker-end="url(#${active ? "sk-arrow-on" : "sk-arrow"})" />`;
      }
    }
    let nodes = "";
    for (const n of branch.nodes) {
      const s = map.get(n.name);
      const p = pos.get(n.name);
      const pts = s ? dl1SkillPoints(s) : 0;
      const learned = pts > 0;
      const raw = s ? dl1SkillValue(s) : "";
      const dirty = !!(s && skillDirty.has(s.uid));
      const valid = !s || (/^\d+$/.test(raw) && Number(raw) <= 65535);
      const editable = !!(s && s.editable && !readOnly());
      const toggle = n.maxLevel == null || n.maxLevel <= 1;
      const reqNames = (n.reqs || []).map((r) => (DL1_INFO.get(r) ? DL1_INFO.get(r).ru : r));
      const tip = [
        `${n.ru} (${n.name})`,
        reqNames.length ? `Требует: ${reqNames.join(", ")}` : "",
        n.reqLevel ? `Уровень ветки: ${n.reqLevel}` : "",
        n.maxLevel && n.maxLevel > 1 ? `Максимальный уровень: ${n.maxLevel}` : "",
      ]
        .filter(Boolean)
        .join(" · ");
      const reqLabel = n.reqLevel ? `<span class="sk-node-req" title="Требуемый уровень ветки: ${n.reqLevel}">с ${n.reqLevel} ур.</span>` : "";
      const maxLabel = n.maxLevel && n.maxLevel > 1 ? `<span class="sk-node-max" title="Максимальный уровень">до ${n.maxLevel}</span>` : "";
      nodes += `<div class="sk-node ${learned ? "learned" : ""} ${n.major ? "major" : ""} ${s ? "" : "missing"} ${dirty ? "dirty" : ""} ${valid ? "" : "invalid"}" style="left:${p.x}px;top:${p.y}px;width:${W}px;height:${H}px" title="${esc(tip)}">
        <div class="sk-node-top">${reqLabel}${maxLabel}<span class="sk-node-state">${s ? (learned ? "изучен" : "не изучен") : "нет в сейве"}</span></div>
        <div class="sk-node-name">${esc(n.ru)}</div>
        <div class="sk-node-edit">${
          !s
            ? `<span class="sk-missing">—</span>`
            : editable
              ? `<span class="sk-node-lvl-cap">ур.</span>${dl1SkillInput(s)}${toggle ? dl1ToggleBtn(s, learned, n.ru) : ""}`
              : `<span class="num">${s.points}</span><span class="sk-missing">только просмотр</span>`
        }</div>
      </div>`;
    }
    return `<div class="sk-tree-scroll"><div class="sk-tree" style="width:${width}px;height:${height}px">
      <svg class="sk-edges" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" aria-hidden="true">
        <defs>
          <marker id="sk-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="5.5" markerHeight="5.5" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="rgba(255,255,255,0.28)"/></marker>
          <marker id="sk-arrow-on" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="5.5" markerHeight="5.5" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="#dd8b1b"/></marker>
        </defs>
        ${edges}
      </svg>
      ${nodes}
    </div></div>`;
  }

  function dl1SkillsBody(skills) {
    const map = new Map(skills.map((s) => [s.name, s]));
    const base = skills.filter((s) => !/^(AutoSkill_LegendLevel|LegendSkill_)/.test(s.name));
    const learned = base.filter((s) => dl1SkillPoints(s) > 0).length;
    const thresholds = skills
      .filter((s) => /^AutoSkill_LegendLevel\d+$/.test(s.name))
      .sort((a, b) => Number(a.name.replace(/\D+/g, "")) - Number(b.name.replace(/\D+/g, "")));
    const legendLevel = dl1LegendLevel(skills);
    const legendCount = skills.filter((s) => /^LegendSkill_/.test(s.name) && dl1SkillPoints(s) > 0).length;

    if (!S.skillBranch || !DL1_SKILL_TREES.some((b) => b.key === S.skillBranch)) S.skillBranch = DL1_SKILL_TREES[0].key;
    const branch = DL1_SKILL_TREES.find((b) => b.key === S.skillBranch);
    const stats = branch.key === "legend" ? dl1LegendProgress(skills) : dl1BranchStats(branch, map);

    const mapped = new Set();
    for (const b of DL1_SKILL_TREES) for (const n of b.nodes) mapped.add(n.name);
    for (const x of DL1_EXTRA_SKILLS) mapped.add(x.name);
    for (const t of thresholds) mapped.add(t.name);
    const unknown = skills.filter((s) => !mapped.has(s.name));

    let html = `<div class="sk-tabs" role="tablist" aria-label="Ветки навыков">`;
    for (const b of DL1_SKILL_TREES) {
      const st = b.key === "legend" ? dl1LegendProgress(skills) : dl1BranchStats(b, map);
      const active = b.key === branch.key;
      html += `<button class="sk-tab ${active ? "active" : ""}" role="tab" aria-selected="${active ? "true" : "false"}" data-action="skill-branch" data-branch="${b.key}">
        <span class="sk-tab-ico">${DL1_BRANCH_ICONS[b.key] || "◆"}</span>
        <span class="sk-tab-body">
          <span class="sk-tab-name">${esc(b.label)}</span>
          <span class="sk-tab-meta">${st.learned} / ${st.total} · ${st.pct}%</span>
          <span class="sk-tab-bar"><i style="width:${st.pct}%"></i></span>
        </span>
      </button>`;
    }
    html += `</div>`;

    let countControl = "";
    if (branch.key === "legend") {
      countControl = readOnly()
        ? `<span class="group-count">Уровень легенды ${legendLevel} / 250</span>`
        : `<label class="sk-count" title="Уровень легенды 0…250. Порог 225 в сейвах без записи 250 считается максимальным уровнем 250. Введите своё значение.">
            <span class="sk-count-label">Уровень легенды</span>
            <input class="input sk-count-input" type="number" inputmode="numeric" min="0" max="250" step="1" data-legend-level="1" aria-label="Уровень легенды" value="${legendLevel}" />
            <span class="sk-count-total">/ 250</span>
          </label>`;
    } else {
      countControl = readOnly()
        ? `<span class="group-count">${stats.learned} / ${stats.total} изучено</span>`
        : `<label class="sk-count" title="Сколько навыков в этой ветке изучено. Введите своё значение от 0 до ${stats.total}.">
            <span class="sk-count-label">Изучено</span>
            <input class="input sk-count-input" type="number" inputmode="numeric" min="0" max="${stats.total}" step="1" data-skill-count="${branch.key}" aria-label="Количество изученных навыков в ветке ${esc(branch.label)}" value="${stats.learned}" />
            <span class="sk-count-total">/ ${stats.total}</span>
          </label>`;
    }

    html += `<div class="card sk-tree-card">
      <div class="card-head">
        <div>
          <h3 class="card-title"><span class="dot"></span>Ветка «${esc(branch.label)}»</h3>
          <p class="card-desc">${
            branch.kind === "legend"
              ? "Легендарные навыки: уровень 0…25. Число можно ввести вручную; изменения попадут в сейв после применения."
              : "Расположение и связи как в игровом меню навыков: стрелки идут от изученных навыков к следующим. Кнопка ✓ переключает 0/1."
          }</p>
        </div>
        ${countControl}
      </div>
      ${dl1TreeHtml(branch, map)}
    </div>`;

    if (branch.key === "survivor") {
      html += `<div class="card">
        <div class="card-head"><h3 class="card-title"><span class="dot"></span>Дополнительно</h3><span class="group-count">${DL1_EXTRA_SKILLS.length} шт.</span></div>
        <div class="sk-special-list">${DL1_EXTRA_SKILLS.map((x) => {
          const s = map.get(x.name);
          return s ? dl1SpecialRow(s, x.ru, x.name, true) : "";
        }).join("")}</div>
      </div>`;
    }

    if (unknown.length) {
      html += `<div class="card">
        <div class="card-head"><h3 class="card-title"><span class="dot"></span>Навыки вне дерева</h3><span class="group-count">${unknown.length} шт.</span></div>
        <div class="sk-special-list">${unknown.map((s) => dl1SpecialRow(s, s.display_name || s.name, s.display_name !== s.name ? s.name : "", false)).join("")}</div>
      </div>`;
    }

    html += `<div class="card">
      <div class="card-head">
        <div>
          <h3 class="card-title"><span class="dot"></span>Уровень и легенда</h3>
          <p class="card-desc">DL1 хранит уровни отдельных навыков (1 — обычный навык изучен) и пороги легенды 25…250. Точный уровень легенды между порогами в сейве не хранится.</p>
        </div>
      </div>
      <div class="skill-summary">
        <div class="skill-stat"><div class="skill-stat-value">${learned} / ${base.length}</div><div class="skill-stat-label">Навыков изучено</div></div>
        <div class="skill-stat"><div class="skill-stat-value">${legendLevel ? `${legendLevel} / 250` : "—"}</div><div class="skill-stat-label">Уровень легенды</div></div>
        <div class="skill-stat"><div class="skill-stat-value">${legendCount} / 10</div><div class="skill-stat-label">Легендарных навыков прокачано</div></div>
      </div>
    </div>`;
    return html;
  }

  function pageSkills() {
    if (!saveOpen()) {
      return `<div class="page-head"><div><h1 class="page-title">Навыки</h1></div></div>
        <div class="empty"><div class="big">✦</div><b>Сейв не открыт.</b></div>`;
    }
    const v = S.view;
    const skills = v.skills || [];
    if (!skills.length) {
      return `<div class="page-head"><div><h1 class="page-title">Навыки</h1></div></div>
        <div class="empty"><div class="big">✦</div><b>Навыки не найдены в этом сейве.</b></div>`;
    }
    const groups = new Map();
    for (const s of skills) {
      if (!groups.has(s.group_label)) groups.set(s.group_label, []);
      groups.get(s.group_label).push(s);
    }
    let body = "";
    if (S.game === "dl1") {
      body = dl1SkillsBody(skills);
    } else {
      for (const [label, arr] of groups) {
        body += `<div class="card"><div class="card-head"><h3 class="card-title"><span class="dot"></span>${esc(label)}</h3><span class="group-count">${arr.length} шт.</span></div>`;
        body += arr
          .map(
            (s) => `<div class="skill-row">
              <div style="min-width:0">
                <div class="skill-name" title="${esc(s.name)}">${esc(s.display_name)}</div>
                ${s.display_name !== s.name ? `<div class="skill-id">${esc(s.name)}</div>` : ""}
              </div>
              ${
                s.editable && !readOnly()
                  ? `<input class="input sm" type="number" min="0" max="65535" step="1" data-skill-uid="${esc(s.uid)}" data-original="${s.points}" value="${s.points}" />
                     <span class="muted" style="font-size:12px">очков (u16)</span>`
                  : `<div class="num">${s.points}</div><span class="muted" style="font-size:12px">только просмотр</span>`
              }
            </div>`
          )
          .join("");
        body += `</div>`;
      }
    }
    const note =
      S.game === "dl1"
        ? `<div class="note info">Уровень навыка DL1 — целое число 0…65535: 1 у обычного изученного навыка, у легендарных навыков — уровень прокачки. Кнопка ✓ быстро ставит 0/1 у обычных навыков. После «Применить изменения» сохраните сейв, чтобы записать значения в файл.</div>`
        : `<div class="note info">Очки навыков меняются в пределах u16 (0–65535). После применения изменения попадут в память редактора — сохраните сейв, чтобы записать их.</div>`;
    const dirtyCount = skillDirty.size;
    return `
      <div class="page-head">
        <div>
          <h1 class="page-title">Навыки</h1>
          <div class="page-sub">${
            S.game === "dl1"
              ? "Ветки как в игровом меню: Сила, Ловкость, Выживание, Багги и Легенда. Изменения применяются кнопкой «Применить изменения»."
              : "Базовые и легендарные навыки из сейва. Значения применяются только после нажатия «Применить изменения»."
          }</div>
        </div>
        <div class="page-actions">
          <button class="btn primary" data-action="apply-skills" ${dirtyCount === 0 || readOnly() ? "disabled" : ""}>Применить изменения (${dirtyCount})</button>
        </div>
      </div>
      ${S.game === "dl1" ? `${body}${note}` : `${note}${body}`}`;
  }

  function skillNodeVisual(input) {
    const raw = input.value.trim();
    const valid = /^\d+$/.test(raw) && Number(raw) <= 65535;
    const learned = valid && Number(raw) > 0;
    const dirty = raw !== input.dataset.original;
    const card = input.closest(".sk-node, .sk-threshold, .sk-special-row");
    if (card) {
      card.classList.toggle("learned", learned);
      card.classList.toggle("dirty", dirty);
      card.classList.toggle("invalid", !valid);
      const state = card.querySelector(".sk-node-state");
      if (state) state.textContent = learned ? "изучен" : "не изучен";
      const toggle = card.querySelector(".sk-toggle");
      if (toggle) {
        toggle.classList.toggle("on", learned);
        toggle.textContent = learned ? "✓" : "○";
        toggle.title = learned ? "Сбросить в 0" : "Установить 1";
      }
    }
  }

  function collectSkillInput(input) {
    const uid = input.dataset.skillUid;
    const orig = input.dataset.original;
    if (input.value.trim() === orig) skillDirty.delete(uid);
    else skillDirty.set(uid, input.value.trim());
    skillNodeVisual(input);
    const btn = $('[data-action="apply-skills"]');
    if (btn) {
      btn.disabled = skillDirty.size === 0 || readOnly();
      btn.textContent = `Применить изменения (${skillDirty.size})`;
    }
  }

  async function applySkills() {
    const edits = [];
    for (const [uid, val] of skillDirty) {
      if (!/^\d+$/.test(val)) {
        handleError("Значение навыка должно быть целым неотрицательным числом");
        return;
      }
      const n = Number(val);
      if (n < 0 || n > 65535) {
        handleError("Значение навыка должно быть в диапазоне 0…65535");
        return;
      }
      edits.push({ uid, points: n });
    }
    if (!edits.length) return;
    setBusy(true);
    try {
      const view = await invoke("apply_changes", { req: { skill_edits: edits } });
      skillDirty.clear();
      applyView(view);
      toast("Навыки изменены. Не забудьте сохранить сейв.", "ok");
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  // ---------------------------------------------------------------------
  // Page: Presets
  // ---------------------------------------------------------------------

  function pagePresets() {
    const canUse = saveOpen() && !readOnly();
    return `
      <div class="page-head">
        <div>
          <h1 class="page-title">Пресеты</h1>
          <div class="page-sub">Пресет — это набор предметов со статами из открытого сейва. Его можно применить к другому сейву той же игры: совпадающие предметы получат статы из пресета. Пресеты DL1, DL2 и Beast несовместимы между собой.</div>
        </div>
        <div class="page-actions">
          <button class="btn" data-action="import-preset">Импортировать из файла…</button>
        </div>
      </div>
      <div class="card">
        <div class="card-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>Создать пресет из текущего сейва</h3>
            <p class="card-desc">В пресет попадут все предметы открытого сейва с их статами${saveOpen() ? ` (${S.view.items.length} шт.)` : ""}. ${canUse ? "" : "Откройте сейв в режиме редактирования, чтобы создавать пресеты."}</p>
          </div>
        </div>
        <div class="flex">
          <input class="input" id="preset-title" placeholder="Название пресета, например «Топ оружие»" style="max-width:360px" ${saveOpen() ? "" : "disabled"} />
          <button class="btn primary" data-action="save-preset" ${saveOpen() ? "" : "disabled"}>Сохранить в редакторе</button>
          <button class="btn" data-action="export-preset" ${saveOpen() ? "" : "disabled"}>Экспортировать в файл…</button>
        </div>
        <div class="note" style="margin-top:10px">Пресет умеет менять только статы уже имеющихся предметов (количество, прочность, уровень, сид, ремонты). Если предмета из пресета в целевом сейве нет, он будет пропущен — добавлять новые предметы в сейв пресет не может. Пропуски показываются в отчёте после применения.</div>
      </div>
      <div class="card">
        <div class="card-head">
          <h3 class="card-title"><span class="dot"></span>Мои пресеты <span class="group-count">${S.presets.length}</span></h3>
          <button class="btn small ghost" data-action="refresh-presets">Обновить</button>
        </div>
        <div id="presets-root">${presetsHtml()}</div>
      </div>`;
  }

  function presetsHtml() {
    if (!S.presets.length) {
      return `<div class="empty"><div class="big">❖</div><b>Пресетов пока нет.</b><br/>Создайте пресет из открытого сейва или импортируйте файл <span class="mono">*.dlpreset.json</span>.</div>`;
    }
    return S.presets
      .map(
        (p) => `<div class="row-card ${p.valid ? "" : "invalid"}">
        <div class="ico">${p.valid ? "❖" : "⚠"}</div>
        <div class="body">
          <div class="title">${esc(p.title)}
            ${p.valid ? `<span class="chip ok no-dot">подходит для ${esc(gameTitle())}</span>` : `<span class="chip err no-dot">другая игра: ${esc(p.game)}</span>`}
            <span class="tag">${p.items_count} предмет(ов)</span>
          </div>
          <div class="meta">${esc(fmtDate(p.created_at))} · ${esc(p.file_name)}</div>
        </div>
        <div class="actions">
          <button class="btn small primary" data-action="apply-preset" data-path="${esc(p.path)}" ${!p.valid || !saveOpen() || readOnly() ? "disabled" : ""} title="${!saveOpen() ? "Сначала откройте сейв" : readOnly() ? "Сейв только для чтения" : "Применить пресет к открытому сейву"}">Применить</button>
          <button class="btn small danger" data-action="delete-preset" data-path="${esc(p.path)}">Удалить</button>
        </div>
      </div>`
      )
      .join("");
  }

  async function savePreset(exportToFile) {
    const title = ($("#preset-title") || {}).value || "";
    try {
      if (exportToFile) {
        const path = await invoke("export_preset", { title, uids: [] });
        if (path) toast(`Пресет сохранён в файл: ${path}`, "ok", 5200);
      } else {
        const info = await invoke("save_preset", { title, uids: [] });
        toast(`Пресет «${info.title}» сохранён (${info.items_count} предметов)`, "ok");
        await loadPresets();
        render();
      }
    } catch (e) {
      handleError(e);
    }
  }

  async function importPreset() {
    try {
      const path = await invoke("pick_file", { kind: "preset" });
      if (!path) return;
      const info = await invoke("import_preset", { path });
      toast(`Пресет «${info.title}» импортирован (${info.items_count} предметов)`, "ok");
      await loadPresets();
      render();
    } catch (e) {
      handleError(e);
    }
  }

  async function applyPreset(path) {
    setBusy(true);
    try {
      const res = await invoke("apply_preset", { path });
      applyView(res.view);
      if (res.skipped && res.skipped.length) {
        toast(res.message, "warn", 7000);
        openModal(
          `<div class="modal-head"><h3 class="modal-title">Пресет применён с пропусками</h3><button class="x-btn" data-action="close-modal">×</button></div>
           <div class="modal-body">
             <div class="note ok">Изменено предметов: <b>${res.applied}</b>.</div>
             <div class="note warn"><b>Пропущены (нет в этом сейве или нечего менять):</b><br/>${res.skipped.map(esc).join("<br/>")}</div>
           </div>
           <div class="modal-foot"><button class="btn primary" data-action="close-modal">Понятно</button></div>`,
          { narrow: false }
        );
      } else {
        toast(res.message, "ok", 5200);
      }
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function deletePreset(path) {
    const ok = await confirmDialog({ title: "Удалить пресет?", text: "Файл пресета будет удалён с диска.", confirmLabel: "Удалить", danger: true });
    if (!ok) return;
    try {
      await invoke("delete_preset", { path });
      await loadPresets();
      render();
      toast("Пресет удалён", "ok", 2200);
    } catch (e) {
      handleError(e);
    }
  }

  // ---------------------------------------------------------------------
  // Page: Item List
  // ---------------------------------------------------------------------

  function ilAvailableFields() {
    if (!S.view) return [];
    return LIST_FIELDS.filter((f) => S.view.items.some((i) => i.list_fields_ru[f] || i.list_fields_en[f]));
  }

  function ilVisibleItems() {
    if (!S.view) return [];
    const q = S.il.q.trim().toLowerCase();
    return S.view.items.filter((it) => {
      if (S.il.cat !== "all" && it.category !== S.il.cat) return false;
      if (q && !(it.display_name || "").toLowerCase().includes(q) && !(it.name || "").toLowerCase().includes(q)) return false;
      return true;
    });
  }

  function pageItemList() {
    if (!saveOpen()) {
      return `<div class="page-head"><div><h1 class="page-title">Item List</h1></div></div>
        <div class="empty"><div class="big">≡</div><b>Сейв не открыт.</b><br/>Откройте сохранение: Item List собирает список из предметов инвентаря и хранилища этого сейва.</div>`;
    }
    const v = S.view;
    const avail = ilAvailableFields();
    const cats = itemCategories(v);
    const lang = S.il.language;
    const fmt = S.il.format;
    const selCount = S.view.items.filter((i) => S.il.selected.has(i.uid)).length;
    return `
      <div class="page-head">
        <div>
          <h1 class="page-title">Item List</h1>
          <div class="page-sub">Выберите предметы и поля, язык и формат — и экспортируйте список в <span class="mono">.txt</span>. Источник — предметы из открытого сейва (${v.items.length} шт.).</div>
        </div>
        <div class="page-actions">
          <span class="chip accent no-dot" id="il-sel-chip">Выбрано: ${selCount}</span>
        </div>
      </div>
      <div class="il-layout">
        <div>
          <div class="card">
            <div class="card-head"><h3 class="card-title"><span class="dot"></span>1. Предметы</h3><span class="group-count" id="il-visible-count"></span></div>
            <div class="toolbar">
              <div class="search"><input class="input" id="il-q" placeholder="Поиск по названию или ID…" value="${esc(S.il.q)}" autocomplete="off" spellcheck="false" /></div>
              <select class="input" id="il-cat" style="width:auto;min-width:150px">
                <option value="all">Все категории</option>
                ${cats.map(([k, l]) => `<option value="${esc(k)}" ${S.il.cat === k ? "selected" : ""}>${esc(l)}</option>`).join("")}
              </select>
              <button class="btn small" data-action="il-select-visible">Выбрать видимые</button>
              <button class="btn small ghost" data-action="il-select-none">Снять все</button>
            </div>
            <div class="il-items" id="il-items">${ilItemsHtml()}</div>
          </div>
          <div class="card">
            <div class="card-head"><h3 class="card-title"><span class="dot"></span>2. Поля</h3><span class="group-count">${S.il.fields.size} из ${avail.length}</span></div>
            <div class="il-fields">
              ${avail
                .map(
                  (f) => `<label class="check"><input type="checkbox" data-il-field="${f}" ${S.il.fields.has(f) ? "checked" : ""} /> ${esc(FIELD_LABELS[f][lang === "en" ? 1 : 0])} <span class="faint mono" style="font-size:10.5px">${f}</span></label>`
                )
                .join("")}
            </div>
            <div class="card-head" style="margin-top:4px"><h3 class="card-title"><span class="dot"></span>3. Язык и формат</h3></div>
            <div class="il-options">
              <div class="radio-group" id="il-lang-group">
                <label class="radio-pill ${lang === "ru" ? "on" : ""}"><input type="radio" name="il-lang" value="ru" ${lang === "ru" ? "checked" : ""}/>Русский</label>
                <label class="radio-pill ${lang === "en" ? "on" : ""}"><input type="radio" name="il-lang" value="en" ${lang === "en" ? "checked" : ""}/>English</label>
              </div>
              <div class="radio-group" id="il-format-group">
                <label class="radio-pill ${fmt === "lines" ? "on" : ""}"><input type="radio" name="il-format" value="lines" ${fmt === "lines" ? "checked" : ""}/>Блоки по строкам</label>
                <label class="radio-pill ${fmt === "comma" ? "on" : ""}"><input type="radio" name="il-format" value="comma" ${fmt === "comma" ? "checked" : ""}/>Одна строка через запятую</label>
              </div>
            </div>
            <div class="note">«Блоки по строкам» — каждый предмет отдельным блоком «Поле: значение», блоки разделены пустой строкой. «Через запятую» — каждый предмет одной строкой: «Поле: значение, Поле: значение».</div>
          </div>
        </div>
        <div>
          <div class="card">
            <div class="card-head">
              <h3 class="card-title"><span class="dot"></span>Предпросмотр</h3>
              <div class="flex">
                <button class="btn small" data-action="il-copy">Копировать</button>
                <button class="btn small primary" data-action="il-export">Экспортировать .txt</button>
              </div>
            </div>
            <pre class="preview selectable" id="il-preview">${esc(S.previewText || "Выберите предметы и поля — здесь появится текст.")}</pre>
            <div class="il-summary" id="il-summary">${esc(S.previewInfo)}</div>
          </div>
        </div>
      </div>`;
  }

  function ilItemsHtml() {
    const items = ilVisibleItems();
    const vc = $("#il-visible-count");
    if (vc) vc.textContent = `показано ${items.length}`;
    if (!items.length) return `<div class="empty" style="margin:6px">Ничего не найдено</div>`;
    return items
      .map(
        (it) => `<label class="il-item">
          <input type="checkbox" data-il-item="${esc(it.uid)}" ${S.il.selected.has(it.uid) ? "checked" : ""} />
          <span class="item-ico" style="width:28px;height:28px;flex:0 0 28px;font-size:14px;border-radius:7px">${it.icon ? `<img src="${esc(it.icon)}" alt=""/>` : glyphFor(it)}</span>
          <span class="nm" title="${esc(it.name)}">${esc(it.display_name)}</span>
          <span class="sub">${esc(it.type_ru || it.category_ru || "")}</span>
        </label>`
      )
      .join("");
  }

  function ilRequest() {
    const avail = ilAvailableFields();
    const fields = LIST_FIELDS.filter((f) => S.il.fields.has(f) && avail.includes(f));
    const ids = S.view ? S.view.items.filter((i) => S.il.selected.has(i.uid)).map((i) => i.uid) : [];
    return { item_uids: ids, fields, language: S.il.language, format: S.il.format };
  }

  function updateSelChip() {
    const chip = $("#il-sel-chip");
    if (chip && S.view) chip.textContent = `Выбрано: ${S.view.items.filter((i) => S.il.selected.has(i.uid)).length}`;
  }

  async function updatePreview() {
    if (!S.view) return;
    const tok = ++S.ilTok;
    const req = ilRequest();
    if (!req.item_uids.length) {
      S.previewText = "Отметьте хотя бы один предмет.";
      S.previewInfo = "";
      paintPreview();
      return;
    }
    if (!req.fields.length) {
      S.previewText = "Отметьте хотя бы одно поле.";
      S.previewInfo = "";
      paintPreview();
      return;
    }
    try {
      const text = await invoke("render_export", { req });
      if (tok !== S.ilTok) return;
      S.previewText = text;
      const lines = text.split("\n\n").length;
      S.previewInfo = `Предметов: ${req.item_uids.length} · полей: ${req.fields.length} · блоков в тексте: ${lines} · символов: ${text.length}`;
    } catch (e) {
      if (tok !== S.ilTok) return;
      S.previewText = typeof e === "string" ? e : String(e);
      S.previewInfo = "";
    }
    paintPreview();
  }

  function paintPreview() {
    const pre = $("#il-preview");
    if (pre) pre.textContent = S.previewText || "Выберите предметы и поля — здесь появится текст.";
    const sum = $("#il-summary");
    if (sum) sum.textContent = S.previewInfo;
  }

  async function saveExportPrefs() {
    if (!S.settings) return;
    const merged = { ...S.settings, export_language: S.il.language, export_format: S.il.format };
    try {
      const s = await invoke("update_settings", { settings: merged });
      S.settings = s;
      S.boot.info.settings = s;
    } catch (_) {
      /* не критично */
    }
  }

  function onIlLanguageChange(lang) {
    S.il.language = lang;
    $$("#il-lang-group .radio-pill").forEach((p) => p.classList.toggle("on", $("input", p).value === lang));
    const labels = $$(".il-fields .check");
    const avail = ilAvailableFields();
    labels.forEach((lab, i) => {
      const f = avail[i];
      if (f) lab.childNodes[2].textContent = " " + FIELD_LABELS[f][lang === "en" ? 1 : 0] + " ";
    });
    saveExportPrefs();
    updatePreview();
  }

  function onIlFormatChange(fmt) {
    S.il.format = fmt;
    $$("#il-format-group .radio-pill").forEach((p) => p.classList.toggle("on", $("input", p).value === fmt));
    saveExportPrefs();
    updatePreview();
  }

  async function exportItemList() {
    const req = ilRequest();
    if (!req.item_uids.length) {
      toast("Отметьте хотя бы один предмет", "warn");
      return;
    }
    if (!req.fields.length) {
      toast("Отметьте хотя бы одно поле", "warn");
      return;
    }
    try {
      const res = await invoke("export_list", { req, path: null });
      toast(`Список сохранён: ${res.path} (${fmtSize(res.bytes)})`, "ok", 6000);
    } catch (e) {
      const msg = typeof e === "string" ? e : String(e);
      if (msg.includes("отменён")) toast("Экспорт отменён", "info", 2200);
      else handleError(e);
    }
  }

  async function copyPreview() {
    const text = S.previewText || "";
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      toast("Текст скопирован в буфер обмена", "ok", 2200);
    } catch (_) {
      const ta = document.createElement("textarea");
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      try {
        document.execCommand("copy");
        toast("Текст скопирован", "ok", 2200);
      } catch (e2) {
        toast("Не удалось скопировать", "err");
      }
      ta.remove();
    }
  }

  // ---------------------------------------------------------------------
  // Page: Backups
  // ---------------------------------------------------------------------

  function pageBackups() {
    const dir = S.boot ? S.boot.backups_dir : "";
    return `
      <div class="page-head">
        <div>
          <h1 class="page-title">Бэкапы</h1>
          <div class="page-sub">Ручные и автоматические копии сохранений. Автобэкапы делаются перед каждой записью, установкой в слот и восстановлением; их количество и папка настраиваются.</div>
        </div>
        <div class="page-actions">
          <button class="btn" data-action="refresh-backups">Обновить</button>
          <button class="btn ghost" data-action="goto" data-tab="settings">Настройки бэкапов</button>
        </div>
      </div>
      <div class="card">
        <div class="card-head">
          <div>
            <h3 class="card-title"><span class="dot"></span>Создать бэкап сейчас</h3>
            <p class="card-desc">Снимок открытого сейва в папку бэкапов. ${saveOpen() ? `Файл: ${esc(S.view.file_name)}` : "Откройте сейв, чтобы создать бэкап."}</p>
          </div>
        </div>
        <div class="flex">
          <input class="input" id="backup-note" placeholder="Заметка (необязательно), например «до правки навыков»" style="max-width:420px" />
          <button class="btn primary" data-action="create-backup" ${saveOpen() ? "" : "disabled"}>Создать бэкап</button>
        </div>
        <div class="note" style="margin-top:10px">Папка бэкапов: <span class="mono selectable">${esc(dir)}</span> · хранить последних: <b>${S.settings ? S.settings.max_backups : "—"}</b> · автобэкап перед записью: <b>${S.settings && S.settings.auto_backup ? "вкл" : "выкл"}</b></div>
      </div>
      <div class="card">
        <div class="card-head">
          <h3 class="card-title"><span class="dot"></span>Список бэкапов <span class="group-count">${S.backups.length}</span></h3>
        </div>
        <div id="backups-root">${backupsHtml()}</div>
      </div>`;
  }

  function backupsHtml() {
    if (!S.backups.length) {
      return `<div class="empty"><div class="big">⟲</div><b>Бэкапов пока нет.</b><br/>Создайте первый бэкап кнопкой выше — или он появится автоматически перед первой записью сейва.</div>`;
    }
    return S.backups
      .map(
        (b) => `<div class="row-card">
        <div class="ico">⟲</div>
        <div class="body">
          <div class="title">${esc(b.source_name)} <span class="tag">${fmtSize(b.size)}</span></div>
          <div class="meta">${esc(b.created_at)} · ${esc(b.file_name)}${b.note ? ` · <span class="accent">${esc(b.note)}</span>` : ""}</div>
        </div>
        <div class="actions">
          <button class="btn small primary" data-action="restore-backup" data-path="${esc(b.path)}" title="${saveOpen() ? "Восстановить в открытый сейв" : "Сначала откройте сейв"}">Восстановить</button>
          <button class="btn small" data-action="export-backup" data-path="${esc(b.path)}">Экспорт…</button>
          <button class="btn small danger" data-action="delete-backup" data-path="${esc(b.path)}">Удалить</button>
        </div>
      </div>`
      )
      .join("");
  }

  async function createBackup(note) {
    setBusy(true);
    try {
      const entry = await invoke("create_backup", { note: note || "" });
      toast(`Бэкап создан: ${entry.file_name}`, "ok");
      await loadBackups();
      if (S.tab === "backups" || S.tab === "overview") render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function restoreBackup(path) {
    const b = S.backups.find((x) => x.path === path);
    const ok = await confirmDialog({
      title: "Восстановить бэкап?",
      text: `Бэкап ${b ? b.file_name : path} будет записан в открытый сейв (${S.view ? S.view.path : "—"}). Текущее содержимое файла сначала попадёт в новый бэкап.`,
      confirmLabel: "Восстановить",
    });
    if (!ok) return;
    setBusy(true);
    try {
      const view = await invoke("restore_backup", { path });
      applyView(view, { newFile: true });
      toast("Бэкап восстановлен в сейв", "ok");
      await loadBackups();
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function deleteBackup(path) {
    const ok = await confirmDialog({ title: "Удалить бэкап?", text: "Файл бэкапа будет удалён с диска без возможности восстановления.", confirmLabel: "Удалить", danger: true });
    if (!ok) return;
    try {
      await invoke("delete_backup", { path });
      await loadBackups();
      render();
      toast("Бэкап удалён", "ok", 2200);
    } catch (e) {
      handleError(e);
    }
  }

  async function exportBackup(path) {
    try {
      const dest = await invoke("export_backup", { path });
      if (dest) toast(`Бэкап сохранён: ${dest}`, "ok", 5000);
    } catch (e) {
      handleError(e);
    }
  }

  // ---------------------------------------------------------------------
  // Page: Settings
  // ---------------------------------------------------------------------

  function settingRow(name, desc, ctl, wide) {
    return `<div class="set-row ${wide ? "wide" : ""}">
      <div class="set-text"><div class="set-name">${name}</div><div class="set-desc">${desc}</div></div>
      <div class="set-ctl">${ctl}</div>
    </div>`;
  }

  function pageSettings() {
    const s = S.settings || {};
    const b = S.boot;
    let candidates = S.coverCandidates || [];
    const candHtml = candidates.length
      ? `<div class="note info" style="margin-top:6px">Найдено изображений для фона: <b>${candidates.length}</b>. Первое подходящее используется автоматически. <span class="mono selectable">${esc(candidates[0])}</span></div>`
      : `<div class="note warn" style="margin-top:6px">Обложка для этой игры не найдена (нет файлов в кэше Steam и обоев в папке игры). Используется собственный тематический фон — можно выбрать своё изображение.</div>`;
    const installed = b && b.installed_display ? b.installed_display : "не определена";
    return `
      <div class="page-head">
        <div>
          <h1 class="page-title">Настройки</h1>
          <div class="page-sub">Настройки применяются сразу и сохраняются в профиле редактора ${esc(profile().title)}.</div>
        </div>
      </div>
      <div class="settings-grid">
      <div class="card full">
        <div class="card-head"><h3 class="card-title set-card-head"><span class="set-card-ico">◈</span>Версия игры</h3></div>
        <div class="grid cols-3" style="margin-bottom:12px">
          <div class="stat"><div class="stat-label">Поддерживаемая версия</div><div class="stat-value accent">${esc(b ? b.supported_display : "")}</div><div class="stat-note">записана в профиль редактора</div></div>
          <div class="stat"><div class="stat-label">Ваша версия игры</div><div class="stat-value">${esc(installed)}</div><div class="stat-note">${S.view ? "сейв: " + esc(S.view.game_version) : "откройте сейв, чтобы увидеть версию из файла"}</div></div>
          <div class="stat"><div class="stat-label">Папка игры</div><div class="stat-value" style="font-size:12.5px;overflow-wrap:anywhere">${esc(b && b.game_dir ? b.game_dir : "не найдена")}</div><div class="stat-note">${b && b.game_exe ? esc(b.game_exe) : "укажите папку вручную, если игра установлена нестандартно"}</div></div>
        </div>
        ${settingRow(
          "Папка или exe игры",
          "Нужна, если игра установлена не в стандартном месте Steam: по ней редактор определяет версию игры и ищет обложку. Оставьте пустым для автоопределения.",
          `<div class="path-line" style="min-width:420px;flex:1 1 420px">
             <input class="input mono" data-setting="game_path" data-kind="path" placeholder="Автоопределение (Steam)" value="${esc(s.game_path || "")}" />
             <button class="btn small" data-action="pick-game-exe">Выбрать exe…</button>
             <button class="btn small ghost" data-action="clear-setting" data-key="game_path">Сбросить</button>
           </div>`,
          true
        )}
      </div>

      <div class="card">
        <div class="card-head"><h3 class="card-title set-card-head"><span class="set-card-ico">⟲</span>Бэкапы</h3></div>
        ${settingRow(
          "Автобэкап перед записью",
          "Перед каждой перезаписью открытого сейва (и перед сохранением копии поверх существующего файла) создаётся резервная копия.",
          `<label class="check"><input type="checkbox" data-setting="auto_backup" data-kind="bool" ${s.auto_backup ? "checked" : ""}/> Включён</label>`
        )}
        ${settingRow(
          "Бэкап перед установкой в слот",
          "Перед записью сейва в другой слот существующий файл слота сохраняется в бэкап.",
          `<label class="check"><input type="checkbox" data-setting="backup_before_install" data-kind="bool" ${s.backup_before_install ? "checked" : ""}/> Включён</label>`
        )}
        ${settingRow(
          "Хранить последних копий",
          "Ротация автобэкапов: при превышении лимита самые старые копии удаляются. Ручные бэкапы тоже участвуют в ротации.",
          `<input class="input" type="number" min="1" max="500" step="1" style="width:110px" data-setting="max_backups" data-kind="int" value="${s.max_backups != null ? s.max_backups : 20}" />`
        )}
        ${settingRow(
          "Папка бэкапов",
          `Куда складывать копии. По умолчанию: <span class="mono">${esc(b ? b.info.data_dir : "")}\\backups</span>`,
          `<div class="path-line" style="min-width:420px;flex:1 1 420px">
             <input class="input mono" data-setting="backup_dir" data-kind="path" placeholder="По умолчанию (папка редактора)" value="${esc(s.backup_dir || "")}" />
             <button class="btn small" data-action="pick-backup-dir">Выбрать папку…</button>
             <button class="btn small ghost" data-action="clear-setting" data-key="backup_dir">Сбросить</button>
           </div>`,
          true
        )}
      </div>

      <div class="card">
        <div class="card-head"><h3 class="card-title set-card-head"><span class="set-card-ico">▧</span>Фон редактора</h3></div>
        ${settingRow(
          "Затемнённая обложка игры",
          "Фоном ставится обложка вашей игры, найденная локально (кэш Steam или обои в папке игры), под затемняющим слоем. В поставку редактора изображения не входят.",
          `<label class="check"><input type="checkbox" data-setting="use_cover" data-kind="bool" ${s.use_cover ? "checked" : ""}/> Использовать обложку</label>`
        )}
        ${settingRow(
          "Своё изображение для фона",
          "Можно выбрать собственный файл (jpg/png/webp). Если обложка мешает читаемости — выключите её или выберите однотонный тематический фон.",
          `<div class="path-line" style="min-width:420px;flex:1 1 420px">
             <input class="input mono" data-setting="cover_path" data-kind="path" placeholder="Автопоиск обложки" value="${esc(s.cover_path || "")}" />
             <button class="btn small" data-action="pick-cover">Выбрать изображение…</button>
             <button class="btn small ghost" data-action="clear-setting" data-key="cover_path">Сбросить</button>
           </div>`,
          true
        )}
        ${candHtml}
        <div class="flex" style="margin-top:10px">
          <button class="btn small" data-action="preview-cover">Обновить фон</button>
          <span class="faint" style="font-size:12px">Изменения фона применяются сразу после сохранения настройки.</span>
        </div>
      </div>

      <div class="card">
        <div class="card-head"><h3 class="card-title set-card-head"><span class="set-card-ico">≡</span>Item List по умолчанию</h3></div>
        ${settingRow(
          "Язык экспорта",
          "Язык подписей полей в экспортируемом .txt. Переключается и на самой странице Item List.",
          `<select class="input" style="width:190px" data-setting="export_language" data-kind="text">
             <option value="ru" ${s.export_language !== "en" ? "selected" : ""}>Русский</option>
             <option value="en" ${s.export_language === "en" ? "selected" : ""}>English</option>
           </select>`
        )}
        ${settingRow(
          "Формат экспорта",
          "Блоки по строкам или один абзац через запятую для каждого предмета.",
          `<select class="input" style="width:260px" data-setting="export_format" data-kind="text">
             <option value="lines" ${s.export_format !== "comma" ? "selected" : ""}>Блоки по строкам</option>
             <option value="comma" ${s.export_format === "comma" ? "selected" : ""}>Одна строка через запятую</option>
           </select>`
        )}
      </div>

      <div class="card full">
        <div class="card-head"><h3 class="card-title set-card-head"><span class="set-card-ico">ⓘ</span>Папки и сведения</h3></div>
        <div class="settings-info-grid">
          <div class="note"><b>Данные редактора</b><br/><span class="mono selectable">${esc(b ? b.info.data_dir : "")}</span></div>
          <div class="note"><b>Бэкапы</b><br/><span class="mono selectable">${esc(b ? b.backups_dir : "")}</span></div>
          <div class="note"><b>Пресеты</b><br/><span class="mono selectable">${esc(b ? b.presets_dir : "")}</span></div>
          <div class="note"><b>Версия редактора</b><br/><b>0.1.0</b> · Игра: <b>${esc(profile().title)}</b> · Steam App ID: <b>${esc(String(profile().steam_app_id || ""))}</b></div>
        </div>
        <div class="note warn" style="margin-top:10px">Редактор не является официальным продуктом Techland. Иконки, названия предметов и обложка читаются из вашей локальной установки игры и не распространяются вместе с программой. Перед правками делайте бэкап; после записи проверяйте копию в игре.</div>
      </div>
      </div>`;
  }

  async function saveSettingFromControl(el) {
    const key = el.dataset.setting;
    const kind = el.dataset.kind;
    let value;
    if (kind === "bool") value = !!el.checked;
    else if (kind === "int") {
      const n = parseInt(el.value, 10);
      if (!Number.isFinite(n) || n < 1) {
        toast("Введите целое число не меньше 1", "warn");
        el.value = S.settings.max_backups;
        return;
      }
      value = Math.min(500, n);
      el.value = value;
    } else {
      value = el.value.trim();
      if (kind === "path" && value === "") value = null;
    }
    const patch = { [key]: value };
    const merged = { ...S.settings, ...patch };
    try {
      const s = await invoke("update_settings", { settings: merged });
      S.settings = s;
      S.boot.info.settings = s;
      const needBoot = ["game_path", "backup_dir", "cover_path"].includes(key);
      const coverChanged = ["cover_path", "use_cover", "game_path"].includes(key);
      if (needBoot) {
        await reloadBoot();
        S.slots = null;
        ensureSlots(true);
        if (key === "game_path") {
          S.coverCandidates = await invoke("cover_candidates_list").catch(() => []);
          await loadCover();
        }
      }
      if (coverChanged) await loadCover();
      toast("Настройки сохранены", "ok", 1800);
      if (S.tab === "settings") render();
    } catch (e) {
      handleError(e);
    }
  }

  // ---------------------------------------------------------------------
  // Modal helpers
  // ---------------------------------------------------------------------

  function openModal(innerHtml, opts = {}) {
    const root = $("#modal-root");
    root.innerHTML = `<div class="modal-backdrop" data-modal-backdrop><div class="modal ${opts.narrow ? "narrow" : ""}">${innerHtml}</div></div>`;
  }

  function closeModal() {
    const root = $("#modal-root");
    if (!root) return;
    if (S.confirmResolve) {
      const r = S.confirmResolve;
      S.confirmResolve = null;
      r(false);
    }
    root.innerHTML = "";
    S.modal = null;
  }

  function confirmDialog({ title, text, confirmLabel = "Подтвердить", danger = false }) {
    return new Promise((resolve) => {
      S.confirmResolve = resolve;
      openModal(
        `<div class="modal-head"><h3 class="modal-title">${esc(title)}</h3><button class="x-btn" data-action="close-modal">×</button></div>
         <div class="modal-body"><div class="note ${danger ? "warn" : ""}">${esc(text)}</div></div>
         <div class="modal-foot">
           <button class="btn" data-action="confirm-no">Отмена</button>
           <button class="btn ${danger ? "danger" : "primary"}" data-action="confirm-yes">${esc(confirmLabel)}</button>
         </div>`,
        { narrow: true }
      );
    });
  }

  function resolveConfirm(v) {
    const r = S.confirmResolve;
    S.confirmResolve = null;
    const root = $("#modal-root");
    if (root) root.innerHTML = "";
    if (r) r(v);
  }

  function openLabelModal(path, scope) {
    let cur = { name: "", tags: [] };
    let embedded = false;
    if (scope === "view" && S.view && samePath(S.view.path, path)) {
      cur = S.view.label || cur;
      embedded = !!S.view.label_embedded;
    } else {
      const s = (S.slots || []).find((x) => samePath(x.path, path));
      if (s) {
        cur = { name: s.label_name || "", tags: s.label_tags || [] };
        embedded = !!s.label_embedded;
      }
    }
    const file = String(path).split(/[\\/]/).pop();
    const ap = activeProfile();
    const authorLine = ap
      ? `<b>${esc(ap.name || "без имени")}</b>${ap.steam_id ? ` · Steam ID: <span class="mono">${esc(ap.steam_id)}</span>` : ""}${ap.github ? ` · GitHub: <b>${esc(ap.github)}</b>` : ""}`
      : `<span class="muted">профиль не создан</span>`;
    S.modal = { kind: "label", path, scope };
    openModal(
      `<div class="modal-head"><h3 class="modal-title">Название и теги сейва</h3><button class="x-btn" data-action="close-modal">×</button></div>
       <div class="modal-body">
         <div class="note">Файл: <span class="mono">${esc(file)}</span>. Метка хранится локально в редакторе. «Вшить метку в файл» сразу запишет её в gzip-заголовок (FEXTRA): данные сейва не меняются, перед записью создаётся бэкап. Если галочку не ставить, метка останется локальной и попадёт в заголовок при следующем сохранении сейва.</div>
         <div class="field" style="margin-top:14px">
           <label class="field-label" for="label-name-input">Название</label>
           <input id="label-name-input" class="input" maxlength="80" placeholder="Например: основной сейв, перед финалом" value="${esc(cur.name || "")}" />
           <div class="field-hint">До 80 символов. Показывается в списке слотов вместо имени файла.</div>
         </div>
         <div class="field" style="margin-top:12px">
           <label class="field-label" for="label-tags-input">Теги</label>
           <input id="label-tags-input" class="input" placeholder="через запятую: основной, оружие, тест" value="${esc((cur.tags || []).join(", "))}" />
           <div class="field-hint">До 16 тегов, каждый до 32 символов. Можно через запятую.</div>
         </div>
         <div class="field" style="margin-top:12px">
           <label class="field-label">Автор метки (вшивается в файл)</label>
           <div class="readonly-box">${authorLine} <button class="btn small ghost" data-action="open-profiles" style="margin-left:6px">Сменить профиль</button></div>
           <div class="field-hint">Берётся из активного профиля. При сохранении метки автором станет этот профиль — его имя и Steam/GitHub увидят другие пользователи редактора.</div>
         </div>
         <label class="check-line" style="margin-top:14px">
           <input type="checkbox" id="label-embed-input" ${embedded ? "checked" : ""} />
           <span><b>Вшить метку в файл сейва</b><br/><span class="muted">Gzip-заголовок (FEXTRA); сжатые данные сейва остаются байт-в-байт.</span></span>
         </label>
       </div>
       <div class="modal-foot">
         <button class="btn" data-action="close-modal">Отмена</button>
         <button class="btn primary" data-action="save-label">Сохранить</button>
       </div>`
    );
    const input = $("#label-name-input");
    if (input) {
      input.focus();
      input.select();
    }
  }

  async function saveLabelFromModal() {
    const m = S.modal;
    if (!m || m.kind !== "label") return;
    const nameEl = $("#label-name-input");
    const tagsEl = $("#label-tags-input");
    const embedEl = $("#label-embed-input");
    const name = nameEl ? nameEl.value.trim() : "";
    const tags = tagsEl
      ? tagsEl.value
          .split(/[,;]/)
          .map((s) => s.trim())
          .filter(Boolean)
      : [];
    const embed = !!(embedEl && embedEl.checked);
    setBusy(true);
    try {
      const res = await invoke("set_save_label", { path: m.path, label: { name, tags }, embed });
      closeModal();
      if (res.view) {
        applyView(res.view);
      } else if (S.view && samePath(S.view.path, m.path)) {
        S.view.label = res.label;
        S.view.label_embedded = res.embedded;
      }
      await loadBackups();
      await ensureSlots(true);
      toast(res.message, "ok", 4800);
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  // ---------------------------------------------------------------------
  // Local profiles (author of labels)
  // ---------------------------------------------------------------------

  function openProfileModal(editId) {
    const state = S.profiles || { active: "", profiles: [] };
    const list = state.profiles || [];
    const editing = list.find((p) => p.id === editId) || null;
    const rows = list
      .map((p) => {
        const isActive = p.id === state.active;
        const links = [
          p.steam_id ? `<a class="profile-link" href="${esc(steamUrl(p.steam_id))}" target="_blank" rel="noopener noreferrer">Steam</a>` : "",
          p.github ? `<a class="profile-link" href="https://github.com/${encodeURIComponent(p.github)}" target="_blank" rel="noopener noreferrer">GitHub: ${esc(p.github)}</a>` : "",
        ]
          .filter(Boolean)
          .join(" ");
        return `<div class="profile-row ${isActive ? "active" : ""}">
          <div class="profile-row-main">
            <div class="profile-row-name">${esc(p.name)} ${isActive ? `<span class="tag embedded">активный</span>` : ""}</div>
            <div class="profile-row-meta">${p.steam_id ? `Steam: ${esc(p.steam_id)}` : "Steam не указан"}${p.github ? ` · GitHub: ${esc(p.github)}` : ""}</div>
            ${links ? `<div class="profile-row-links">${links}</div>` : ""}
          </div>
          <div class="profile-row-actions">
            ${!isActive ? `<button class="btn small" data-action="profile-select" data-id="${esc(p.id)}">Выбрать</button>` : ""}
            <button class="btn small" data-action="profile-edit" data-id="${esc(p.id)}">Изменить</button>
            ${list.length > 1 ? `<button class="btn small ghost" data-action="profile-delete" data-id="${esc(p.id)}">Удалить</button>` : ""}
          </div>
        </div>`;
      })
      .join("");
    S.modal = { kind: "profiles", editId: editing ? editing.id : "" };
    openModal(
      `<div class="modal-head"><h3 class="modal-title">Профили автора меток</h3><button class="x-btn" data-action="close-modal">×</button></div>
       <div class="modal-body">
         <div class="note">Профили локальные и нужны, чтобы подписывать метки сейвов своим именем. Это не аккаунты и не вход через сервисы: имя, Steam и GitHub просто сохраняются в профиле и вшиваются в метку. Один профиль действует во всех трёх редакторах.</div>
         <div class="profile-list" style="margin-top:14px">${rows || `<div class="empty">Профилей пока нет — создайте первый.</div>`}</div>
         <div class="profile-form">
           <div class="profile-form-title">${editing ? `Изменить профиль «${esc(editing.name)}»` : "Новый профиль"}</div>
           <div class="field" style="margin-top:10px">
             <label class="field-label" for="profile-name-input">Имя (вшивается как автор метки)</label>
             <input id="profile-name-input" class="input" maxlength="60" placeholder="Например: Skeltx" value="${esc(editing ? editing.name : "")}" />
           </div>
           <div class="field" style="margin-top:10px">
             <label class="field-label" for="profile-steam-input">Steam (необязательно)</label>
             <input id="profile-steam-input" class="input" maxlength="120" placeholder="SteamID64, ID аккаунта или ссылка steamcommunity.com/…" value="${esc(editing ? editing.steam_id : "")}" />
             <div class="field-hint">Автоматически определяется локальный Steam-аккаунт. Ссылка на профиль заработает после сохранения.</div>
           </div>
           <div class="field" style="margin-top:10px">
             <label class="field-label" for="profile-github-input">GitHub (необязательно)</label>
             <input id="profile-github-input" class="input" maxlength="80" placeholder="Ник на GitHub, например Skeltx" value="${esc(editing ? editing.github : "")}" />
             <div class="field-hint">Логин или ссылка https://github.com/… — будет ссылкой на профиль.</div>
           </div>
           <div class="profile-form-actions">
             <button class="btn small" data-action="profile-detect" title="Подставить локальный Steam-аккаунт">Заполнить из Steam</button>
             ${editing ? `<button class="btn small" data-action="profile-new">Новый профиль</button>` : ""}
             <button class="btn primary small" data-action="profile-save">${editing ? "Сохранить профиль" : "Создать профиль"}</button>
           </div>
         </div>
       </div>
       <div class="modal-foot">
         <button class="btn" data-action="close-modal">Закрыть</button>
       </div>`
    );
    const input = $("#profile-name-input");
    if (input) {
      input.focus();
      input.select();
    }
  }

  async function saveProfileFromModal() {
    const m = S.modal;
    if (!m || m.kind !== "profiles") return;
    const id = m.editId || "";
    const name = (($("#profile-name-input") || {}).value || "").trim();
    const steam_id = (($("#profile-steam-input") || {}).value || "").trim();
    const github = (($("#profile-github-input") || {}).value || "").trim();
    if (!name) {
      toast("Укажите имя профиля", "warn", 2600);
      const el = $("#profile-name-input");
      if (el) el.focus();
      return;
    }
    setBusy(true);
    try {
      const res = await invoke("save_profile", { profile: { id, name, steam_id, github } });
      setProfilesState(res);
      const ap = activeProfile();
      openProfileModal("");
      render();
      toast(`Профиль сохранён. Активный: ${ap ? ap.name : "—"}`, "ok", 2800);
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function selectProfile(id) {
    setBusy(true);
    try {
      const res = await invoke("set_active_profile", { id });
      setProfilesState(res);
      const ap = activeProfile();
      openProfileModal("");
      render();
      toast(`Активный профиль: ${ap ? ap.name : "—"}`, "ok", 2600);
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function deleteProfile(id) {
    const p = ((S.profiles || {}).profiles || []).find((x) => x.id === id);
    const ok = await confirmDialog({
      title: "Удалить профиль?",
      text: `Профиль «${p ? p.name : id}» будет удалён. Метки, уже вшитые в сейвы, останутся с именем автора.`,
      confirmLabel: "Удалить",
      danger: true,
    });
    if (!ok) {
      openProfileModal("");
      return;
    }
    setBusy(true);
    try {
      const res = await invoke("delete_profile", { id });
      setProfilesState(res);
      openProfileModal("");
      render();
      toast("Профиль удалён", "ok", 2400);
    } catch (e) {
      handleError(e);
      openProfileModal("");
    } finally {
      setBusy(false);
    }
  }

  async function detectSteamIntoForm() {
    try {
      const res = await invoke("detect_steam_profile");
      if (!res || !res.steam_id) {
        toast("Локальный Steam-аккаунт не найден", "warn", 3200);
        return;
      }
      const sid = $("#profile-steam-input");
      const nm = $("#profile-name-input");
      if (sid) sid.value = res.steam_id || "";
      if (nm && !nm.value.trim() && res.name) nm.value = res.name;
      toast(`Steam: ${res.name || "аккаунт"} (${res.steam_id})`, "ok", 2600);
    } catch (e) {
      handleError(e);
    }
  }

  // ---------------------------------------------------------------------
  // Save actions
  // ---------------------------------------------------------------------

  async function doSave() {
    if (!saveOpen() || readOnly()) return;
    setBusy(true);
    try {
      const res = await invoke("save_overwrite");
      applyView(res.view);
      S.il.fields.size; // no-op keep
      toast(res.message, "ok", 5000);
      await loadBackups();
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function doSaveAs() {
    if (!saveOpen() || readOnly()) return;
    try {
      const name = S.view.file_name || "save.sav";
      const path = await invoke("pick_save_path", { defaultName: name });
      if (!path) return;
      setBusy(true);
      const res = await invoke("save_as", { path });
      applyView(res.view);
      toast(res.message, "ok", 5000);
      await loadBackups();
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  async function installToSlot() {
    const sel = $("#install-select");
    if (!sel || !sel.value) return;
    const dest = sel.value;
    const name = dest.split(/[\\/]/).pop();
    const ok = await confirmDialog({
      title: "Установить сейв в слот?",
      text: `Текущие изменения будут записаны в файл слота ${name}. Существующий файл слота сначала попадёт в бэкап. Продолжить?`,
      confirmLabel: "Установить",
    });
    if (!ok) return;
    setBusy(true);
    try {
      const res = await invoke("install_slot", { path: dest });
      toast(res.message, "ok", 6000);
      await loadBackups();
      await ensureSlots(true);
      render();
    } catch (e) {
      handleError(e);
    } finally {
      setBusy(false);
    }
  }

  // ---------------------------------------------------------------------
  // Event handling
  // ---------------------------------------------------------------------

  async function onClick(e) {
    const target = e.target.closest("[data-action]");
    if (!target) {
      if (e.target.matches && e.target.matches("[data-modal-backdrop]")) {
        if (S.confirmResolve) resolveConfirm(false);
        else closeModal();
      }
      return;
    }
    const action = target.dataset.action;
    if (target.disabled) return;

    switch (action) {
      case "nav":
        switchTab(target.dataset.tab);
        break;
      case "goto":
        switchTab(target.dataset.tab);
        break;
      case "open-file":
        await openSaveDialog();
        break;
      case "open-slot":
        await openSavePath(target.dataset.path);
        break;
      case "edit-label":
        openLabelModal(target.dataset.path, target.dataset.scope);
        break;
      case "save-label":
        await saveLabelFromModal();
        break;
      case "open-profiles":
        openProfileModal("");
        break;
      case "profile-edit":
        openProfileModal(target.dataset.id);
        break;
      case "profile-new":
        openProfileModal("");
        break;
      case "profile-select":
        await selectProfile(target.dataset.id);
        break;
      case "profile-delete":
        await deleteProfile(target.dataset.id);
        break;
      case "profile-detect":
        await detectSteamIntoForm();
        break;
      case "profile-save":
        await saveProfileFromModal();
        break;
      case "refresh-slots":
        S.slots = null;
        if (S.tab !== "overview") switchTab("overview");
        else render();
        ensureSlots(true);
        break;
      case "close-save": {
        const ok = await confirmDialog({
          title: "Закрыть сейв?",
          text: "Несохранённые изменения в памяти редактора будут потеряны. Файл на диске не изменится.",
          confirmLabel: "Закрыть без сохранения",
          danger: true,
        });
        if (!ok) break;
        try {
          await invoke("close_save");
        } catch (_) {}
        skillDirty.clear();
        applyView(null);
        S.tab = "overview";
        render();
        break;
      }
      case "save":
        await doSave();
        break;
      case "save-as":
        await doSaveAs();
        break;
      case "install-slot":
        await installToSlot();
        break;
      case "edit-item":
        await openItemEditor(target.dataset.uid);
        break;
      case "apply-item":
        try {
          await applyItemEdits(target.dataset.uid);
        } catch (err) {
          handleError(err);
        }
        break;
      case "duplicate-item":
        await duplicateItem(target.dataset.uid);
        break;
      case "ask-delete-item":
        await deleteItemConfirmed(target.dataset.uid);
        break;
      case "toggle-dl1-picker": {
        const body = $("#dl1-picker-body");
        if (body) {
          body.classList.toggle("hidden");
          if (!body.classList.contains("hidden")) {
            const q = $("#dl1-cat-q");
            if (q) q.focus();
          }
        }
        break;
      }
      case "choose-dl1-item": {
        const nameInput = $('.modal input[data-edit-key="name"]');
        const idInput = $('.modal input[data-edit-key="id"]');
        const nm = target.dataset.name || "";
        const idv = target.dataset.id || "";
        if (nameInput) nameInput.value = nm;
        if (idInput) idInput.value = idv;
        const sel = $("#dl1-pick-selected");
        if (sel) {
          sel.textContent =
            invLang() === "en" ? `Selected: ${nm} · ID ${idv} (press Apply to save)` : `Выбран: ${nm} · ID ${idv} (нажмите «Применить» для записи)`;
        }
        const body = $("#dl1-picker-body");
        if (body) body.classList.add("hidden");
        break;
      }
      case "socket-add": {
        if (readOnly()) break;
        const vals = currentSocketValues();
        if (vals.length >= 6) {
          toast(invLang() === "en" ? "Maximum 6 upgrade slots" : "Максимум 6 слотов улучшений", "warn", 2000);
          break;
        }
        vals.push("None");
        setSocketValues(vals);
        break;
      }
      case "socket-remove": {
        if (readOnly()) break;
        const idx = Number(target.dataset.index);
        const vals = currentSocketValues();
        if (Number.isInteger(idx) && idx >= 0 && idx < vals.length) {
          vals.splice(idx, 1);
          setSocketValues(vals);
        }
        break;
      }
      case "close-modal":
        closeModal();
        break;
      case "confirm-yes":
        resolveConfirm(true);
        break;
      case "confirm-no":
        resolveConfirm(false);
        break;
      case "inv-reset":
        S.inv = { q: "", group: "all", cat: "all", section: "all", lang: S.inv.lang || "ru" };
        render();
        break;
      case "inv-section":
        S.inv.section = target.dataset.section || "all";
        render();
        break;
      case "inv-lang": {
        const lang = target.dataset.lang === "en" ? "en" : "ru";
        setInvLang(lang);
        render();
        break;
      }
      case "cos-toggle":
        await toggleCosmetic(target.dataset.uid);
        break;
      case "cos-unlock-all":
        await unlockAllCosmetics(target.dataset.kind);
        break;
      case "swap-slots":
        await swapSlots();
        break;
      case "apply-skills":
        await applySkills();
        break;
      case "skill-branch":
        S.skillBranch = target.dataset.branch || "power";
        render();
        break;
      case "skill-toggle": {
        const uid = target.dataset.uid;
        const input = Array.from(document.querySelectorAll("input[data-skill-uid]")).find((el) => el.dataset.skillUid === uid);
        if (!input) break;
        const cur = Number(input.value.trim());
        input.value = cur > 0 ? "0" : "1";
        collectSkillInput(input);
        break;
      }
      case "save-preset":
        await savePreset(false);
        break;
      case "export-preset":
        await savePreset(true);
        break;
      case "import-preset":
        await importPreset();
        break;
      case "apply-preset":
        await applyPreset(target.dataset.path);
        break;
      case "delete-preset":
        await deletePreset(target.dataset.path);
        break;
      case "refresh-presets":
        await loadPresets();
        render();
        break;
      case "il-select-visible": {
        ilVisibleItems().forEach((i) => S.il.selected.add(i.uid));
        const list = $("#il-items");
        if (list) {
          list.innerHTML = ilItemsHtml();
        }
        updateSelChip();
        updatePreview();
        break;
      }
      case "il-select-none":
        S.il.selected.clear();
        {
          const list = $("#il-items");
          if (list) list.innerHTML = ilItemsHtml();
        }
        updateSelChip();
        updatePreview();
        break;
      case "il-copy":
        await copyPreview();
        break;
      case "il-export":
        await exportItemList();
        break;
      case "create-backup":
        await createBackup(($("#backup-note") || {}).value || "");
        break;
      case "create-backup-quick": {
        closeModal();
        await createBackup("ручной бэкап");
        break;
      }
      case "refresh-backups":
        await loadBackups();
        render();
        break;
      case "restore-backup":
        await restoreBackup(target.dataset.path);
        break;
      case "delete-backup":
        await deleteBackup(target.dataset.path);
        break;
      case "export-backup":
        await exportBackup(target.dataset.path);
        break;
      case "pick-game-exe":
        try {
          const p = await invoke("pick_file", { kind: "exe" });
          if (p) {
            const merged = { ...S.settings, game_path: p };
            const s = await invoke("update_settings", { settings: merged });
            S.settings = s;
            await reloadBoot();
            S.slots = null;
            S.coverCandidates = await invoke("cover_candidates_list").catch(() => []);
            await loadCover();
            ensureSlots(true);
            toast("Папка игры обновлена", "ok", 2200);
            render();
          }
        } catch (err) {
          handleError(err);
        }
        break;
      case "pick-backup-dir":
        try {
          const p = await invoke("pick_folder");
          if (p) {
            const s = await invoke("update_settings", { settings: { ...S.settings, backup_dir: p } });
            S.settings = s;
            await reloadBoot();
            toast("Папка бэкапов обновлена", "ok", 2200);
            render();
          }
        } catch (err) {
          handleError(err);
        }
        break;
      case "pick-cover":
        try {
          const p = await invoke("pick_file", { kind: "image" });
          if (p) {
            const s = await invoke("update_settings", { settings: { ...S.settings, cover_path: p, use_cover: true } });
            S.settings = s;
            await reloadBoot();
            await loadCover();
            toast("Фон обновлён", "ok", 2200);
            render();
          }
        } catch (err) {
          handleError(err);
        }
        break;
      case "clear-setting": {
        const key = target.dataset.key;
        try {
          const s = await invoke("update_settings", { settings: { ...S.settings, [key]: null } });
          S.settings = s;
          await reloadBoot();
          if (key === "game_path") {
            S.slots = null;
            S.coverCandidates = await invoke("cover_candidates_list").catch(() => []);
            await loadCover();
            ensureSlots(true);
          }
          if (key === "cover_path") await loadCover();
          toast("Сброшено", "ok", 1800);
          render();
        } catch (err) {
          handleError(err);
        }
        break;
      }
      case "preview-cover":
        await loadCover();
        toast("Фон обновлён", "ok", 1800);
        break;
      default:
        break;
    }
  }

  function onInput(e) {
    const t = e.target;
    if (t.id === "inv-q") {
      S.inv.q = t.value;
      refreshInvList();
    } else if (t.id === "il-q") {
      S.il.q = t.value;
      const list = $("#il-items");
      if (list) list.innerHTML = ilItemsHtml();
    } else if (t.id === "dl1-cat-q") {
      S.dl1Pick.q = t.value;
      const list = $("#dl1-cat-list");
      if (list) list.innerHTML = dl1CatalogListHtml();
    } else if (t.hasAttribute && t.hasAttribute("data-edit-key")) {
      evaluateLimits();
    } else if (t.hasAttribute && t.hasAttribute("data-skill-uid")) {
      collectSkillInput(t);
    }
  }

  function onChange(e) {
    const t = e.target;
    if (t.id === "inv-group") {
      S.inv.group = t.value;
      refreshInvList();
    } else if (t.id === "inv-cat") {
      S.inv.cat = t.value;
      refreshInvList();
    } else if (t.id === "il-cat") {
      S.il.cat = t.value;
      const list = $("#il-items");
      if (list) list.innerHTML = ilItemsHtml();
    } else if (t.hasAttribute && t.hasAttribute("data-skill-count")) {
      dl1SetBranchCount(t.dataset.skillCount, t.value);
    } else if (t.hasAttribute && t.hasAttribute("data-legend-level")) {
      dl1SetLegendLevel(t.value);
    } else if (t.hasAttribute && t.hasAttribute("data-il-item")) {
      const uid = t.dataset.ilItem;
      if (t.checked) S.il.selected.add(uid);
      else S.il.selected.delete(uid);
      updateSelChip();
      updatePreview();
    } else if (t.hasAttribute && t.hasAttribute("data-il-field")) {
      const f = t.dataset.ilField;
      if (t.checked) S.il.fields.add(f);
      else S.il.fields.delete(f);
      updatePreview();
    } else if (t.name === "il-lang") {
      onIlLanguageChange(t.value);
    } else if (t.name === "il-format") {
      onIlFormatChange(t.value);
    } else if (t.id === "dl1-cat-cat") {
      S.dl1Pick.cat = t.value;
      const list = $("#dl1-cat-list");
      if (list) list.innerHTML = dl1CatalogListHtml();
    } else if (t.hasAttribute && t.hasAttribute("data-socket-select")) {
      const vals = currentSocketValues();
      const hidden = $('.modal input[data-edit-key="upgradeSockets"]');
      if (hidden) hidden.value = vals.join(",");
      const cnt = $(".modal [data-socket-count]");
      if (cnt) cnt.textContent = `${vals.length} / 6`;
    } else if (t.hasAttribute && t.hasAttribute("data-setting")) {
      saveSettingFromControl(t);
    } else if (t.hasAttribute && t.hasAttribute("data-skill-uid")) {
      collectSkillInput(t);
    }
  }

  function onKeydown(e) {
    if (e.key === "Escape") {
      if (S.confirmResolve) resolveConfirm(false);
      else if (S.modal) closeModal();
    }
    if (e.key === "Enter" && e.ctrlKey) {
      // Ctrl+Enter в карточке предмета — применить
      if (S.modal && S.modal.type === "item") {
        const btn = $('[data-action="apply-item"]');
        if (btn && !btn.disabled) btn.click();
      }
    }
    if (e.key === "Enter" && e.target && e.target.matches && e.target.matches("input[data-legend-level], input[data-skill-count]")) {
      e.preventDefault();
      e.target.blur();
    }
  }

  // ---------------------------------------------------------------------
  // Header buttons
  // ---------------------------------------------------------------------

  document.addEventListener("click", onClick);
  document.addEventListener("input", onInput);
  document.addEventListener("change", onChange);
  document.addEventListener("keydown", onKeydown);
  document.addEventListener("focusin", (e) => {
    const t = e.target;
    if (t && t.matches && t.matches("input[data-skill-uid]")) t.select();
  });

  window.addEventListener("DOMContentLoaded", () => {
    try {
      const savedLang = window.localStorage.getItem("dlfamily_inv_lang");
      if (savedLang === "en" || savedLang === "ru") S.inv.lang = savedLang;
    } catch (_) {}
    const openBtn = $("#btn-open");
    const saveBtn = $("#btn-save");
    const saveAsBtn = $("#btn-save-as");
    const profileBtn = $("#btn-profile");
    if (profileBtn) profileBtn.addEventListener("click", () => openProfileModal(""));
    if (openBtn) openBtn.addEventListener("click", openSaveDialog);
    if (saveBtn) saveBtn.addEventListener("click", doSave);
    if (saveAsBtn) saveAsBtn.addEventListener("click", doSaveAs);
    boot();
  });
})();
