(function () {
  'use strict';

  var I18N = {
    ru: {
      title: 'Системные приложения',
      refresh: 'Обновить',
      restoreAll: 'Восстановить все',
      hint: 'Отключение системных приложений может нарушить работу устройства. Критичные пакеты защищены; отключённые можно вернуть кнопкой.',
      search: 'поиск по названию или пакету',
      summary: 'Отключено: {d} · всего: {n}',
      empty: 'Ничего не найдено',
      noBridge: 'Нет root-моста',
      error: 'Ошибка: {e}',
      disable: 'Отключить',
      enable: 'Включить',
      protected: 'защищено',
      confirmDisable: 'Отключить {app}? Это может нарушить работу системы.',
      restoreConfirm: 'Включить все приложения, отключённые модулем?',
      disabledMsg: 'Приложение отключено',
      enabledMsg: 'Приложение включено',
      restoredMsg: 'Все отключённые приложения восстановлены',
      loading: 'Читаю список…',
      filterAll: 'все',
      filterRec: 'рекомендованные',
      filterSafe: 'safe',
      filterCaution: 'caution',
      filterDanger: 'danger',
      filterDevice: 'для моего устройства',
      selectRec: 'Выбрать рекомендованные',
      riskSafe: 'безопасно',
      riskCaution: 'осторожно',
      riskDanger: 'опасно',
      batchSelected: 'Выбрано: {n}',
      batchRun: 'Отключить выбранные ({n})',
      batchConfirm: 'Отключить выбранные приложения ({n})?',
      batchDanger: 'Среди них есть помеченные «опасно» — это может нарушить работу системы.',
      batchDone: 'Готово: отключено {n}',
      batchDoneErrors: 'Готово: отключено {n}, ошибок: {e}',
      batchProgress: '{k}/{n}'
    },
    en: {
      title: 'System apps',
      refresh: 'Refresh',
      restoreAll: 'Restore all',
      hint: 'Disabling system apps can break the device. Critical packages are protected; disabled apps can be restored with the button.',
      search: 'search by name or package',
      summary: 'Disabled: {d} · total: {n}',
      empty: 'Nothing found',
      noBridge: 'No root bridge',
      error: 'Error: {e}',
      disable: 'Disable',
      enable: 'Enable',
      protected: 'protected',
      confirmDisable: 'Disable {app}? This may break the system.',
      restoreConfirm: 'Re-enable every app disabled by the module?',
      disabledMsg: 'App disabled',
      enabledMsg: 'App enabled',
      restoredMsg: 'All disabled apps restored',
      loading: 'Reading list…',
      filterAll: 'all',
      filterRec: 'recommended',
      filterSafe: 'safe',
      filterCaution: 'caution',
      filterDanger: 'danger',
      filterDevice: 'for my device',
      selectRec: 'Select recommended',
      riskSafe: 'safe',
      riskCaution: 'caution',
      riskDanger: 'danger',
      batchSelected: 'Selected: {n}',
      batchRun: 'Disable selected ({n})',
      batchConfirm: 'Disable the selected apps ({n})?',
      batchDanger: 'Some are marked "danger" — this may break the system.',
      batchDone: 'Done: disabled {n}',
      batchDoneErrors: 'Done: disabled {n}, errors: {e}',
      batchProgress: '{k}/{n}'
    }
  };

  var OEM_KEY = 'modules_magisk_debloat_oem';

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    apps: [],
    query: '',
    filter: 'all',
    selected: {},
    oem: '',
    oemLoaded: false,
    busy: false,
    batchRunning: false,
    loaded: false,
    inited: false,
    searchTimer: null,
    iconsVersion: '1'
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
    var root = $('panel-debloat');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-db]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-db'));
    });
    Array.prototype.forEach.call(root.querySelectorAll('[data-ph-db]'), function (el) {
      el.setAttribute('placeholder', t(el.getAttribute('data-ph-db')));
    });
  }

  function parsePackages(out) {
    var apps = [];
    String(out).split(/\r?\n/).forEach(function (line) {
      if (line.indexOf('P|') !== 0) return;
      var p = line.split('|');
      if (p.length < 5) return;
      apps.push({ pkg: p[1], disabled: p[3] === '1', protected: p[4] === '1' });
    });
    return apps;
  }

  function dbEntry(pkg) {
    var db = window.MM_DEBLOAT_DB;
    if (!db || !db.packages) return null;
    return db.packages[pkg] || null;
  }

  function dbText(entry, field) {
    if (!entry) return '';
    var lang = entry[state.lang] ? state.lang : 'ru';
    return entry[lang] && entry[lang][field] ? entry[lang][field] : '';
  }

  function riskLabel(risk) {
    if (risk === 'safe') return t('riskSafe');
    if (risk === 'caution') return t('riskCaution');
    if (risk === 'danger') return t('riskDanger');
    return '';
  }

  function matchesFilter(app) {
    if (state.filter === 'all') return true;
    var entry = dbEntry(app.pkg);
    if (!entry) return false;
    if (state.filter === 'rec') return !!entry.rec;
    if (state.filter === 'device') {
      if (entry.oem.indexOf('all') >= 0) return true;
      return !!state.oem && entry.oem.indexOf(state.oem) >= 0;
    }
    return entry.risk === state.filter;
  }

  function matchesQuery(app, q) {
    if (!q) return true;
    if (app.pkg.toLowerCase().indexOf(q) >= 0) return true;
    if (MM.prettyName(app.pkg).toLowerCase().indexOf(q) >= 0) return true;
    var entry = dbEntry(app.pkg);
    if (!entry) return false;
    return ['ru', 'en'].some(function (lang) {
      var block = entry[lang];
      if (!block) return false;
      return (block.n || '').toLowerCase().indexOf(q) >= 0 ||
        (block.d || '').toLowerCase().indexOf(q) >= 0;
    });
  }

  function filtered() {
    var q = state.query.trim().toLowerCase();
    var list = state.apps.filter(function (app) {
      return matchesFilter(app) && matchesQuery(app, q);
    });
    list.sort(function (a, b) {
      var ea = dbEntry(a.pkg);
      var eb = dbEntry(b.pkg);
      var na = dbText(ea, 'n') || MM.prettyName(a.pkg);
      var nb = dbText(eb, 'n') || MM.prettyName(b.pkg);
      return na.localeCompare(nb);
    });
    return list;
  }

  function findApp(pkg) {
    for (var i = 0; i < state.apps.length; i++) {
      if (state.apps[i].pkg === pkg) return state.apps[i];
    }
    return null;
  }

  function selectedList() {
    return Object.keys(state.selected).filter(function (pkg) {
      var app = findApp(pkg);
      return !!app && !app.protected && !app.disabled;
    });
  }

  function setBusy(value) {
    state.busy = value;
    MM.setDisabled(['db-refresh', 'db-restore', 'db-select-rec', 'db-batch-run'], value);
    Array.prototype.forEach.call(document.querySelectorAll('#db-list input[data-check]'), function (el) {
      el.disabled = value;
    });
  }

  function updateBatchBar() {
    var bar = $('db-batch');
    if (!bar) return;
    var count = selectedList().length;
    bar.hidden = count === 0 && !state.batchRunning;
    $('db-batch-count').textContent = count ? t('batchSelected', { n: count }) : '';
    $('db-batch-run').textContent = t('batchRun', { n: count });
    $('db-batch-run').disabled = count === 0 || state.busy;
    if (!state.batchRunning) $('db-batch-status').textContent = '';
  }

  function setProgress(done, total) {
    state.batchRunning = true;
    $('db-batch').hidden = false;
    $('db-batch-status').textContent = t('batchProgress', { k: done, n: total });
  }

  function render() {
    var list = $('db-list');
    if (!list) return;
    list.innerHTML = '';
    var apps = filtered();
    var disabled = 0;
    state.apps.forEach(function (app) { if (app.disabled) disabled++; });
    $('db-summary').textContent = t('summary', { d: disabled, n: state.apps.length });
    var empty = $('db-empty');
    empty.hidden = apps.length > 0;
    empty.textContent = state.loaded ? t('empty') : t('loading');
    var frag = document.createDocumentFragment();
    apps.forEach(function (app) {
      var entry = dbEntry(app.pkg);
      var risk = entry ? entry.risk : '';
      var name = dbText(entry, 'n') || MM.prettyName(app.pkg);
      var desc = dbText(entry, 'd');
      var action = app.disabled ? 'enable' : 'disable';
      var label = app.disabled ? t('enable') : t('disable');
      var li = document.createElement('li');
      li.className = 't-row' + (app.protected ? ' protected' : '') + (risk ? ' db-risk-' + risk : '');
      var check = app.protected ? '' :
        '<input type="checkbox" class="db-check" data-check="' + esc(app.pkg) + '"' +
          (state.selected[app.pkg] ? ' checked' : '') + '>';
      li.innerHTML =
        check +
        MM.avatarHtml(app.pkg, state.iconsVersion) +
        '<div class="t-row-main">' +
          '<strong>' + esc(name) + '</strong>' +
          '<span class="t-sub">' + esc(app.pkg) + '</span>' +
          (desc ? '<span class="t-desc">' + esc(desc) + '</span>' : '') +
        '</div>' +
        '<div class="t-row-meta">' +
          (risk ? '<span class="risk-badge risk-' + esc(risk) + '">' + esc(riskLabel(risk)) + '</span>' : '') +
          (app.protected ? '<span class="t-lock">' + esc(t('protected')) + '</span>' : '') +
          '<button type="button" class="btn small ' + (app.disabled ? 'primary' : 'danger') + '"' +
            ' data-pkg="' + esc(app.pkg) + '" data-act="' + action + '"' +
            (app.protected ? ' disabled' : '') + '>' + esc(label) + '</button>' +
        '</div>';
      frag.appendChild(li);
    });
    list.appendChild(frag);
    updateBatchBar();
  }

  function load() {
    state.iconsVersion = String(Date.now());
    state.selected = {};
    if (!state.bridge) {
      $('db-summary').textContent = t('noBridge');
      render();
      return Promise.resolve();
    }
    if (state.busy) return Promise.resolve();
    setBusy(true);
    $('db-summary').textContent = t('loading');
    $('db-empty').hidden = true;
    return MM.run("sh '" + state.modDir + "/bin/taskctl' packages 2>&1", 30000).then(function (out) {
      state.apps = parsePackages(out);
      state.loaded = true;
      setBusy(false);
      render();
    }).catch(function (err) {
      setBusy(false);
      state.apps = [];
      var msg = t('error', { e: err.message || String(err) });
      $('db-summary').textContent = msg;
      $('db-empty').hidden = false;
      $('db-empty').textContent = msg;
      updateBatchBar();
    });
  }

  function action(pkg, act) {
    var cmd = act === 'disable' ? 'disable ' : 'enable ';
    return MM.run("sh '" + state.modDir + "/bin/taskctl' " + cmd + MM.shQuote(pkg) + " 2>&1", 30000).then(function () {
      MM.toast(act === 'disable' ? t('disabledMsg') : t('enabledMsg'));
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    }).then(function () {
      return load();
    });
  }

  function restoreAll() {
    MM.confirm(t('restoreConfirm'), t('restoreAll')).then(function (confirmed) {
      if (!confirmed) return;
      MM.run("sh '" + state.modDir + "/bin/taskctl' restore-debloat 2>&1", 120000).then(function () {
        MM.toast(t('restoredMsg'));
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
      }).then(function () {
        return load();
      });
    });
  }

  function selectRecommended() {
    state.apps.forEach(function (app) {
      if (app.protected || app.disabled) return;
      var entry = dbEntry(app.pkg);
      if (entry && entry.rec) state.selected[app.pkg] = true;
    });
    render();
  }

  function runBatch() {
    var pkgs = selectedList();
    if (!pkgs.length || state.busy) return;
    var danger = pkgs.some(function (pkg) {
      var entry = dbEntry(pkg);
      return !!entry && entry.risk === 'danger';
    });
    var message = t('batchConfirm', { n: pkgs.length }) + (danger ? ' ' + t('batchDanger') : '');
    MM.confirm(message, t('batchRun', { n: pkgs.length })).then(function (confirmed) {
      if (!confirmed) return;
      setBusy(true);
      var errors = 0;
      var done = 0;
      var chain = Promise.resolve();
      pkgs.forEach(function (pkg) {
        chain = chain.then(function () {
          setProgress(done, pkgs.length);
          return MM.run("sh '" + state.modDir + "/bin/taskctl' disable " + MM.shQuote(pkg) + " 2>&1", 30000)
            .then(function () { /* ok */ }, function () { errors++; });
        }).then(function () {
          done++;
          setProgress(done, pkgs.length);
        });
      });
      return chain.then(function () {
        state.batchRunning = false;
        state.selected = {};
        setBusy(false);
        MM.toast(errors
          ? t('batchDoneErrors', { n: pkgs.length - errors, e: errors })
          : t('batchDone', { n: pkgs.length }), errors ? 'err' : 'ok');
        return load();
      });
    });
  }

  function oemToken(name) {
    var value = String(name || '').trim().toLowerCase();
    if (!value) return '';
    if (/xiaomi|redmi|poco/.test(value)) return 'xiaomi';
    if (value.indexOf('samsung') >= 0) return 'samsung';
    if (value.indexOf('google') >= 0) return 'google';
    if (value.indexOf('oneplus') >= 0) return 'oneplus';
    if (value.indexOf('oppo') >= 0) return 'oppo';
    if (value.indexOf('realme') >= 0) return 'realme';
    if (value.indexOf('huawei') >= 0) return 'huawei';
    if (value.indexOf('honor') >= 0) return 'honor';
    if (value.indexOf('motorola') >= 0) return 'motorola';
    if (value.indexOf('sony') >= 0) return 'sony';
    if (value === 'lge' || value.indexOf('lg') === 0) return 'lg';
    if (value.indexOf('nokia') >= 0) return 'nokia';
    if (value.indexOf('asus') >= 0) return 'asus';
    if (value.indexOf('vivo') >= 0) return 'vivo';
    if (value.indexOf('nothing') >= 0) return 'nothing';
    if (value.indexOf('tcl') >= 0) return 'tcl';
    if (value.indexOf('zte') >= 0) return 'zte';
    if (value.indexOf('meizu') >= 0) return 'meizu';
    if (value.indexOf('lenovo') >= 0) return 'lenovo';
    if (value.indexOf('htc') >= 0) return 'htc';
    return '';
  }

  function detectOem() {
    if (state.oemLoaded) return Promise.resolve(state.oem);
    try {
      var cached = localStorage.getItem(OEM_KEY);
      if (cached) {
        state.oem = cached;
        state.oemLoaded = true;
        return Promise.resolve(cached);
      }
    } catch (e) { /* ignore */ }
    if (!state.bridge) {
      state.oemLoaded = true;
      return Promise.resolve('');
    }
    return MM.run('getprop ro.product.manufacturer', 8000).then(function (out) {
      state.oem = oemToken(out);
      state.oemLoaded = true;
      try { localStorage.setItem(OEM_KEY, state.oem); } catch (e) { /* ignore */ }
      return state.oem;
    }).catch(function () {
      state.oemLoaded = true;
      return '';
    });
  }

  function bindEvents() {
    $('db-refresh').addEventListener('click', load);
    $('db-restore').addEventListener('click', restoreAll);
    $('db-select-rec').addEventListener('click', selectRecommended);
    $('db-batch-run').addEventListener('click', runBatch);
    Array.prototype.forEach.call(document.querySelectorAll('#db-filters [data-filter]'), function (btn) {
      btn.addEventListener('click', function () {
        state.filter = btn.getAttribute('data-filter');
        Array.prototype.forEach.call(document.querySelectorAll('#db-filters [data-filter]'), function (other) {
          other.classList.toggle('active', other === btn);
        });
        render();
      });
    });
    $('db-search').addEventListener('input', function (event) {
      var value = event.target.value;
      clearTimeout(state.searchTimer);
      state.searchTimer = setTimeout(function () {
        state.query = value;
        render();
      }, 150);
    });
    $('db-list').addEventListener('change', function (event) {
      var box = event.target.closest('input[data-check]');
      if (!box) return;
      var pkg = box.getAttribute('data-check');
      if (box.checked) state.selected[pkg] = true;
      else delete state.selected[pkg];
      updateBatchBar();
    });
    $('db-list').addEventListener('click', function (event) {
      var btn = event.target.closest('button[data-pkg]');
      if (!btn || btn.disabled) return;
      var pkg = btn.getAttribute('data-pkg');
      var act = btn.getAttribute('data-act');
      if (act === 'disable') {
        MM.confirm(t('confirmDisable', { app: MM.prettyName(pkg) }), t('disable')).then(function (confirmed) {
          if (confirmed) action(pkg, act);
        });
        return;
      }
      action(pkg, act);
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
      render();
      return detectOem();
    }).then(function () {
      render();
    });
  }

  function onShow() {
    if (state.bridge && !state.loaded) load();
  }

  function setLang(next) {
    state.lang = next;
    applyI18n();
    render();
  }

  MM.register('debloat', { init: init, setLang: setLang, onShow: onShow });
})();
