(function () {
  'use strict';

  var I18N = {
    ru: {
      status: 'Статус',
      moduleEnabled: 'Блокировать сигналы Bluetooth',
      moduleEnabledHint: 'Наушники не смогут ставить паузу и переключать треки. Управление с телефона работает.',
      btCaveat: 'Блокировка глобальная: действует на все Bluetooth-устройства. HID-кнопки не перехватываются. Если не подействовало сразу — перезагрузите устройство.',
      btState: 'Bluetooth',
      avrcpState: 'AVRCP Target',
      applied: 'Применено',
      on: 'Вкл',
      off: 'Выкл',
      unknown: '—',
      blocked: 'Заблокировано',
      allowed: 'Разрешено',
      yes: 'Да',
      no: 'Нет',
      appliedYes: 'Активно',
      appliedNo: 'Не применено',
      stateOn: 'Блокировка включена',
      stateOff: 'Блокировка выключена',
      autoStart: 'Применять при загрузке',
      autoStartHint: 'Включать блокировку до запуска Bluetooth после перезагрузки.',
      applyNow: 'Применить сейчас',
      restartBt: 'Перезапустить Bluetooth',
      logTitle: 'Лог',
      refreshLog: 'Обновить',
      saved: 'Сохранено',
      enabledToast: 'Блокировка включена, Bluetooth перезапущен',
      disabledToast: 'Блокировка выключена, Bluetooth перезапущен',
      restartedToast: 'Bluetooth перезапущен',
      applyDone: 'Применено',
      noBridge: 'Нет root-моста',
      version: 'Версия',
      logEmpty: '(лог пуст)',
      hintEnabled: 'Медиа-управление Bluetooth отключено (AVRCP Target). Если не подействовало сразу — перезагрузите устройство.',
      hintDisabled: 'Медиа-управление Bluetooth разрешено. Включите блокировку, чтобы наушники не управляли музыкой.'
    },
    en: {
      status: 'Status',
      moduleEnabled: 'Block Bluetooth signals',
      moduleEnabledHint: 'Headphones cannot pause or skip tracks. Control from the phone keeps working.',
      btCaveat: 'The block is global: it applies to all Bluetooth devices. HID buttons are not intercepted. If it does not take effect, reboot the device.',
      btState: 'Bluetooth',
      avrcpState: 'AVRCP Target',
      applied: 'Applied',
      on: 'On',
      off: 'Off',
      unknown: '—',
      blocked: 'Blocked',
      allowed: 'Allowed',
      yes: 'Yes',
      no: 'No',
      appliedYes: 'Active',
      appliedNo: 'Not applied',
      stateOn: 'Blocking enabled',
      stateOff: 'Blocking disabled',
      autoStart: 'Apply on boot',
      autoStartHint: 'Enable blocking before Bluetooth starts after reboot.',
      applyNow: 'Apply now',
      restartBt: 'Restart Bluetooth',
      logTitle: 'Log',
      refreshLog: 'Refresh',
      saved: 'Saved',
      enabledToast: 'Blocking enabled, Bluetooth restarted',
      disabledToast: 'Blocking disabled, Bluetooth restarted',
      restartedToast: 'Bluetooth restarted',
      applyDone: 'Applied',
      noBridge: 'No root bridge',
      version: 'Version',
      logEmpty: '(log is empty)',
      hintEnabled: 'Bluetooth media control is off (AVRCP Target). If it did not take effect, reboot the device.',
      hintDisabled: 'Bluetooth media control is allowed. Enable blocking so headphones cannot control playback.'
    }
  };

  function isBlocked(status) {
    // Both properties must be false, matching `applied` in the backend.
    return !!status && status.prop_value === 'false' && status.new_prop_value === 'false';
  }

  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined' && module.exports) {
      module.exports = {
        isBlocked: isBlocked
      };
    }
    return;
  }

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    status: null,
    formLoaded: false,
    busy: false,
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
    var root = $('panel-bluetooth');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-b]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-b'));
    });
  }

  function populateForm(status) {
    var enabled = $('b-enabled');
    var autoStart = $('b-auto-start');
    if (enabled) enabled.checked = status.enabled === 'true';
    if (autoStart) autoStart.checked = status.auto_start === 'true';
    state.formLoaded = true;
  }

  function renderStatus() {
    var status = state.status;
    var stateEl = $('b-state');
    var pill = $('b-pill');
    var btEl = $('b-bt');
    var avrcpEl = $('b-avrcp');
    var appliedEl = $('b-applied');
    var hint = $('b-hint');
    var version = $('b-version');

    if (!status) {
      if (stateEl) stateEl.textContent = state.bridge ? t('unknown') : '—';
      if (pill) { pill.textContent = '—'; pill.className = 'pill'; }
      if (btEl) btEl.textContent = '—';
      if (avrcpEl) avrcpEl.textContent = '—';
      if (appliedEl) appliedEl.textContent = '—';
      if (hint) hint.textContent = state.bridge ? '' : t('noBridge');
      if (version) version.textContent = '—';
      return;
    }

    var enabled = status.enabled === 'true';
    var applied = status.applied === '1';
    if (stateEl) stateEl.textContent = enabled ? t('stateOn') : t('stateOff');
    if (pill) {
      pill.textContent = applied ? t('appliedYes') : t('appliedNo');
      pill.className = 'pill ' + (applied ? 'on' : 'off');
    }
    if (btEl) {
      btEl.textContent = status.bt_state === 'on' ? t('on') : (status.bt_state === 'off' ? t('off') : t('unknown'));
    }
    if (avrcpEl) {
      avrcpEl.textContent = isBlocked(status) ? t('blocked') : t('allowed');
    }
    if (appliedEl) appliedEl.textContent = applied ? t('yes') : t('no');
    if (hint) hint.textContent = enabled ? t('hintEnabled') : t('hintDisabled');
    if (version) version.textContent = t('version') + ' ' + (status.version || '—');
  }

  function isActive() {
    var panel = document.getElementById('panel-bluetooth');
    return panel && !panel.hidden;
  }

  function refreshStatus() {
    if (!state.bridge || document.hidden || !isActive()) return Promise.resolve();
    return MM.run("sh '" + state.modDir + "/bin/btctl' status 2>&1").then(function (out) {
      state.status = MM.parseKV(out);
      renderStatus();
      if (!state.formLoaded) populateForm(state.status);
    }).catch(function () {
      state.status = null;
      renderStatus();
    });
  }

  function setBusy(value) {
    state.busy = value;
    MM.setDisabled(['b-enabled', 'b-auto-start', 'b-apply', 'b-restart', 'b-log-refresh'], value);
  }

  function ctl(args, timeoutMs) {
    return MM.run("sh '" + state.modDir + "/bin/btctl' " + args, timeoutMs);
  }

  // enable/disable/apply/restart wait on Bluetooth restarts (sleep 2+1 and up
  // to four commands), so they need more than the default 10 s.
  var SLOW_TIMEOUT = 60000;

  function applyEnabled(enabled) {
    if (!state.bridge) {
      var el0 = $('b-enabled');
      if (el0) el0.checked = !enabled;
      return;
    }
    setBusy(true);
    ctl(enabled ? 'enable' : 'disable', SLOW_TIMEOUT).then(function () {
      MM.toast(enabled ? t('enabledToast') : t('disabledToast'));
      return refreshStatus();
    }).catch(function (err) {
      var el = $('b-enabled');
      if (el) el.checked = !enabled;
      MM.toast(err.message || String(err), 'err');
    }).then(function () { setBusy(false); });
  }

  function applyAutoStart(enabled) {
    if (!state.bridge) {
      var el0 = $('b-auto-start');
      if (el0) el0.checked = !enabled;
      return;
    }
    ctl('set AUTO_START ' + (enabled ? 'true' : 'false')).then(function () {
      MM.toast(t('saved'));
      return refreshStatus();
    }).catch(function (err) {
      var el = $('b-auto-start');
      if (el) el.checked = !enabled;
      MM.toast(err.message || String(err), 'err');
    });
  }

  function applyNow() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    setBusy(true);
    ctl('apply', SLOW_TIMEOUT).then(function () {
      MM.toast(t('applyDone'));
      return refreshStatus();
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    }).then(function () { setBusy(false); });
  }

  function restartBt() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    setBusy(true);
    ctl('restart', SLOW_TIMEOUT).then(function () {
      MM.toast(t('restartedToast'));
      return refreshStatus();
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    }).then(function () { setBusy(false); });
  }

  function loadLog() {
    if (!state.bridge) return;
    ctl('log 200').then(function (out) {
      $('b-log').textContent = out && out.trim() ? out : t('logEmpty');
    }).catch(function (err) {
      $('b-log').textContent = err.message || String(err);
    });
  }

  function bindEvents() {
    $('b-enabled').addEventListener('change', function (event) {
      applyEnabled(event.target.checked);
    });
    $('b-auto-start').addEventListener('change', function (event) {
      applyAutoStart(event.target.checked);
    });
    $('b-apply').addEventListener('click', applyNow);
    $('b-restart').addEventListener('click', restartBt);
    $('b-log-refresh').addEventListener('click', loadLog);
    document.addEventListener('visibilitychange', function () {
      if (!document.hidden && state.bridge) refreshStatus();
    });
  }

  function init() {
    if (state.inited) return;
    state.inited = true;
    state.lang = MM.lang();
    state.bridge = MM.hasBridge();
    bindEvents();
    MM.modDir().then(function (md) {
      state.modDir = md;
      if (!state.bridge) renderStatus();
    });
  }

  function onShow() {
    if (state.bridge) refreshStatus();
  }

  function setLang(next) {
    state.lang = next;
    applyI18n();
    renderStatus();
  }

  MM.register('bluetooth', { init: init, setLang: setLang, onShow: onShow });
})();
