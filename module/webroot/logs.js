(function () {
  'use strict';

  var I18N = {
    ru: {
      title: 'Логи и диагностика',
      hint: 'Скопируйте диагностику и пришлите её при проблеме.',
      copyDiag: 'Копировать диагностику',
      refresh: 'Обновить',
      notifLog: 'Уведомления',
      btLog: 'Bluetooth',
      zramLog: 'Zram',
      copied: 'Диагностика скопирована',
      error: 'Ошибка: {e}',
      emptyLog: '(лог пуст)',
      noBridge: 'Нет root-моста'
    },
    en: {
      title: 'Logs and diagnostics',
      hint: 'Copy the diagnostics and send them when reporting a problem.',
      copyDiag: 'Copy diagnostics',
      refresh: 'Refresh',
      notifLog: 'Notifications',
      btLog: 'Bluetooth',
      zramLog: 'Zram',
      copied: 'Diagnostics copied',
      error: 'Error: {e}',
      emptyLog: '(log is empty)',
      noBridge: 'No root bridge'
    }
  };

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    busy: false,
    loaded: false,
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

  function applyI18n() {
    var root = $('panel-logs');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-l]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-l'));
    });
  }

  function setBusy(value) {
    state.busy = value;
    MM.setDisabled(['l-refresh', 'l-copy'], value);
  }

  function load() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return Promise.resolve();
    }
    if (state.busy) return Promise.resolve();
    setBusy(true);
    return Promise.all([
      MM.run("sh '" + state.modDir + "/bin/notif-ctl.sh' log 80 2>&1"),
      MM.run("sh '" + state.modDir + "/bin/btctl' log 80 2>&1"),
      MM.run("sh '" + state.modDir + "/bin/zramctl' log 80 2>&1")
    ]).then(function (out) {
      $('l-notif').textContent = out[0] || t('emptyLog');
      $('l-bt').textContent = out[1] || t('emptyLog');
      $('l-zram').textContent = out[2] || t('emptyLog');
      state.loaded = true;
      setBusy(false);
    }).catch(function (err) {
      setBusy(false);
      MM.toast(t('error', { e: err.message || String(err) }), 'err');
    });
  }

  function copyDiag() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    if (state.busy) return;
    setBusy(true);
    MM.run("sh '" + state.modDir + "/bin/diagctl' 2>&1", 60000).then(function (out) {
      return MM.copyText(out);
    }).then(function () {
      MM.toast(t('copied'));
    }).catch(function (err) {
      MM.toast(t('error', { e: err.message || String(err) }), 'err');
    }).then(function () {
      setBusy(false);
    });
  }

  function bindEvents() {
    $('l-refresh').addEventListener('click', load);
    $('l-copy').addEventListener('click', copyDiag);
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
    });
  }

  function onShow() {
    if (state.bridge) load();
  }

  function setLang(next) {
    state.lang = next;
    applyI18n();
  }

  MM.register('logs', { init: init, setLang: setLang, onShow: onShow });
})();
