(function () {
  'use strict';

  var MODULE_ID = 'modules_magisk';
  var DEFAULT_MOD_DIR = '/data/adb/modules/' + MODULE_ID;
  var MOD_UPDATE_DIR = '/data/adb/modules_update/' + MODULE_ID;
  var LANG_KEY = 'modules_magisk_lang';

  var SHELL_I18N = {
    ru: {
      subtitle: 'Шесть инструментов в одном',
      tabHosts: 'Hosts',
      tabNotif: 'Уведомления',
      tabTasks: 'Задачи',
      tabZram: 'Zram',
      tabBt: 'Bluetooth',
      tabDebloat: 'Деблоат',
      homeHosts: 'Блокировка доменов и перенаправление',
      homeNotif: 'Тихий режим и DND по расписанию',
      homeTasks: 'Фоновые приложения и память',
      homeZram: 'Swap в сжатой памяти',
      homeBt: 'Блокировка медиа-сигналов наушников',
      homeDebloat: 'Отключение системных приложений с бэкапом',
      logs: 'Логи',
      ok: 'ОК',
      cancel: 'Отмена',
      noBridge: 'Откройте этот экран через KsuWebUI (или менеджер с KernelSU WebUI API) — без root-моста настройки не сохранятся.'
    },
    en: {
      subtitle: 'Six tools in one',
      tabHosts: 'Hosts',
      tabNotif: 'Notifications',
      tabTasks: 'Tasks',
      tabZram: 'Zram',
      tabBt: 'Bluetooth',
      tabDebloat: 'Debloat',
      homeHosts: 'Block and redirect domains',
      homeNotif: 'Silent mode and DND schedule',
      homeTasks: 'Background apps and memory',
      homeZram: 'Swap in compressed memory',
      homeBt: 'Block headphone media buttons',
      homeDebloat: 'Disable system apps with a backup',
      logs: 'Logs',
      ok: 'OK',
      cancel: 'Cancel',
      noBridge: 'Open this page in KsuWebUI (or a manager with the KernelSU WebUI API). Without the root bridge settings cannot be saved.'
    }
  };

  var bridgeObj = null;
  var callStyle = null;
  var cbSeq = 0;
  var modDirCache = null;
  var lang = 'ru';
  var panels = {};
  var confirmResolve = null;
  var confirmReturnFocus = null;

  function bridgeObject() {
    if (window.ksu && typeof window.ksu.exec === 'function') return window.ksu;
    if (window.mmrl && typeof window.mmrl.exec === 'function') return window.mmrl;
    return null;
  }

  function shQuote(s) {
    return "'" + String(s).replace(/'/g, "'\\''") + "'";
  }

  function tryExec(style, cmd, name) {
    if (style === 'ksu3') return bridgeObj.exec(cmd, '{}', name);
    if (style === 'ksu2') return bridgeObj.exec(cmd, name);
    return bridgeObj.exec(cmd);
  }

  function probeStyle(style, timeoutMs) {
    return new Promise(function (resolve) {
      if (!bridgeObj) { resolve(false); return; }
      var name = '__mm_probe_' + (++cbSeq);
      var done = false;
      var timer = setTimeout(function () {
        if (done) return;
        done = true;
        cleanup();
        resolve(false);
      }, timeoutMs || 2500);
      function cleanup() {
        try { delete window[name]; } catch (e) { window[name] = undefined; }
      }
      window[name] = function (errno, stdout) {
        if (done) return;
        done = true;
        clearTimeout(timer);
        cleanup();
        resolve(String(stdout || '').indexOf('__mm_probe__') !== -1);
      };
      try {
        var ret = tryExec(style, 'echo __mm_probe__', name);
        if (ret && typeof ret.then === 'function') {
          ret.then(function (res) {
            if (done) return;
            done = true;
            clearTimeout(timer);
            cleanup();
            var out = typeof res === 'string' ? res : (res && res.stdout);
            resolve(String(out || '').indexOf('__mm_probe__') !== -1);
          }).catch(function () {
            if (done) return;
            done = true;
            clearTimeout(timer);
            cleanup();
            resolve(false);
          });
        }
      } catch (e) {
        if (!done) { done = true; clearTimeout(timer); cleanup(); resolve(false); }
      }
    });
  }

  function detectStyle() {
    if (callStyle) return Promise.resolve(callStyle);
    var styles = (bridgeObj === window.mmrl) ? ['promise', 'ksu3', 'ksu2'] : ['ksu3', 'ksu2', 'promise'];
    var i = 0;
    function next() {
      if (i >= styles.length) return Promise.resolve(null);
      var st = styles[i++];
      return probeStyle(st, 2500).then(function (ok) {
        if (ok) { callStyle = st; return st; }
        return next();
      });
    }
    return next();
  }

  function rawExec(cmd, timeoutMs) {
    return new Promise(function (resolve, reject) {
      if (!bridgeObj) { reject(new Error('no bridge')); return; }
      var name = '__mm_cb_' + (++cbSeq);
      var done = false;
      var timer = null;
      function cleanup() {
        try { delete window[name]; } catch (e) { window[name] = undefined; }
      }
      function finish(errno, stdout, stderr) {
        if (done) return;
        done = true;
        if (timer) clearTimeout(timer);
        cleanup();
        resolve({ errno: Number(errno) || 0, stdout: stdout || '', stderr: stderr || '' });
      }
      window[name] = finish;
      timer = setTimeout(function () {
        if (done) return;
        done = true;
        // The bridge may call the callback after the timeout; keep a no-op
        // stub so a late call does not throw on an undefined function.
        window[name] = function () {};
        reject(new Error('timeout'));
      }, timeoutMs || 10000);
      function attach(ret) {
        if (ret && typeof ret.then === 'function') {
          ret.then(function (res) {
            if (done) return;
            if (typeof res === 'string') finish(0, res, '');
            else if (res && typeof res === 'object') {
              finish(res.errno != null ? res.errno : res.code, res.stdout, res.stderr);
            } else finish(0, '', '');
          }).catch(function (err) {
            if (done) return;
            done = true;
            clearTimeout(timer);
            cleanup();
            reject(err);
          });
        } else if (typeof ret === 'string') {
          finish(0, ret, '');
        }
      }
      try {
        attach(tryExec(callStyle || 'ksu3', cmd, name));
      } catch (e) {
        try {
          attach(tryExec(callStyle === 'ksu3' ? 'ksu2' : 'ksu3', cmd, name));
        } catch (e2) {
          if (done) return;
          done = true;
          clearTimeout(timer);
          cleanup();
          reject(e2);
        }
      }
    });
  }

  function run(cmd, timeoutMs) {
    return rawExec(cmd, timeoutMs).then(function (r) {
      if (r.errno !== 0) {
        throw new Error((r.stderr || r.stdout || ('exit ' + r.errno)).trim());
      }
      return r.stdout;
    });
  }

  function hasBridge() {
    return !!bridgeObj && !!callStyle;
  }

  function modDir() {
    if (modDirCache) return Promise.resolve(modDirCache);
    if (!bridgeObj) {
      modDirCache = DEFAULT_MOD_DIR;
      return Promise.resolve(modDirCache);
    }
    var cands = [];
    if (typeof bridgeObj.moduleInfo === 'function') {
      try {
        var info = JSON.parse(bridgeObj.moduleInfo());
        if (info && info.moduleDir) cands.push(info.moduleDir);
      } catch (e) { /* ignore */ }
    }
    cands.push(DEFAULT_MOD_DIR, MOD_UPDATE_DIR);
    var seen = {};
    var list = cands.filter(function (c) {
      if (!c || seen[c]) return false;
      seen[c] = 1;
      return true;
    });
    var i = 0;
    function next() {
      if (i >= list.length) {
        modDirCache = DEFAULT_MOD_DIR;
        return Promise.resolve(modDirCache);
      }
      var c = list[i++];
      return rawExec('[ -f ' + shQuote(c + '/module.prop') + ' ] && echo yes', 5000).then(function (r) {
        if (String(r.stdout || '').indexOf('yes') !== -1) {
          modDirCache = c;
          return c;
        }
        return next();
      }).catch(function () { return next(); });
    }
    return next();
  }

  function toast(message, kind) {
    var el = document.getElementById('mm-toast');
    if (!el) return;
    el.textContent = message;
    el.className = 'mm-toast show' + (kind ? ' ' + kind : '');
    clearTimeout(toast._timer);
    toast._timer = setTimeout(function () { el.className = 'mm-toast'; }, 3000);
  }

  function t(key) {
    var table = SHELL_I18N[lang] || SHELL_I18N.ru;
    return table[key] || SHELL_I18N.ru[key] || key;
  }

  var booted = false;

  function register(name, api) {
    panels[name] = api || {};
    if (booted && typeof panels[name].init === 'function') {
      try { panels[name].init(); } catch (e) { /* ignore */ }
      if (typeof panels[name].setLang === 'function') {
        try { panels[name].setLang(lang); } catch (e) { /* ignore */ }
      }
    }
  }

  function panelShow(name) {
    var api = panels[name];
    if (api && typeof api.onShow === 'function') {
      try { api.onShow(); } catch (e) { /* ignore */ }
    }
  }

  function updateBridgeWarning() {
    var warn = document.getElementById('mm-bridge-warning');
    if (!warn) return;
    var ok = hasBridge();
    warn.hidden = ok;
    warn.textContent = ok ? '' : t('noBridge');
  }

  function setLang(next) {
    if (next !== 'ru' && next !== 'en') next = 'ru';
    lang = next;
    try { localStorage.setItem(LANG_KEY, lang); } catch (e) { /* ignore */ }
    document.documentElement.lang = lang;
    var nodes = document.querySelectorAll('[data-i18n]');
    Array.prototype.forEach.call(nodes, function (el) {
      var key = el.getAttribute('data-i18n');
      var value = t(key);
      if (value != null) el.textContent = value;
    });
    var langButtons = document.querySelectorAll('[data-lang]');
    Array.prototype.forEach.call(langButtons, function (b) {
      b.classList.toggle('active', b.getAttribute('data-lang') === lang);
    });
    Object.keys(panels).forEach(function (name) {
      if (typeof panels[name].setLang === 'function') {
        try { panels[name].setLang(lang); } catch (e) { /* ignore */ }
      }
    });
    updateBridgeWarning();
  }

  function showPanel(name) {
    var sections = Array.prototype.slice.call(document.querySelectorAll('.mm-panel'));
    sections.forEach(function (sec) { sec.hidden = sec.id !== 'panel-' + name; });
    var back = document.getElementById('mm-back');
    if (back) back.hidden = (name === 'home');
    var bottom = document.getElementById('mm-bottom');
    if (bottom) bottom.hidden = (name === 'logs');
    panelShow(name);
  }

  function initNav() {
    Array.prototype.forEach.call(document.querySelectorAll('[data-panel]'), function (el) {
      el.addEventListener('click', function () {
        showPanel(el.getAttribute('data-panel'));
      });
    });
    var back = document.getElementById('mm-back');
    if (back) back.addEventListener('click', function () { showPanel('home'); });
    var logs = document.getElementById('mm-logs');
    if (logs) logs.addEventListener('click', function () { showPanel('logs'); });
    showPanel('home');
  }

  function setFooter(version) {
    var el = document.getElementById('mm-footer');
    if (!el) return;
    el.textContent = 'Modules Magisk' + (version ? ' \u00b7 ' + version : '') + ' \u00b7 MIT';
  }

  function init() {
    bridgeObj = bridgeObject();
    var ready = bridgeObj ? detectStyle() : Promise.resolve(null);
    return ready.then(function () {
      return modDir();
    }).catch(function () {
      return DEFAULT_MOD_DIR;
    }).then(function (md) {
      if (hasBridge()) {
        rawExec("sed -n 's/^version=//p' " + shQuote(md + '/module.prop'), 8000).then(function (r) {
          setFooter(String(r.stdout || '').trim());
        }).catch(function () { setFooter(''); });
      } else {
        setFooter('');
      }
      updateBridgeWarning();
      Object.keys(panels).forEach(function (name) {
        if (typeof panels[name].init === 'function') {
          try { panels[name].init(); } catch (e) { /* ignore */ }
        }
      });
      booted = true;
    });
  }

  function boot() {
    try {
      var saved = localStorage.getItem(LANG_KEY);
      if (saved === 'ru' || saved === 'en') lang = saved;
    } catch (e) { /* ignore */ }
    initNav();
    var confirmOk = document.getElementById('mm-confirm-ok');
    var confirmCancel = document.getElementById('mm-confirm-cancel');
    var confirmModal = document.getElementById('mm-confirm');
    if (confirmOk) confirmOk.addEventListener('click', function () { closeConfirm(true); });
    if (confirmCancel) confirmCancel.addEventListener('click', function () { closeConfirm(false); });
    if (confirmModal) {
      confirmModal.addEventListener('click', function (event) {
        if (event.target === confirmModal) closeConfirm(false);
      });
      confirmModal.addEventListener('keydown', function (event) {
        if (event.key === 'Escape') {
          event.preventDefault();
          closeConfirm(false);
          return;
        }
        if (event.key !== 'Tab') return;
        var items = modalFocusables(confirmModal);
        if (!items.length) return;
        var first = items[0];
        var last = items[items.length - 1];
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      });
    }
    var langButtons = document.querySelectorAll('[data-lang]');
    Array.prototype.forEach.call(langButtons, function (b) {
      b.addEventListener('click', function () { setLang(b.getAttribute('data-lang')); });
    });
    setLang(lang);
    init();
  }

  function parseKV(out) {
    var result = {};
    String(out).split(/\r?\n/).forEach(function (line) {
      var at = line.indexOf('=');
      if (at > 0) result[line.slice(0, at)] = line.slice(at + 1);
    });
    return result;
  }

  function setDisabled(ids, value) {
    ids.forEach(function (id) {
      var el = document.getElementById(id);
      if (el) el.disabled = value;
    });
  }

  function legacyCopy(text) {
    var ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    try { document.execCommand('copy'); } catch (e) { /* ignore */ }
    document.body.removeChild(ta);
    return Promise.resolve();
  }

  function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(text).catch(function () { return legacyCopy(text); });
    }
    return legacyCopy(text);
  }

  function prettyName(pkg) {
    var parts = String(pkg || '').split('.');
    var dropFirst = { com: 1, org: 1, net: 1, io: 1, me: 1, co: 1, app: 1, apps: 1 };
    if (parts.length > 1 && dropFirst[parts[0]]) parts.shift();
    parts = parts.filter(function (part) { return part && part !== 'android'; });
    var out = parts.map(function (part) {
      return part.charAt(0).toUpperCase() + part.slice(1);
    }).join(' ');
    return out || pkg;
  }

  function avatarLetter(pkg) {
    var name = prettyName(pkg).replace(/[^A-Za-z0-9А-Яа-я]/g, '');
    return (name.charAt(0) || '?').toUpperCase();
  }

  function avatarColor(pkg) {
    var palette = ['#5b8def', '#8b5cf6', '#ec4899', '#f59e0b', '#10b981', '#06b6d4', '#ef4444', '#64748b'];
    var hash = 0;
    var text = String(pkg || '');
    for (var i = 0; i < text.length; i++) hash = (hash * 31 + text.charCodeAt(i)) >>> 0;
    return palette[hash % palette.length];
  }

  function escHtml(value) {
    return String(value == null ? '' : value).replace(/[&<>"']/g, function (ch) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch];
    });
  }

  function avatarInner(pkg, version) {
    return '<span class="t-avatar-letter">' + escHtml(avatarLetter(pkg)) + '</span>' +
      '<img class="t-icon" src="icons/' + encodeURIComponent(pkg) + '.png?v=' +
      encodeURIComponent(version || '1') + '" alt="" loading="lazy" onerror="this.remove()">';
  }

  function avatarHtml(pkg, version) {
    return '<span class="t-avatar" style="background:' + avatarColor(pkg) + '">' + avatarInner(pkg, version) + '</span>';
  }

  function closeConfirm(value) {
    var modal = document.getElementById('mm-confirm');
    if (modal) modal.hidden = true;
    var back = confirmReturnFocus;
    confirmReturnFocus = null;
    if (back && typeof back.focus === 'function' && document.contains(back)) {
      try { back.focus(); } catch (e) { /* ignore */ }
    }
    if (confirmResolve) {
      var resolve = confirmResolve;
      confirmResolve = null;
      resolve(value);
    }
  }

  function modalFocusables(modal) {
    return Array.prototype.slice
      .call(modal.querySelectorAll('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])'))
      .filter(function (el) { return !el.disabled && el.offsetParent !== null; });
  }

  function confirmDialog(message, okLabel) {
    var modal = document.getElementById('mm-confirm');
    if (!modal) return Promise.resolve(window.confirm(message));
    var text = document.getElementById('mm-confirm-text');
    var ok = document.getElementById('mm-confirm-ok');
    var cancel = document.getElementById('mm-confirm-cancel');
    if (text) text.textContent = message;
    if (ok) ok.textContent = okLabel || t('ok');
    if (cancel) cancel.textContent = t('cancel');
    confirmReturnFocus = document.activeElement;
    modal.hidden = false;
    if (ok) {
      try { ok.focus(); } catch (e) { /* ignore */ }
    }
    return new Promise(function (resolve) {
      // Only one dialog is possible: resolve a pending one with cancel.
      if (confirmResolve) {
        var previous = confirmResolve;
        confirmResolve = null;
        previous(false);
      }
      confirmResolve = resolve;
    });
  }

  window.MM = {
    register: register,
    run: run,
    rawExec: rawExec,
    modDir: modDir,
    hasBridge: hasBridge,
    shQuote: shQuote,
    toast: toast,
    t: t,
    parseKV: parseKV,
    setDisabled: setDisabled,
    copyText: copyText,
    confirm: confirmDialog,
    prettyName: prettyName,
    avatarLetter: avatarLetter,
    avatarColor: avatarColor,
    avatarHtml: avatarHtml,
    avatarInner: avatarInner,
    lang: function () { return lang; },
    setLang: setLang
  };

  if (document.readyState === 'loading' || document.readyState === 'interactive') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    setTimeout(boot, 0);
  }
})();
