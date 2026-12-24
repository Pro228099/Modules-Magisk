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
      loading: 'Читаю список…'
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
      loading: 'Reading list…'
    }
  };

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    apps: [],
    query: '',
    busy: false,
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

  function filtered() {
    var q = state.query.trim().toLowerCase();
    var list = state.apps.filter(function (app) {
      if (!q) return true;
      return app.pkg.toLowerCase().indexOf(q) >= 0 ||
        MM.prettyName(app.pkg).toLowerCase().indexOf(q) >= 0;
    });
    list.sort(function (a, b) {
      return MM.prettyName(a.pkg).localeCompare(MM.prettyName(b.pkg));
    });
    return list;
  }

  function setBusy(value) {
    state.busy = value;
    MM.setDisabled(['db-refresh', 'db-restore'], value);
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
      var li = document.createElement('li');
      li.className = 't-row' + (app.protected ? ' protected' : '');
      var action = app.disabled ? 'enable' : 'disable';
      var label = app.disabled ? t('enable') : t('disable');
      li.innerHTML =
        MM.avatarHtml(app.pkg, state.iconsVersion) +
        '<div class="t-row-main">' +
          '<strong>' + esc(MM.prettyName(app.pkg)) + '</strong>' +
          '<span class="t-sub">' + esc(app.pkg) + '</span>' +
        '</div>' +
        '<div class="t-row-meta">' +
          (app.protected ? '<span class="t-lock">' + esc(t('protected')) + '</span>' : '') +
          '<button type="button" class="btn small ' + (app.disabled ? 'primary' : 'danger') + '"' +
            ' data-pkg="' + esc(app.pkg) + '" data-act="' + action + '"' +
            (app.protected ? ' disabled' : '') + '>' + esc(label) + '</button>' +
        '</div>';
      frag.appendChild(li);
    });
    list.appendChild(frag);
  }

  function load() {
    state.iconsVersion = String(Date.now());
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

  function bindEvents() {
    $('db-refresh').addEventListener('click', load);
    $('db-restore').addEventListener('click', restoreAll);
    $('db-search').addEventListener('input', function (event) {
      var value = event.target.value;
      clearTimeout(state.searchTimer);
      state.searchTimer = setTimeout(function () {
        state.query = value;
        render();
      }, 150);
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
