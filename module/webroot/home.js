(function () {
  'use strict';

  var I18N = {
    ru: {
      waiting: '…',
      noData: '—',
      domains: 'доменов',
      paused: 'пауза',
      notApplied: 'не применено',
      off: 'выключен',
      noRules: 'нет правил',
      activeUntil: 'активно до {t}',
      at: 'в {t}',
      swap: 'swap {u}/{t} ГБ',
      notAppliedReason: 'не применено: {r}',
      btBlocked: 'AVRCP заблокирован',
      btAllowed: 'AVRCP разрешён',
      btOff: 'выключено',
      btOn: 'BT вкл',
      btOffState: 'BT выкл',
      btUnknownState: 'BT ?',
      apps: 'приложений',
      tasksStatic: 'Фоновые приложения и память',
      debloatStatic: 'Отключение с бэкапом',
      reason_not_configured: 'не настроено',
      reason_unsupported: 'не поддерживается',
      reason_swap_off: 'swap выключен',
      reason_size: 'размер',
      reason_algo: 'алгоритм',
      reason_priority: 'приоритет',
      reason_mem_limit: 'mem_limit',
      reason_vm: 'vm.*',
      reason_swap_on: 'swap включён'
    },
    en: {
      waiting: '…',
      noData: '—',
      domains: 'domains',
      paused: 'paused',
      notApplied: 'not applied',
      off: 'off',
      noRules: 'no rules',
      activeUntil: 'active until {t}',
      at: 'at {t}',
      swap: 'swap {u}/{t} GB',
      notAppliedReason: 'not applied: {r}',
      btBlocked: 'AVRCP blocked',
      btAllowed: 'AVRCP allowed',
      btOff: 'off',
      btOn: 'BT on',
      btOffState: 'BT off',
      btUnknownState: 'BT ?',
      apps: 'apps',
      tasksStatic: 'Background apps and memory',
      debloatStatic: 'Disable with backup',
      reason_not_configured: 'not configured',
      reason_unsupported: 'unsupported',
      reason_swap_off: 'swap is off',
      reason_size: 'size',
      reason_algo: 'algorithm',
      reason_priority: 'priority',
      reason_mem_limit: 'mem_limit',
      reason_vm: 'vm.*',
      reason_swap_on: 'swap is on'
    }
  };

  function tr(lang, key, params) {
    var table = I18N[lang] || I18N.ru;
    var value = table[key] != null ? table[key] : (I18N.ru[key] != null ? I18N.ru[key] : key);
    if (params) {
      Object.keys(params).forEach(function (name) {
        value = value.replace(new RegExp('\\{' + name + '\\}', 'g'), params[name]);
      });
    }
    return value;
  }

  function chip(text, tone) {
    return { text: text, tone: tone || '' };
  }

  function num(value) {
    var n = Number(value);
    return isFinite(n) ? n : 0;
  }

  function gigabytes(mb) {
    return (num(mb) / 1024).toFixed(1);
  }

  function reasonLabel(lang, reason) {
    if (!reason) return tr(lang, 'noData');
    var key = 'reason_' + reason;
    var table = I18N[lang] || I18N.ru;
    if (table[key] != null || I18N.ru[key] != null) return tr(lang, key);
    return reason;
  }

  function buildHomeChips(statuses, lang) {
    var s = statuses || {};
    var out = {};

    if (s.hosts === undefined) {
      out.hosts = chip(tr(lang, 'waiting'));
    } else if (!s.hosts) {
      out.hosts = chip(tr(lang, 'noData'), 'warn');
    } else {
      var h = s.hosts;
      var parts = [(num(h.blocked) + num(h.mapped) + num(h.subs_domains)) + ' ' + tr(lang, 'domains')];
      var hostsTone = '';
      if (num(h.paused) === 1) {
        parts.push(tr(lang, 'paused'));
        hostsTone = 'warn';
      }
      if (num(h.live) === 0) {
        parts.push(tr(lang, 'notApplied'));
        hostsTone = 'warn';
      } else if (!hostsTone) {
        hostsTone = 'on';
      }
      out.hosts = chip(parts.join(' · '), hostsTone);
    }

    if (s.notif === undefined) {
      out.notifications = chip(tr(lang, 'waiting'));
    } else if (!s.notif) {
      out.notifications = chip(tr(lang, 'noData'), 'warn');
    } else {
      var nf = s.notif;
      if (nf.enabled === '0') {
        out.notifications = chip(tr(lang, 'off'), 'off');
      } else if (!nf.next_kind || nf.next_kind === 'none') {
        out.notifications = chip(tr(lang, 'noRules'), 'off');
      } else if (nf.active === '1' && nf.next_kind === 'end') {
        out.notifications = chip(tr(lang, 'activeUntil', { t: nf.next_at || tr(lang, 'noData') }), 'on');
      } else {
        out.notifications = chip(tr(lang, 'at', { t: nf.next_at || tr(lang, 'noData') }));
      }
    }

    if (s.zram === undefined) {
      out.zram = chip(tr(lang, 'waiting'));
    } else if (!s.zram) {
      out.zram = chip(tr(lang, 'noData'), 'warn');
    } else {
      var z = s.zram;
      if (z.enabled !== 'true') {
        out.zram = chip(tr(lang, 'off'), 'off');
      } else if (z.applied === '1') {
        out.zram = chip(tr(lang, 'swap', { u: gigabytes(z.swap_used_mb), t: gigabytes(z.swap_total_mb) }), 'on');
      } else {
        out.zram = chip(tr(lang, 'notAppliedReason', { r: reasonLabel(lang, z.applied_reason) }), 'warn');
      }
    }

    if (s.bt === undefined) {
      out.bluetooth = chip(tr(lang, 'waiting'));
    } else if (!s.bt) {
      out.bluetooth = chip(tr(lang, 'noData'), 'warn');
    } else {
      var b = s.bt;
      var btState = b.bt_state === 'on' ? tr(lang, 'btOn') : (b.bt_state === 'off' ? tr(lang, 'btOffState') : tr(lang, 'btUnknownState'));
      var blocked = b.prop_value === 'false' && b.new_prop_value === 'false';
      if (b.enabled !== 'true') {
        out.bluetooth = chip(tr(lang, 'btOff') + ' · ' + btState, 'off');
      } else if (blocked) {
        out.bluetooth = chip(tr(lang, 'btBlocked') + ' · ' + btState, 'on');
      } else {
        out.bluetooth = chip(tr(lang, 'btAllowed') + ' · ' + btState);
      }
    }

    if (s.tasks === undefined) {
      out.tasks = chip(tr(lang, 'waiting'));
    } else if (!s.tasks) {
      out.tasks = chip(tr(lang, 'tasksStatic'));
    } else {
      out.tasks = chip(num(s.tasks.count) + ' ' + tr(lang, 'apps') + ' · ' + (s.tasks.at || tr(lang, 'noData')));
    }

    out.debloat = chip(tr(lang, 'debloatStatic'));
    return out;
  }

  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined' && module.exports) {
      module.exports = { buildHomeChips: buildHomeChips };
    }
    return;
  }

  var CACHE_PREFIX = 'modules_magisk_tasks_v3_';
  var REFRESH_MS = 30000;
  var TIMEOUT_MS = 10000;
  var CHIP_IDS = {
    hosts: 'home-chip-hosts',
    notifications: 'home-chip-notifications',
    tasks: 'home-chip-tasks',
    zram: 'home-chip-zram',
    bluetooth: 'home-chip-bluetooth',
    debloat: 'home-chip-debloat'
  };

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    inited: false,
    lastAt: 0,
    pending: null,
    statuses: {}
  };

  function pad2(value) {
    return (value < 10 ? '0' : '') + value;
  }

  function clock(ts) {
    var date = new Date(Number(ts));
    if (isNaN(date.getTime())) return '';
    return pad2(date.getHours()) + ':' + pad2(date.getMinutes());
  }

  function readTasksCache() {
    var modes = ['processes', 'autostart'];
    for (var i = 0; i < modes.length; i++) {
      try {
        var raw = localStorage.getItem(CACHE_PREFIX + modes[i]);
        if (!raw) continue;
        var data = JSON.parse(raw);
        if (!data || !data.ts || !Array.isArray(data.apps)) continue;
        return { count: data.apps.length, at: clock(data.ts) };
      } catch (e) { /* ignore */ }
    }
    return null;
  }

  function renderChips() {
    var chips = buildHomeChips(state.statuses, state.lang);
    Object.keys(chips).forEach(function (name) {
      var el = document.getElementById(CHIP_IDS[name]);
      if (!el) return;
      el.textContent = chips[name].text;
      el.className = 'home-chip' + (chips[name].tone ? ' ' + chips[name].tone : '');
    });
  }

  function parseJson(out) {
    try {
      return JSON.parse(String(out).trim());
    } catch (e) {
      return null;
    }
  }

  function load(cmd, parse) {
    return MM.run(cmd, TIMEOUT_MS).then(parse).catch(function () { return null; });
  }

  function refresh(force) {
    if (!state.bridge) return Promise.resolve();
    if (!force && Date.now() - state.lastAt < REFRESH_MS) return Promise.resolve();
    if (state.pending) return state.pending;
    var md = state.modDir;
    var hosts = load('sh ' + MM.shQuote(md + '/bin/hostsctl') + ' status', parseJson);
    var notif = load('sh ' + MM.shQuote(md + '/bin/notif-ctl.sh') + ' status 2>&1', MM.parseKV);
    var zram = load('sh ' + MM.shQuote(md + '/bin/zramctl') + ' status', MM.parseKV);
    var bt = load('sh ' + MM.shQuote(md + '/bin/btctl') + ' status 2>&1', MM.parseKV);
    state.pending = Promise.all([hosts, notif, zram, bt]).then(function (res) {
      state.statuses = {
        hosts: res[0],
        notif: res[1],
        zram: res[2],
        bt: res[3],
        tasks: readTasksCache()
      };
      state.lastAt = Date.now();
      state.pending = null;
      renderChips();
    }, function () {
      state.pending = null;
    });
    return state.pending;
  }

  function init() {
    state.bridge = MM.hasBridge();
    renderChips();
    if (!state.bridge) return;
    MM.modDir().then(function (md) {
      state.modDir = md;
      if (!state.inited) {
        state.inited = true;
        return refresh(true);
      }
      return null;
    });
  }

  function onShow() {
    refresh(false);
  }

  function setLang(lang) {
    state.lang = lang === 'en' ? 'en' : 'ru';
    renderChips();
  }

  MM.register('home', { init: init, onShow: onShow, setLang: setLang });
})();
