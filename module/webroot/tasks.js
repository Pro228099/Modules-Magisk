(function () {
  'use strict';

  var I18N = {
    ru: {
      summary: 'Память приложений',
      refresh: 'Обновить',
      copyList: 'Копировать список',
      copiedList: 'Скопировано приложений: {n}',
      colPss: 'PSS',
      colProcs: 'Процессы',
      colState: 'Статус',
      colApp: 'Приложение',
      colPkg: 'Пакет',
      listTitle: 'Modules Magisk — задачи',
      listUpdated: 'Обновлено: {time}',
      listFilter: 'Фильтр: {filter}',
      listApps: 'Приложений: {n} · {mem}',
      listTotal: 'ИТОГО\t{mem}\t{n}',
      refreshHint: 'Список обновляется только по кнопке — без фонового опроса.',
      modeProcesses: 'Процессы',
      modeAutostart: 'Автозапуск',
      autostartSummary: 'Приложений с автозапуском: {n}',
      autostartBadge: 'автозапуск',
      autostartEmpty: 'Приложения с автозапуском не найдены',
      copyAutostartTitle: 'Modules Magisk — автозапуск',
      autostartBoot: 'boot',
      autostartJob: 'job',
      autostartAlarm: 'alarm',
      autostartPersistent: 'persistent',
      autostartAllowlist: 'allowlist',
      allowlistStill: 'Allowlist не снят — используйте «Выключить»',
      fullDisable: 'Выключить',
      confirmFull: 'Полностью выключить {app}? Приложение будет отключено через pm disable-user; лаунчер/поиск могут потерять функции. Включить обратно можно кнопкой «Включить».',
      fullDisabledMsg: 'Приложение выключено',
      colBoot: 'boot',
      colJob: 'job',
      colAlarm: 'alarm',
      colPersistent: 'persistent',
      colAllowlist: 'allowlist',
      colDisabled: 'отключён',
      disableAuto: 'Отключить',
      enableAuto: 'Включить',
      disabledBadge: 'отключён',
      confirmDisable: 'Отключить автозапуск {app}? Будут заблокированы фоновые jobs/alarms и boot-receivers; приложение может работать иначе.',
      confirmEnable: 'Включить автозапуск {app} обратно?',
      disabledMsg: 'Автозапуск отключён',
      enabledMsg: 'Автозапуск включён',
      updated: 'Обновлено: {time}',
      searchPlaceholder: 'поиск по имени или пакету',
      sortMem: 'По памяти',
      sortName: 'По имени',
      filterAll: 'Все',
      filterUser: 'Пользовательские',
      filterSystem: 'Системные',
      back: 'Назад',
      pss: 'PSS',
      rss: 'RSS',
      adj: 'oom_adj',
      uptime: 'Время работы',
      processes: 'Процессы',
      state: 'Статус',
      open: 'Открыть',
      appInfo: 'Настройки приложения',
      forceStop: 'Остановить',
      copyPkg: 'Копировать пакет',
      kill: 'Убить',
      protectedHint: 'Критический системный пакет: действия заблокированы.',
      protectedBadge: 'защищено',
      procCount: '{n} проц.',
      total: 'Приложений: {n} · {mem}',
      loading: 'Сканирую процессы…',
      empty: 'Ничего не найдено',
      noBridge: 'Нет root-моста',
      error: 'Ошибка: {e}',
      confirmForce: 'Остановить {app}? Приложение будет закрыто.',
      confirmKill: 'Убить процесс {proc} (PID {pid})?',
      forced: 'Приложение остановлено',
      killed: 'Процесс убит',
      copied: 'Пакет скопирован',
      opened: 'Открываю…',
      appInfoOpened: 'Открываю настройки…',
      stateForeground: 'Активно',
      stateService: 'Сервис',
      stateBackground: 'Фон',
      stateCached: 'Кэш',
      stateSystem: 'Система',
      stateUnknown: '—',
      metricPss: 'PSS',
      metricRss: 'RSS',
      killHint: 'Системный процесс — убить нельзя',
      noProcesses: 'Процессы не найдены',
      unitDay: 'д',
      unitHour: 'ч',
      unitMin: 'м'
    },
    en: {
      summary: 'App memory',
      refresh: 'Refresh',
      copyList: 'Copy list',
      copiedList: 'Copied apps: {n}',
      colPss: 'PSS',
      colProcs: 'Processes',
      colState: 'State',
      colApp: 'App',
      colPkg: 'Package',
      listTitle: 'Modules Magisk — tasks',
      listUpdated: 'Updated: {time}',
      listFilter: 'Filter: {filter}',
      listApps: 'Apps: {n} · {mem}',
      listTotal: 'TOTAL\t{mem}\t{n}',
      refreshHint: 'The list refreshes only on demand — no background polling.',
      modeProcesses: 'Processes',
      modeAutostart: 'Autostart',
      autostartSummary: 'Autostart apps: {n}',
      autostartBadge: 'autostart',
      autostartEmpty: 'No autostart apps found',
      copyAutostartTitle: 'Modules Magisk — autostart',
      autostartBoot: 'boot',
      autostartJob: 'job',
      autostartAlarm: 'alarm',
      autostartPersistent: 'persistent',
      autostartAllowlist: 'allowlist',
      fullDisable: 'Disable app',
      confirmFull: 'Fully disable {app}? It will be disabled with pm disable-user; launcher/search features may stop working. Restore with Enable.',
      fullDisabledMsg: 'App disabled',
      colBoot: 'boot',
      colJob: 'job',
      colAlarm: 'alarm',
      colPersistent: 'persistent',
      colAllowlist: 'allowlist',
      colDisabled: 'disabled',
      disableAuto: 'Disable',
      enableAuto: 'Enable',
      disabledBadge: 'disabled',
      confirmDisable: 'Disable autostart for {app}? Background jobs/alarms and boot receivers will be blocked; the app may behave differently.',
      confirmEnable: 'Enable autostart for {app} again?',
      disabledMsg: 'Autostart disabled',
      enabledMsg: 'Autostart enabled',
      updated: 'Updated: {time}',
      searchPlaceholder: 'search by name or package',
      sortMem: 'By memory',
      sortName: 'By name',
      filterAll: 'All',
      filterUser: 'User apps',
      filterSystem: 'System',
      back: 'Back',
      pss: 'PSS',
      rss: 'RSS',
      adj: 'oom_adj',
      uptime: 'Uptime',
      processes: 'Processes',
      state: 'State',
      open: 'Open',
      appInfo: 'App info',
      forceStop: 'Stop',
      copyPkg: 'Copy package',
      kill: 'Kill',
      protectedHint: 'Critical system package: actions are disabled.',
      protectedBadge: 'protected',
      procCount: '{n} proc.',
      total: 'Apps: {n} · {mem}',
      loading: 'Scanning processes…',
      empty: 'Nothing found',
      noBridge: 'No root bridge',
      error: 'Error: {e}',
      confirmForce: 'Stop {app}? The app will be closed.',
      confirmKill: 'Kill process {proc} (PID {pid})?',
      forced: 'App stopped',
      killed: 'Process killed',
      copied: 'Package copied',
      opened: 'Opening…',
      appInfoOpened: 'Opening app info…',
      stateForeground: 'Foreground',
      stateService: 'Service',
      stateBackground: 'Background',
      stateCached: 'Cached',
      stateSystem: 'System',
      stateUnknown: '—',
      metricPss: 'PSS',
      metricRss: 'RSS',
      killHint: 'System process cannot be killed',
      noProcesses: 'No processes found',
      unitDay: 'd',
      unitHour: 'h',
      unitMin: 'm'
    }
  };

  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined' && module.exports) {
      module.exports = {
        parseAutostart: parseAutostart
      };
    }
    return;
  }

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    apps: [],
    procs: {},
    details: null,
    activePkg: '',
    mode: 'processes',
    metric: 'pss',
    requestId: 0,
    iconsVersion: '1',
    filter: 'user',
    query: '',
    sort: 'mem',
    busy: false,
    loaded: false,
    updated: null,
    searchTimer: null,
    inited: false
  };

  function t(key, params) {
    var table = I18N[state.lang] || I18N.ru;
    var value = table[key] != null ? table[key] : (I18N.ru[key] != null ? I18N.ru[key] : key);
    if (params) {
      Object.keys(params).forEach(function (name) {
        value = value.replace(new RegExp('\\{' + name + '\\}', 'g'), params[name]);
      });
    }
    return value;
  }

  function $(id) { return document.getElementById(id); }

  function esc(value) {
    return String(value == null ? '' : value).replace(/[&<>"']/g, function (ch) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch];
    });
  }

  function applyI18n() {
    var root = $('panel-tasks');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-t]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-t'));
    });
    Array.prototype.forEach.call(root.querySelectorAll('[data-ph-t]'), function (el) {
      el.setAttribute('placeholder', t(el.getAttribute('data-ph-t')));
    });
  }

  function fmtMem(kb) {
    var n = Number(kb);
    if (!isFinite(n) || n <= 0) return '—';
    if (n >= 1024 * 1024) return (n / 1024 / 1024).toFixed(2) + ' GB';
    if (n >= 1024) return (n / 1024).toFixed(1) + ' MB';
    return Math.round(n) + ' KB';
  }

  function fmtUptime(sec) {
    var s = Number(sec);
    if (!isFinite(s) || s < 0) return '—';
    if (s < 60) return '<1' + t('unitMin');
    var d = Math.floor(s / 86400);
    var h = Math.floor((s % 86400) / 3600);
    var m = Math.floor((s % 3600) / 60);
    if (d > 0) return d + t('unitDay') + ' ' + h + t('unitHour');
    if (h > 0) return h + t('unitHour') + ' ' + m + t('unitMin');
    return m + t('unitMin');
  }

  function stateLabel(value) {
    switch (value) {
      case 'foreground': return t('stateForeground');
      case 'service': return t('stateService');
      case 'background': return t('stateBackground');
      case 'cached': return t('stateCached');
      case 'system': return t('stateSystem');
      default: return t('stateUnknown');
    }
  }

  function stateClass(value) {
    if (value === 'foreground') return 'on';
    if (value === 'service') return 'warn';
    return 'off';
  }

  function parseList(out) {
    var apps = [];
    var procs = {};
    String(out).split(/\r?\n/).forEach(function (line) {
      if (line.indexOf('A|') === 0) {
        var p = line.split('|');
        if (p.length < 9) return;
        apps.push({
          pkg: p[1],
          pss: Number(p[2]) || 0,
          count: Number(p[3]) || 0,
          user: p[4] === '1',
          state: p[5],
          protected: p[6] === '1',
          pid: p[7],
          metric: p[8]
        });
      } else if (line.indexOf('Q|') === 0) {
        var q = line.split('|');
        if (q.length < 10) return;
        var pkg = q[1];
        (procs[pkg] = procs[pkg] || []).push({
          pid: q[2],
          name: q[3],
          pss: Number(q[4]) || 0,
          rss: q[5],
          adj: q[6],
          uptime: q[7],
          state: q[8],
          uid: q[9]
        });
      }
    });
    return { apps: apps, procs: procs };
  }

  function parseAutostart(out) {
    var apps = [];
    String(out).split(/\r?\n/).forEach(function (line) {
      if (line.indexOf('P|') !== 0) return;
      var p = line.split('|');
      if (p.length < 2 || !p[1]) return;
      apps.push({
        pkg: p[1],
        boot: p[2] === '1',
        job: p[3] === '1',
        alarm: p[4] === '1',
        disabled: p[5] === '1',
        persistent: p[6] === '1',
        allowlist: p[7] === '1',
        protected: p[8] === '1'
      });
    });
    return apps;
  }

  var CACHE_PREFIX = 'modules_magisk_tasks_v3_';
  var CACHE_TTL = 60 * 60 * 1000;

  function readCache(mode) {
    try {
      var raw = localStorage.getItem(CACHE_PREFIX + mode);
      if (!raw) return null;
      var data = JSON.parse(raw);
      if (!data || !data.ts || !Array.isArray(data.apps)) return null;
      if (Date.now() - data.ts > CACHE_TTL) return null;
      return data;
    } catch (e) { return null; }
  }

  function writeCache(mode, apps, metric, procs) {
    try {
      localStorage.setItem(CACHE_PREFIX + mode, JSON.stringify({
        ts: Date.now(), apps: apps, metric: metric || '', procs: procs || {}
      }));
    } catch (e) { /* ignore */ }
  }

  function parseDetails(out) {
    var app = null;
    var procs = [];
    String(out).split(/\r?\n/).forEach(function (line) {
      if (line.indexOf('A|') === 0) {
        var a = line.split('|');
        if (a.length < 8) return;
        app = {
          pkg: a[1],
          pss: Number(a[2]) || 0,
          count: Number(a[3]) || 0,
          user: a[4] === '1',
          state: a[5],
          protected: a[6] === '1',
          pid: a[7]
        };
      } else if (line.indexOf('P|') === 0) {
        var p = line.split('|');
        if (p.length < 9) return;
        procs.push({
          pid: p[1],
          name: p[2],
          pss: Number(p[3]) || 0,
          rss: p[4],
          adj: p[5],
          uptime: p[6],
          state: p[7],
          uid: p[8]
        });
      }
    });
    return { app: app, procs: procs };
  }

  function filteredApps() {
    var q = state.query.trim().toLowerCase();
    var list = state.apps.filter(function (app) {
      if (state.filter === 'user' && !app.user) return false;
      if (state.filter === 'system' && app.user) return false;
      if (q && app.pkg.toLowerCase().indexOf(q) < 0 && MM.prettyName(app.pkg).toLowerCase().indexOf(q) < 0) return false;
      return true;
    });
    list.sort(function (a, b) {
      if (state.sort === 'name') return MM.prettyName(a.pkg).localeCompare(MM.prettyName(b.pkg));
      return b.pss - a.pss || MM.prettyName(a.pkg).localeCompare(MM.prettyName(b.pkg));
    });
    return list;
  }

  function filteredAutostart() {
    var q = state.query.trim().toLowerCase();
    return state.apps.filter(function (app) {
      if (!q) return true;
      return app.pkg.toLowerCase().indexOf(q) >= 0 ||
        MM.prettyName(app.pkg).toLowerCase().indexOf(q) >= 0;
    }).sort(function (a, b) {
      return MM.prettyName(a.pkg).localeCompare(MM.prettyName(b.pkg));
    });
  }

  function setBusy(value) {
    state.busy = value;
    MM.setDisabled(['t-refresh', 't-copy-list'], value);
  }

  function renderList() {
    if (state.mode === 'autostart') { renderAutostart(); return; }
    var list = $('t-list');
    if (!list) return;
    list.innerHTML = '';
    var apps = filteredApps();
    var metric = state.metric || (state.apps.length ? state.apps[0].metric : 'pss');
    var total = 0;
    apps.forEach(function (app) { total += app.pss; });
    $('t-summary').textContent = t('total', {
      n: apps.length,
      mem: fmtMem(total) + ' ' + (metric === 'rss' ? t('metricRss') : t('metricPss'))
    });
    $('t-updated').textContent = state.updated
      ? t('updated', { time: state.updated.toLocaleTimeString() })
      : '—';
    var empty = $('t-empty');
    empty.hidden = apps.length > 0;
    empty.textContent = state.loaded ? t('empty') : t('refreshHint');
    var frag = document.createDocumentFragment();
    apps.forEach(function (app) {
      var li = document.createElement('li');
      li.className = 't-row' + (app.protected ? ' protected' : '');
      li.setAttribute('data-pkg', app.pkg);
      li.innerHTML =
        MM.avatarHtml(app.pkg, state.iconsVersion) +
        '<div class="t-row-main">' +
          '<strong>' + esc(MM.prettyName(app.pkg)) + '</strong>' +
          '<span class="t-sub">' + esc(app.pkg) + (app.pid ? ' · PID ' + esc(app.pid) : '') + '</span>' +
        '</div>' +
        '<div class="t-row-meta">' +
          '<span class="t-mem">' + esc(fmtMem(app.pss)) + '</span>' +
          '<span class="pill ' + stateClass(app.state) + '">' + esc(stateLabel(app.state)) + '</span>' +
          '<span class="t-count">' + esc(t('procCount', { n: app.count })) + '</span>' +
          (app.protected ? '<span class="t-lock">' + esc(t('protectedBadge')) + '</span>' : '') +
        '</div>';
      frag.appendChild(li);
    });
    list.appendChild(frag);
  }

  function renderAutostart() {
    var list = $('t-list');
    if (!list) return;
    list.innerHTML = '';
    var apps = filteredAutostart();
    $('t-summary').textContent = t('autostartSummary', { n: apps.length });
    $('t-updated').textContent = state.updated
      ? t('updated', { time: state.updated.toLocaleTimeString() })
      : '—';
    var empty = $('t-empty');
    empty.hidden = apps.length > 0;
    empty.textContent = state.loaded ? t('autostartEmpty') : t('loading');
    var frag = document.createDocumentFragment();
    apps.forEach(function (app) {
      var li = document.createElement('li');
      li.className = 't-row no-click';
      var badges = [];
      if (app.boot) badges.push(t('autostartBoot'));
      if (app.job) badges.push(t('autostartJob'));
      if (app.alarm) badges.push(t('autostartAlarm'));
      if (app.persistent) badges.push(t('autostartPersistent'));
      if (app.allowlist) badges.push(t('autostartAllowlist'));
      if (!badges.length) badges.push(t('autostartBadge'));
      var badgeHtml = badges.map(function (badge) {
        return '<span class="pill warn">' + esc(badge) + '</span>';
      }).join(' ');
      var disabledBadge = app.disabled
        ? '<span class="pill off">' + esc(t('disabledBadge')) + '</span>'
        : '';
      var action;
      if (app.protected) {
        action = '<span class="pill warn" title="' + esc(t('protectedHint')) + '">' + esc(t('protectedBadge')) + '</span>';
        if (app.disabled) {
          action += '<button type="button" class="btn small primary" data-pkg="' + esc(app.pkg) + '" data-act="enable">' + esc(t('enableAuto')) + '</button>';
        }
      } else if (app.disabled) {
        action = '<button type="button" class="btn small primary" data-pkg="' + esc(app.pkg) + '" data-act="enable">' + esc(t('enableAuto')) + '</button>';
      } else {
        action = '<button type="button" class="btn small danger" data-pkg="' + esc(app.pkg) + '" data-act="disable">' + esc(t('disableAuto')) + '</button>' +
          '<button type="button" class="btn small danger" data-pkg="' + esc(app.pkg) + '" data-act="full">' + esc(t('fullDisable')) + '</button>';
      }
      li.innerHTML =
        MM.avatarHtml(app.pkg, state.iconsVersion) +
        '<div class="t-row-main">' +
          '<strong>' + esc(MM.prettyName(app.pkg)) + '</strong>' +
          '<span class="t-sub">' + esc(app.pkg) + '</span>' +
        '</div>' +
        '<div class="t-row-meta">' + disabledBadge + badgeHtml + action + '</div>';
      frag.appendChild(li);
    });
    list.appendChild(frag);
  }

  function loadList() {
    var mode = state.mode;
    state.iconsVersion = String(Date.now());
    if (!state.bridge) {
      $('t-summary').textContent = t('noBridge');
      renderList();
      return Promise.resolve();
    }
    var cached = readCache(mode);
    if (cached) {
      state.apps = cached.apps;
      state.procs = cached.procs || {};
      state.metric = cached.metric || 'pss';
      state.loaded = true;
      state.updated = new Date(cached.ts);
      renderList();
    }
    if (state.busy) return Promise.resolve();
    var requestId = ++state.requestId;
    setBusy(true);
    if (!cached) {
      $('t-summary').textContent = t('loading');
      $('t-empty').hidden = true;
      $('t-list').innerHTML = '';
    }
    var cmd = mode === 'autostart' ? 'autostart' : 'list';
    return MM.run("sh '" + state.modDir + "/bin/taskctl' " + cmd + " 2>&1", 60000).then(function (out) {
      if (requestId !== state.requestId) return;
      var parsed = mode === 'autostart'
        ? { apps: parseAutostart(out), procs: {} }
        : parseList(out);
      state.apps = parsed.apps;
      state.procs = parsed.procs || {};
      state.metric = mode === 'autostart' ? '' : (parsed.apps.length ? parsed.apps[0].metric : 'pss');
      state.loaded = true;
      state.updated = new Date();
      writeCache(mode, state.apps, state.metric, state.procs);
      setBusy(false);
      renderList();
    }).catch(function (err) {
      if (requestId !== state.requestId) return;
      setBusy(false);
      if (cached) {
        MM.toast(t('error', { e: err.message || String(err) }), 'err');
        return;
      }
      state.apps = [];
      state.procs = {};
      var msg = t('error', { e: err.message || String(err) });
      $('t-summary').textContent = msg;
      $('t-empty').hidden = false;
      $('t-empty').textContent = msg;
    });
  }

  function renderDetails() {
    var details = state.details;
    if (!details || !details.app) return;
    var app = details.app;
    var avatar = $('t-app-avatar');
    if (avatar) {
      avatar.innerHTML = MM.avatarInner(app.pkg, state.iconsVersion);
      avatar.style.background = MM.avatarColor(app.pkg);
    }
    $('t-app-name').textContent = MM.prettyName(app.pkg);
    $('t-app-pkg').textContent = app.pkg + (app.pid ? ' · PID ' + app.pid : '');
    $('t-app-pss').textContent = fmtMem(app.pss);
    $('t-app-procs').textContent = String(app.count);
    $('t-app-state').textContent = stateLabel(app.state);
    $('t-force').disabled = app.protected;
    $('t-protected-hint').hidden = !app.protected;
    var ul = $('t-procs');
    ul.innerHTML = '';
    if (!details.procs.length) {
      var empty = document.createElement('li');
      empty.className = 't-proc';
      empty.textContent = t('noProcesses');
      ul.appendChild(empty);
      return;
    }
    var procFrag = document.createDocumentFragment();
    details.procs.forEach(function (proc) {
      var canKill = Number(proc.uid) >= 10000 && !app.protected;
      var li = document.createElement('li');
      li.className = 't-proc';
      li.innerHTML =
        '<div class="t-proc-main">' +
          '<strong>' + esc(proc.name) + '</strong>' +
          '<span>PID ' + esc(proc.pid) + '</span>' +
        '</div>' +
        '<div class="t-proc-meta">' +
          '<span>' + esc(t('pss')) + ' ' + esc(fmtMem(proc.pss)) + '</span>' +
          '<span>' + esc(t('rss')) + ' ' + esc(fmtMem(proc.rss)) + '</span>' +
          '<span>' + esc(t('adj')) + ' ' + esc(proc.adj || '—') + '</span>' +
          '<span>' + esc(t('uptime')) + ' ' + esc(fmtUptime(proc.uptime)) + '</span>' +
          '<span class="pill ' + stateClass(proc.state) + '">' + esc(stateLabel(proc.state)) + '</span>' +
          '<button type="button" class="btn small danger t-kill" data-pid="' + esc(proc.pid) + '"' +
            (canKill ? '' : ' disabled title="' + esc(t('killHint')) + '"') + '>' +
            esc(t('kill')) +
          '</button>' +
        '</div>';
      procFrag.appendChild(li);
    });
    ul.appendChild(procFrag);
  }

  function showDetails(pkg) {
    if (!state.bridge) return Promise.resolve();
    var app = null;
    state.apps.forEach(function (item) { if (item.pkg === pkg) app = item; });
    var procs = state.procs[pkg];
    if (app && procs) {
      state.details = {
        app: {
          pkg: app.pkg,
          pss: app.pss,
          count: app.count,
          user: app.user,
          state: app.state,
          protected: app.protected,
          pid: app.pid
        },
        procs: procs
      };
      state.activePkg = pkg;
      $('t-main').hidden = true;
      $('t-details').hidden = false;
      renderDetails();
      return Promise.resolve();
    }
    if (state.busy) return Promise.resolve();
    setBusy(true);
    return MM.run("sh '" + state.modDir + "/bin/taskctl' details " + MM.shQuote(pkg) + " 2>&1", 60000).then(function (out) {
      state.details = parseDetails(out);
      if (state.details && state.details.app) {
        state.procs[pkg] = state.details.procs;
      }
      state.activePkg = pkg;
      setBusy(false);
      $('t-main').hidden = true;
      $('t-details').hidden = false;
      renderDetails();
    }).catch(function (err) {
      setBusy(false);
      MM.toast(err.message || String(err), 'err');
    });
  }

  function hideDetails() {
    state.details = null;
    state.activePkg = '';
    $('t-details').hidden = true;
    $('t-main').hidden = false;
    renderList();
  }

  function runCtl(args) {
    return MM.run("sh '" + state.modDir + "/bin/taskctl' " + args + " 2>&1");
  }

  function action(args, okKey) {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return Promise.resolve(); }
    return runCtl(args).then(function () {
      MM.toast(t(okKey));
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    });
  }

  function filterName() {
    switch (state.filter) {
      case 'user': return t('filterUser');
      case 'system': return t('filterSystem');
      default: return t('filterAll');
    }
  }

  function copyList() {
    if (state.mode === 'autostart') { copyAutostart(); return; }
    var apps = filteredApps();
    if (!apps.length) { MM.toast(t('empty')); return; }
    var metric = state.metric || (state.apps.length ? state.apps[0].metric : 'pss');
    var total = 0;
    apps.forEach(function (app) { total += app.pss; });
    var mem = fmtMem(total) + ' ' + (metric === 'rss' ? t('metricRss') : t('metricPss'));
    var lines = [];
    lines.push(t('listTitle'));
    lines.push(t('listUpdated', { time: state.updated ? state.updated.toLocaleString() : '—' }));
    lines.push(t('listFilter', { filter: filterName() }));
    lines.push(t('listApps', { n: apps.length, mem: mem }));
    lines.push('');
    lines.push([t('colPss'), t('colProcs'), t('colState'), t('colApp'), t('colPkg')].join('\t'));
    apps.forEach(function (app) {
      lines.push([fmtMem(app.pss), String(app.count), stateLabel(app.state), MM.prettyName(app.pkg), app.pkg].join('\t'));
    });
    lines.push('');
    lines.push(t('listTotal', { mem: mem, n: apps.length }));
    MM.copyText(lines.join('\n')).then(function () {
      MM.toast(t('copiedList', { n: apps.length }));
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    });
  }

  function copyAutostart() {
    var apps = filteredAutostart();
    if (!apps.length) { MM.toast(t('autostartEmpty')); return; }
    var lines = [];
    lines.push(t('copyAutostartTitle'));
    lines.push(t('listUpdated', { time: state.updated ? state.updated.toLocaleString() : '—' }));
    lines.push(t('autostartSummary', { n: apps.length }));
    lines.push('');
    lines.push([
      t('colApp'), t('colPkg'), t('colBoot'), t('colJob'), t('colAlarm'),
      t('colDisabled'), t('colPersistent'), t('colAllowlist')
    ].join('\t'));
    apps.forEach(function (app) {
      lines.push([
        MM.prettyName(app.pkg), app.pkg,
        app.boot ? '1' : '0', app.job ? '1' : '0', app.alarm ? '1' : '0',
        app.disabled ? '1' : '0', app.persistent ? '1' : '0', app.allowlist ? '1' : '0'
      ].join('\t'));
    });
    lines.push('');
    lines.push(t('autostartSummary', { n: apps.length }));
    MM.copyText(lines.join('\n')).then(function () {
      MM.toast(t('copiedList', { n: apps.length }));
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    });
  }

  function bindEvents() {
    $('t-refresh').addEventListener('click', loadList);
    $('t-copy-list').addEventListener('click', copyList);
    $('t-search').addEventListener('input', function (event) {
      var value = event.target.value;
      clearTimeout(state.searchTimer);
      state.searchTimer = setTimeout(function () {
        state.query = value;
        renderList();
      }, 150);
    });
    $('t-sort').addEventListener('change', function (event) {
      state.sort = event.target.value;
      renderList();
    });
    Array.prototype.forEach.call(document.querySelectorAll('#t-filters .chip'), function (chip) {
      chip.addEventListener('click', function () {
        state.filter = chip.getAttribute('data-filter');
        Array.prototype.forEach.call(document.querySelectorAll('#t-filters .chip'), function (other) {
          other.classList.toggle('active', other === chip);
        });
        renderList();
      });
    });
    Array.prototype.forEach.call(document.querySelectorAll('#panel-tasks [data-mode]'), function (btn) {
      btn.addEventListener('click', function () {
        var mode = btn.getAttribute('data-mode');
        if (state.mode === mode) return;
        state.mode = mode;
        state.requestId++;
        state.busy = false;
        state.loaded = false;
        state.apps = [];
        state.updated = null;
        setBusy(false);
        Array.prototype.forEach.call(document.querySelectorAll('#panel-tasks [data-mode]'), function (other) {
          other.classList.toggle('active', other === btn);
        });
        $('t-filters').hidden = (mode === 'autostart');
        $('t-sort').hidden = (mode === 'autostart');
        $('t-toolbar').classList.toggle('single', mode === 'autostart');
        $('t-list').innerHTML = '';
        $('t-empty').hidden = true;
        loadList();
      });
    });
    $('t-list').addEventListener('click', function (event) {
      var actBtn = event.target.closest('button[data-act]');
      if (actBtn) {
        var pkg = actBtn.getAttribute('data-pkg');
        var act = actBtn.getAttribute('data-act');
        if (!pkg) return;
        if (act !== 'enable') {
          var known = null;
          state.apps.forEach(function (item) { if (item.pkg === pkg) known = item; });
          if (known && known.protected) { MM.toast(t('protectedHint'), 'err'); return; }
        }
        var msg;
        var okLabel;
        var command;
        if (act === 'full') {
          msg = t('confirmFull', { app: MM.prettyName(pkg) });
          okLabel = t('fullDisable');
          command = 'autostart-disable-full';
        } else if (act === 'disable') {
          msg = t('confirmDisable', { app: MM.prettyName(pkg) });
          okLabel = t('disableAuto');
          command = 'autostart-disable';
        } else {
          msg = t('confirmEnable', { app: MM.prettyName(pkg) });
          okLabel = t('enableAuto');
          command = 'autostart-enable';
        }
        MM.confirm(msg, okLabel).then(function (confirmed) {
          if (!confirmed) return;
          try { localStorage.removeItem(CACHE_PREFIX + 'autostart'); } catch (e) { /* ignore */ }
          MM.run("sh '" + state.modDir + "/bin/taskctl' " + command + " " + MM.shQuote(pkg) + " 2>&1", 60000)
            .then(function () {
              MM.toast(t(act === 'full' ? 'fullDisabledMsg' : (act === 'disable' ? 'disabledMsg' : 'enabledMsg')));
              return loadList().then(function () {
                if (act !== 'disable') return;
                var current = null;
                state.apps.forEach(function (item) { if (item.pkg === pkg) current = item; });
                if (current && current.allowlist) MM.toast(t('allowlistStill'), 'err');
              });
            }).catch(function (err) {
              MM.toast(err.message || String(err), 'err');
            });
        });
        return;
      }
      var row = event.target.closest('.t-row');
      if (row && row.getAttribute('data-pkg')) showDetails(row.getAttribute('data-pkg'));
    });
    $('t-back').addEventListener('click', hideDetails);
    $('t-open').addEventListener('click', function () {
      if (state.activePkg) action('open ' + MM.shQuote(state.activePkg), 'opened');
    });
    $('t-appinfo').addEventListener('click', function () {
      if (state.activePkg) action('appinfo ' + MM.shQuote(state.activePkg), 'appInfoOpened');
    });
    $('t-copy').addEventListener('click', function () {
      if (!state.activePkg) return;
      MM.copyText(state.activePkg).then(function () { MM.toast(t('copied')); });
    });
    $('t-force').addEventListener('click', function () {
      if (!state.activePkg || !state.details || state.details.app.protected) return;
      var pkg = state.activePkg;
      MM.confirm(t('confirmForce', { app: pkg }), t('forceStop')).then(function (confirmed) {
        if (!confirmed) return;
        action('force-stop ' + MM.shQuote(pkg), 'forced').then(function () {
          try { localStorage.removeItem(CACHE_PREFIX + 'processes'); } catch (e) { /* ignore */ }
          hideDetails();
          return loadList();
        });
      });
    });
    $('t-procs').addEventListener('click', function (event) {
      var button = event.target.closest('.t-kill');
      if (!button || button.disabled || !state.activePkg) return;
      var pid = button.getAttribute('data-pid');
      var proc = '';
      var details = state.details;
      if (details) {
        details.procs.forEach(function (p) { if (p.pid === pid) proc = p.name; });
      }
      MM.confirm(t('confirmKill', { proc: proc || pid, pid: pid }), t('kill')).then(function (confirmed) {
        if (!confirmed) return;
        action('kill ' + pid, 'killed').then(function () {
          var pkg = state.activePkg;
          if (state.procs[pkg]) {
            state.procs[pkg] = state.procs[pkg].filter(function (p) { return p.pid !== pid; });
          }
          if (state.details) {
            state.details.procs = state.details.procs.filter(function (p) { return p.pid !== pid; });
            if (state.details.app && state.details.app.count > 0) state.details.app.count -= 1;
          }
          try { localStorage.removeItem(CACHE_PREFIX + 'processes'); } catch (e) { /* ignore */ }
          renderDetails();
        });
      });
    });
  }

  function init() {
    if (state.inited) return;
    state.inited = true;
    state.lang = MM.lang();
    state.bridge = MM.hasBridge();
    bindEvents();
    applyI18n();
    MM.modDir().then(function (md) {
      state.modDir = md;
      renderList();
    });
  }

  function onShow() {
    if (state.bridge && !state.loaded) loadList();
  }

  function setLang(next) {
    state.lang = next;
    applyI18n();
    renderList();
    if (state.details) renderDetails();
  }

  MM.register('tasks', { init: init, setLang: setLang, onShow: onShow });
})();
