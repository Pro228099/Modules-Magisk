(function () {
  'use strict';

  var I18N = {
    ru: {
      moduleEnabled: 'Модуль включён',
      moduleEnabledHint: 'Выключите, чтобы демон не трогал Private DNS.',
      moduleOn: 'Модуль включён',
      moduleOffToast: 'Модуль выключен',
      moduleOffStatus: 'Модуль выключен',
      status: 'Статус',
      dnsMode: 'Private DNS',
      daemon: 'Демон',
      held: 'Удерживается',
      settings: 'Настройки',
      vpnActive: 'VPN активен',
      vpnInactive: 'VPN не активен',
      vpnUnknown: 'Неизвестно',
      modeOff: 'Выключен',
      modeOpportunistic: 'Автоматически',
      modeHostname: 'Имя хоста',
      daemonAlive: 'Работает',
      daemonDead: 'Остановлен',
      heldYes: 'Да',
      heldNo: 'Нет',
      reason: 'Источник: {r}',
      autoStart: 'Запускать при загрузке',
      autoStartHint: 'Поднимать демон автоматически после перезагрузки.',
      eventMode: 'Реагировать на события VPN',
      eventModeHint: 'Следить за системным логом вместо постоянного опроса.',
      logTitle: 'Писать лог',
      logHint: 'Файл dns.log в каталоге данных модуля.',
      restoreOnExit: 'Возвращать DNS при удалении',
      restoreOnExitHint: 'Восстановить настройку, если модуль её выключил.',
      vpnMode: 'Режим Private DNS при активном VPN',
      save: 'Сохранить',
      saved: 'Сохранено',
      saveFailed: 'Не удалось сохранить',
      runNow: 'Проверить сейчас',
      running: 'Проверка…',
      runDone: 'Проверка выполнена',
      restart: 'Перезапустить демон',
      restarted: 'Демон перезапущен',
      logTitle2: 'Лог',
      refreshLog: 'Обновить',
      noBridge: 'Нет root-моста',
      version: 'Версия',
      unknown: '—',
      logEmpty: '(лог пуст)'
    },
    en: {
      moduleEnabled: 'Module enabled',
      moduleEnabledHint: 'Turn off to stop the daemon from touching Private DNS.',
      moduleOn: 'Module enabled',
      moduleOffToast: 'Module disabled',
      moduleOffStatus: 'Module disabled',
      status: 'Status',
      dnsMode: 'Private DNS',
      daemon: 'Daemon',
      held: 'Held off',
      settings: 'Settings',
      vpnActive: 'VPN active',
      vpnInactive: 'VPN inactive',
      vpnUnknown: 'Unknown',
      modeOff: 'Off',
      modeOpportunistic: 'Automatic',
      modeHostname: 'Hostname',
      daemonAlive: 'Running',
      daemonDead: 'Stopped',
      heldYes: 'Yes',
      heldNo: 'No',
      reason: 'Source: {r}',
      autoStart: 'Start on boot',
      autoStartHint: 'Bring the daemon up automatically after reboot.',
      eventMode: 'React to VPN events',
      eventModeHint: 'Follow the system log instead of constant polling.',
      logTitle: 'Write a log',
      logHint: 'dns.log in the module data directory.',
      restoreOnExit: 'Restore DNS on removal',
      restoreOnExitHint: 'Put the setting back if the module turned it off.',
      vpnMode: 'Private DNS mode while a VPN is active',
      save: 'Save',
      saved: 'Saved',
      saveFailed: 'Failed to save',
      runNow: 'Check now',
      running: 'Checking…',
      runDone: 'Check finished',
      restart: 'Restart daemon',
      restarted: 'Daemon restarted',
      logTitle2: 'Log',
      refreshLog: 'Refresh',
      noBridge: 'No root bridge',
      version: 'Version',
      unknown: '—',
      logEmpty: '(log is empty)'
    }
  };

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

  function modeLabel(mode) {
    switch (String(mode)) {
      case 'off': return t('modeOff');
      case 'opportunistic': return t('modeOpportunistic');
      case 'hostname': return t('modeHostname');
      default: return t('unknown');
    }
  }

  function applyI18n() {
    var root = $('panel-dns');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-d]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-d'));
    });
  }

  function parseStatus(out) {
    var status = {};
    String(out).split(/\r?\n/).forEach(function (line) {
      var at = line.indexOf('=');
      if (at > 0) status[line.slice(0, at)] = line.slice(at + 1);
    });
    return status;
  }

  function populateForm(status) {
    var autoStart = $('d-auto-start');
    var eventMode = $('d-event-mode');
    var log = $('d-log');
    var restore = $('d-restore-on-exit');
    var modeSelect = $('d-mode-select');
    if (autoStart) autoStart.checked = status.auto_start === 'true';
    if (eventMode) eventMode.checked = status.event_mode === 'true';
    if (log) log.checked = status.log === 'true';
    if (restore) restore.checked = status.restore_on_exit === 'true';
    if (modeSelect && status.dns_mode) modeSelect.value = status.dns_mode;
    var enabled = $('d-enabled');
    if (enabled) enabled.checked = status.enabled === 'true';
    state.formLoaded = true;
  }

  function renderStatus() {
    var status = state.status;
    var vpnEl = $('d-vpn');
    var pill = $('d-pill');
    var modeEl = $('d-mode');
    var daemonEl = $('d-daemon');
    var heldEl = $('d-held');
    var reasonEl = $('d-reason');
    var versionEl = $('d-versionLine');

    if (!status) {
      if (vpnEl) vpnEl.textContent = state.bridge ? t('vpnUnknown') : '—';
      if (pill) { pill.textContent = '—'; pill.className = 'pill'; }
      if (modeEl) modeEl.textContent = '—';
      if (daemonEl) daemonEl.textContent = '—';
      if (heldEl) heldEl.textContent = '—';
      if (reasonEl) reasonEl.textContent = state.bridge ? '' : t('noBridge');
      if (versionEl) versionEl.textContent = '—';
      return;
    }

    var vpn = status.vpn === '1';
    var alive = status.daemon === 'alive';
    var held = status.flag === '1' || status.managed === '1';
    if (vpnEl) vpnEl.textContent = vpn ? t('vpnActive') : t('vpnInactive');
    if (pill) {
      pill.textContent = alive ? t('daemonAlive') : t('daemonDead');
      pill.className = 'pill ' + (alive ? 'on' : 'off');
    }
    if (status.enabled === 'false' && pill) {
      pill.textContent = t('moduleOffStatus');
      pill.className = 'pill off';
    }
    if (modeEl) {
      var label = modeLabel(status.private_dns_mode);
      if (status.private_dns_mode === 'hostname' && status.private_dns_specifier) {
        label += ' · ' + status.private_dns_specifier;
      }
      modeEl.textContent = label;
    }
    if (daemonEl) daemonEl.textContent = alive ? t('daemonAlive') : t('daemonDead');
    if (heldEl) heldEl.textContent = held ? t('heldYes') : t('heldNo');
    if (reasonEl) reasonEl.textContent = status.vpn_reason ? t('reason', { r: status.vpn_reason }) : '';
    if (versionEl) versionEl.textContent = t('version') + ' ' + (status.version || '—');
  }

  function refreshStatus() {
    if (!state.bridge) return Promise.resolve();
    return MM.run("sh '" + state.modDir + "/bin/dnsctl' status 2>&1").then(function (out) {
      state.status = parseStatus(out);
      renderStatus();
      if (!state.formLoaded) populateForm(state.status);
    }).catch(function () {
      state.status = null;
      renderStatus();
    });
  }

  function bool(v) { return v ? 'true' : 'false'; }

  function setBusy(value) {
    state.busy = value;
    ['d-save', 'd-run', 'd-restart', 'd-log-refresh'].forEach(function (id) {
      var el = $(id);
      if (el) el.disabled = value;
    });
  }

  function ctl(args) {
    return MM.run("sh '" + state.modDir + "/bin/dnsctl' " + args);
  }

  function save() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    var parts = [
      'set AUTO_START ' + bool($('d-auto-start').checked),
      'set EVENT_MODE ' + bool($('d-event-mode').checked),
      'set LOG ' + bool($('d-log').checked),
      'set RESTORE_ON_EXIT ' + bool($('d-restore-on-exit').checked),
      'set DNS_MODE ' + $('d-mode-select').value
    ];
    var cmd = parts.map(function (p) { return "sh '" + state.modDir + "/bin/dnsctl' " + p; }).join(' && ');
    cmd += " && sh '" + state.modDir + "/bin/dnsctl' restart";
    setBusy(true);
    MM.run(cmd).then(function () {
      MM.toast(t('saved'));
      return refreshStatus();
    }).catch(function (err) {
      MM.toast(t('saveFailed') + ': ' + err.message, 'err');
    }).then(function () { setBusy(false); });
  }

  function runNow() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    setBusy(true);
    ctl('run').then(function () {
      MM.toast(t('runDone'));
      return refreshStatus();
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    }).then(function () { setBusy(false); });
  }

  function restart() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    setBusy(true);
    ctl('restart').then(function () {
      MM.toast(t('restarted'));
      return refreshStatus();
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    }).then(function () { setBusy(false); });
  }

  function loadLog() {
    if (!state.bridge) return;
    ctl('log 200').then(function (out) {
      $('d-log-view').textContent = out && out.trim() ? out : t('logEmpty');
    }).catch(function (err) {
      $('d-log-view').textContent = err.message || String(err);
    });
  }

  function applyEnabled(enabled) {
    if (!state.bridge) return;
    setBusy(true);
    ctl(enabled ? 'enable' : 'disable').then(function () {
      MM.toast(enabled ? t('moduleOn') : t('moduleOffToast'));
      return refreshStatus();
    }).catch(function (err) {
      var el = $('d-enabled');
      if (el) el.checked = !enabled;
      MM.toast(err.message || String(err), 'err');
    }).then(function () { setBusy(false); });
  }

  function bindEvents() {
    $('d-enabled').addEventListener('change', function (event) {
      applyEnabled(event.target.checked);
    });
    $('d-save').addEventListener('click', save);
    $('d-run').addEventListener('click', runNow);
    $('d-restart').addEventListener('click', restart);
    $('d-log-refresh').addEventListener('click', loadLog);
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
      if (state.bridge) {
        refreshStatus();
        setInterval(refreshStatus, 30000);
      } else {
        renderStatus();
      }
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

  MM.register('dns', { init: init, setLang: setLang, onShow: onShow });
})();
