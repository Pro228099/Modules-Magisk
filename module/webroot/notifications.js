(function () {
  'use strict';

  var CFG_DIR = '/data/adb/modules_magisk/notifications';

  var I18N = {
    ru: {
      moduleEnabled: 'Модуль включён',
      moduleEnabledHint: 'Выключите, чтобы планировщик не менял DND и звонок.',
      moduleOn: 'Модуль включён',
      moduleOffToast: 'Модуль выключен',
      moduleOffStatus: 'Модуль выключен',
      oldModuleWarning: 'Найден старый модуль notifications_scheduler. Удалите его в менеджере, иначе DND может дёргаться.',
      logTitle: 'Лог',
      refreshLog: 'Обновить',
      logEmpty: '(лог пуст)',
      status: 'Статус',
      active: 'Активно',
      inactive: 'Не активно',
      waiting: 'Ожидание',
      running: 'Действует правил: {n}',
      currentDnd: 'Не беспокоить',
      currentRinger: 'Звонок',
      nextSwitch: 'Следующее',
      today: 'Сегодня',
      tomorrow: 'Завтра',
      turnOn: 'включение',
      turnOff: 'выключение',
      rules: 'Правила',
      addRule: 'Добавить правило',
      empty: 'Нет правил. Добавьте первое расписание.',
      ruleN: 'Правило {n}',
      from: 'С',
      to: 'До',
      modeLabel: 'Режим',
      modeDontChange: 'Не менять',
      modeSound: 'Звук',
      modeVibrate: 'Вибрация',
      modeSilent: 'Беззвучно',
      modeDndPriority: 'Приоритетные',
      modeDndAlarms: 'Только будильники',
      modeDndNone: 'Полная тишина',
      dndOff: 'Не менять',
      dndPriority: 'Приоритетные',
      dndNone: 'Полная тишина',
      dndAlarms: 'Только будильники',
      ringerOff: 'Не менять',
      ringerSilent: 'Беззвучно',
      ringerVibrate: 'Вибрация',
      restoreTitle: 'Восстанавливать прежний режим',
      restoreHint: 'После окончания расписания вернуть DND и звонок как было.',
      restoreModeLabel: 'Состояние после расписания',
      restoreModeBaseline: 'Как было',
      restoreModeSound: 'Со звуком',
      restoreModeVibrate: 'Вибрация',
      restoreModeSilent: 'Беззвучно',
      restoreModePriority: 'Приоритетные',
      restoreModeTotal: 'Полная тишина',
      save: 'Сохранить',
      saved: 'Сохранено',
      saveFailed: 'Не удалось сохранить',
      unsaved: 'Есть несохранённые изменения',
      delete: 'Удалить',
      noBridge: 'Нет root-моста: настройки не сохранятся.',
      noBridgeShort: 'Нет доступа',
      loadFailed: 'Не удалось прочитать конфигурацию',
      statusFailed: 'Не удалось получить статус',
      validateDays: 'У каждого правила должен быть хотя бы один день.',
      validateTime: 'Проверьте время в правиле {n}.',
      dndStateOff: 'Выкл',
      dndStatePriority: 'Приоритет',
      dndStateNone: 'Тишина',
      dndStateAlarms: 'Будильники',
      ringerStateSilent: 'Беззвучно',
      ringerStateVibrate: 'Вибрация',
      ringerStateNormal: 'Обычный',
      unknown: '—',
      nextNone: 'Нет включённых правил',
      version: 'Версия',
      busy: 'Сохранение…',
      saveToEnable: 'Нажмите «Сохранить», чтобы включить расписание.'
    },
    en: {
      moduleEnabled: 'Module enabled',
      moduleEnabledHint: 'Turn off to stop the scheduler from changing DND and ringer.',
      moduleOn: 'Module enabled',
      moduleOffToast: 'Module disabled',
      moduleOffStatus: 'Module disabled',
      oldModuleWarning: 'The old notifications_scheduler module is still installed. Remove it in the manager, otherwise DND may flip back and forth.',
      logTitle: 'Log',
      refreshLog: 'Refresh',
      logEmpty: '(log is empty)',
      status: 'Status',
      active: 'Active',
      inactive: 'Inactive',
      waiting: 'Waiting',
      running: 'Active rules: {n}',
      currentDnd: 'Do Not Disturb',
      currentRinger: 'Ringer',
      nextSwitch: 'Next',
      today: 'Today',
      tomorrow: 'Tomorrow',
      turnOn: 'turn on',
      turnOff: 'turn off',
      rules: 'Rules',
      addRule: 'Add rule',
      empty: 'No rules yet. Add your first schedule.',
      ruleN: 'Rule {n}',
      from: 'From',
      to: 'To',
      modeLabel: 'Mode',
      modeDontChange: "Don't change",
      modeSound: 'Sound',
      modeVibrate: 'Vibrate',
      modeSilent: 'Silent',
      modeDndPriority: 'Priority',
      modeDndAlarms: 'Alarms only',
      modeDndNone: 'Total silence',
      dndOff: "Don't change",
      dndPriority: 'Priority',
      dndNone: 'Total silence',
      dndAlarms: 'Alarms only',
      ringerOff: "Don't change",
      ringerSilent: 'Silent',
      ringerVibrate: 'Vibrate',
      restoreTitle: 'Restore previous mode',
      restoreHint: 'After the schedule ends, restore DND and ringer as they were.',
      restoreModeLabel: 'State after schedule',
      restoreModeBaseline: 'As before',
      restoreModeSound: 'With sound',
      restoreModeVibrate: 'Vibrate',
      restoreModeSilent: 'Silent',
      restoreModePriority: 'Priority',
      restoreModeTotal: 'Total silence',
      save: 'Save',
      saved: 'Saved',
      saveFailed: 'Failed to save',
      unsaved: 'Unsaved changes',
      delete: 'Delete',
      noBridge: 'No root bridge: settings cannot be saved.',
      noBridgeShort: 'No access',
      loadFailed: 'Could not read configuration',
      statusFailed: 'Could not read status',
      validateDays: 'Each rule needs at least one day.',
      validateTime: 'Check the time in rule {n}.',
      dndStateOff: 'Off',
      dndStatePriority: 'Priority',
      dndStateNone: 'Silent',
      dndStateAlarms: 'Alarms',
      ringerStateSilent: 'Silent',
      ringerStateVibrate: 'Vibrate',
      ringerStateNormal: 'Normal',
      unknown: '—',
      nextNone: 'No enabled rules',
      version: 'Version',
      busy: 'Saving…',
      saveToEnable: 'Press Save to enable the schedule.'
    }
  };

  var DAY_NAMES = {
    ru: ['Пн', 'Вт', 'Ср', 'Чт', 'Пт', 'Сб', 'Вс'],
    en: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
  };

  var state = {
    lang: 'ru',
    restore: true,
    restoreMode: 'baseline',
    enabled: true,
    rules: [],
    dirty: false,
    busy: false,
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    status: null,
    statusError: false,
    noConfig: false,
    refreshing: false,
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

  function esc(value) {
    return String(value).replace(/[&<>"']/g, function (ch) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch];
    });
  }

  function validTime(value) {
    return /^([01]\d|2[0-3]):[0-5]\d$/.test(value);
  }

  function dayShort() {
    return DAY_NAMES[state.lang] || DAY_NAMES.ru;
  }

  function isoDay(date) {
    var day = date.getDay();
    return day === 0 ? 7 : day;
  }

  function modeToPair(mode) {
    switch (Number(mode)) {
      case 1: return { dnd: 0, ringer: 3 }; // sound
      case 2: return { dnd: 0, ringer: 2 }; // vibrate
      case 3: return { dnd: 0, ringer: 1 }; // silent
      case 4: return { dnd: 1, ringer: 0 }; // DND priority
      case 5: return { dnd: 3, ringer: 0 }; // DND alarms
      case 6: return { dnd: 2, ringer: 0 }; // DND total silence
      default: return { dnd: 0, ringer: 0 };
    }
  }

  function pairToMode(dnd, ringer) {
    if (dnd === 1) return 4;
    if (dnd === 2) return 6;
    if (dnd === 3) return 5;
    if (dnd === 0) {
      if (ringer === 3) return 1;
      if (ringer === 2) return 2;
      if (ringer === 1) return 3;
    }
    return 0;
  }

  function modeLabel(mode) {
    switch (Number(mode)) {
      case 1: return t('modeSound');
      case 2: return t('modeVibrate');
      case 3: return t('modeSilent');
      case 4: return t('modeDndPriority');
      case 5: return t('modeDndAlarms');
      case 6: return t('modeDndNone');
      default: return t('modeDontChange');
    }
  }

  function defaultRule() {
    return { enabled: true, days: [1, 2, 3, 4, 5], start: '23:00', end: '07:00', mode: 6 };
  }

  function parseConfig(text) {
    var parsed = { lang: 'ru', restore: true, restoreMode: 'baseline', enabled: true, rules: [] };
    text.split(/\r?\n/).forEach(function (line) {
      line = line.trim();
      if (!line || line.charAt(0) === '#') return;
      if (line.indexOf('lang=') === 0) {
        var lang = line.slice(5);
        if (lang === 'ru' || lang === 'en') parsed.lang = lang;
      } else if (line.indexOf('restore=') === 0) {
        parsed.restore = line.slice(8) !== '0';
      } else if (line.indexOf('restore_mode=') === 0) {
        var restoreMode = line.slice(13);
        if (['baseline', 'sound', 'vibrate', 'silent', 'priority', 'total'].indexOf(restoreMode) >= 0) {
          parsed.restoreMode = restoreMode;
        }
      } else if (line.indexOf('enabled=') === 0) {
        parsed.enabled = line.slice(8) !== '0';
      } else if (line.indexOf('rule=') === 0) {
        var parts = line.slice(5).split('|');
        if (parts.length !== 5 && parts.length !== 6) return;
        var days = parts[1].split(',').map(Number).filter(function (d) { return d >= 1 && d <= 7; });
        days = days.filter(function (d, i) { return days.indexOf(d) === i; }).sort(function (a, b) { return a - b; });
        if (!days.length || !validTime(parts[2]) || !validTime(parts[3])) return;
        if (parts[0] !== '0' && parts[0] !== '1') return;
        var mode;
        if (parts.length === 5) {
          mode = Number(parts[4]);
          if ([0, 1, 2, 3, 4, 5, 6].indexOf(mode) < 0) return;
        } else {
          var dnd = Number(parts[4]);
          var ringer = Number(parts[5]);
          if ([0, 1, 2, 3].indexOf(dnd) < 0 || [0, 1, 2, 3].indexOf(ringer) < 0) return;
          mode = pairToMode(dnd, ringer);
        }
        // The old "sound" and "alarms only" presets were removed from the UI.
        // Keep old configs valid: sound -> don't change, alarms -> priority.
        if (mode === 1) mode = 0;
        else if (mode === 5) mode = 4;
        parsed.rules.push({
          enabled: parts[0] === '1',
          days: days,
          start: parts[2],
          end: parts[3],
          mode: mode
        });
      }
    });
    return parsed;
  }

  function serialize(source) {
    var cfg = source || state;
    var lines = ['# modules_magisk notifications v1'];
    lines.push('enabled=' + (cfg.enabled ? 1 : 0));
    lines.push('lang=' + cfg.lang);
    lines.push('restore=' + (cfg.restore ? 1 : 0));
    lines.push('restore_mode=' + (cfg.restoreMode || 'baseline'));
    cfg.rules.forEach(function (rule) {
      var pair = modeToPair(rule.mode);
      lines.push('rule=' + [rule.enabled ? 1 : 0, rule.days.join(','), rule.start, rule.end, pair.dnd, pair.ringer].join('|'));
    });
    return lines.join('\n') + '\n';
  }

  function rulesFromParsed(parsed, hasConfig) {
    if (!hasConfig) return [defaultRule()];
    return parsed.rules;
  }

  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined' && module.exports) {
      module.exports = {
        parseConfig: parseConfig,
        serialize: serialize,
        modeToPair: modeToPair,
        pairToMode: pairToMode,
        modeChoices: modeChoices,
        rulesFromParsed: rulesFromParsed,
        computeNext: computeNext
      };
    }
    return;
  }

  function markDirty() {
    state.dirty = true;
    updateDirty();
  }

  function updateDirty() {
    var dirty = document.getElementById('n-dirty');
    var save = document.getElementById('n-save');
    if (dirty) dirty.hidden = !state.dirty;
    if (save) {
      save.disabled = !state.bridge || state.busy;
      save.textContent = state.busy ? t('busy') : t('save');
    }
  }

  function updateRestoreModeState() {
    var select = document.getElementById('n-restore-mode');
    if (select) select.disabled = !state.restore || state.busy;
  }

  function setBusy(value) {
    state.busy = value;
    updateDirty();
    ['n-enabled', 'n-restore', 'n-addRule', 'n-log-refresh'].forEach(function (id) {
      var el = document.getElementById(id);
      if (el) el.disabled = value;
    });
    Array.prototype.forEach.call(
      document.querySelectorAll('#n-rules input, #n-rules select, #n-rules button'),
      function (el) { el.disabled = value; }
    );
    updateRestoreModeState();
  }

  function dndLabel(value) {
    switch (String(value)) {
      case '1': return t('dndStatePriority');
      case '2': return t('dndStateNone');
      case '3': return t('dndStateAlarms');
      default: return t('dndStateOff');
    }
  }

  function ringerLabel(value) {
    switch (String(value)) {
      case '0': return t('ringerStateSilent');
      case '1': return t('ringerStateVibrate');
      case '2': return t('ringerStateNormal');
      default: return t('unknown');
    }
  }

  function modeChoices() {
    return [
      [0, 'modeDontChange'],
      [2, 'modeVibrate'],
      [3, 'modeSilent'],
      [4, 'modeDndPriority'],
      [6, 'modeDndNone']
    ];
  }

  function modeOptions(selected) {
    return modeChoices().map(function (item) {
      return '<option value="' + item[0] + '"' + (Number(selected) === item[0] ? ' selected' : '') + '>' + esc(t(item[1])) + '</option>';
    }).join('');
  }

  function renderRules() {
    var wrap = document.getElementById('n-rules');
    if (!wrap) return;
    wrap.innerHTML = '';
    state.rules.forEach(function (rule, index) {
      var el = document.createElement('article');
      el.className = 'rule' + (rule.enabled ? '' : ' is-off');
      el.dataset.index = String(index);
      el.innerHTML =
        '<div class="rule-head">' +
          '<label class="switch-row compact">' +
            '<input type="checkbox" class="rule-enabled"' + (rule.enabled ? ' checked' : '') + '>' +
            '<span class="switch" aria-hidden="true"></span>' +
            '<span class="rule-title">' + esc(t('ruleN', { n: index + 1 })) + '</span>' +
          '</label>' +
          '<button type="button" class="icon-btn delete" title="' + esc(t('delete')) + '" aria-label="' + esc(t('delete')) + '">' +
            '<svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"></path><path d="M8 6V4h8v2"></path><path d="M19 6l-1 14H6L5 6"></path><path d="M10 11v6"></path><path d="M14 11v6"></path></svg>' +
          '</button>' +
        '</div>' +
        '<div class="days">' +
          [1, 2, 3, 4, 5, 6, 7].map(function (day) {
            var on = rule.days.indexOf(day) >= 0;
            return '<button type="button" class="day' + (on ? ' active' : '') + '" data-day="' + day + '" aria-pressed="' + (on ? 'true' : 'false') + '">' + esc(dayShort()[day - 1]) + '</button>';
          }).join('') +
        '</div>' +
        '<div class="time-row">' +
          '<label class="field"><span>' + esc(t('from')) + '</span><input type="time" class="start" value="' + esc(rule.start) + '"></label>' +
          '<span class="dash">—</span>' +
          '<label class="field"><span>' + esc(t('to')) + '</span><input type="time" class="end" value="' + esc(rule.end) + '"></label>' +
        '</div>' +
        '<div class="actions-grid single">' +
          '<label class="field"><span>' + esc(t('modeLabel')) + '</span><select class="mode">' + modeOptions(rule.mode) + '</select></label>' +
        '</div>';
      wrap.appendChild(el);
    });
    var empty = document.getElementById('n-emptyState');
    if (empty) empty.hidden = state.rules.length > 0;
  }

  function ruleActiveAt(rule, date) {
    var day = isoDay(date);
    var nowMin = date.getHours() * 60 + date.getMinutes();
    var start = rule.start.split(':').map(Number);
    var end = rule.end.split(':').map(Number);
    var s = start[0] * 60 + start[1];
    var e = end[0] * 60 + end[1];
    if (s === e) return rule.days.indexOf(day) >= 0;
    if (s < e) return rule.days.indexOf(day) >= 0 && nowMin >= s && nowMin < e;
    var prev = day === 1 ? 7 : day - 1;
    return (rule.days.indexOf(day) >= 0 && nowMin >= s) || (rule.days.indexOf(prev) >= 0 && nowMin < e);
  }

  function dateAt(base, offset, hhmm) {
    var d = new Date(base);
    d.setDate(d.getDate() + offset);
    var parts = hhmm.split(':').map(Number);
    d.setHours(parts[0], parts[1], 0, 0);
    return d;
  }

  function computeNext(rules, now) {
    rules = rules || state.rules;
    now = now || new Date();
    var best = null;
    rules.forEach(function (rule, index) {
      if (!rule.enabled || !rule.days.length || !validTime(rule.start) || !validTime(rule.end)) return;
      var startParts = rule.start.split(':').map(Number);
      var endParts = rule.end.split(':').map(Number);
      var s = startParts[0] * 60 + startParts[1];
      var e = endParts[0] * 60 + endParts[1];
      var candidate = null;
      if (ruleActiveAt(rule, now)) {
        var endDate;
        // start == end means "the whole day": it ends at the next midnight.
        if (s === e) endDate = dateAt(now, 1, '00:00');
        else if (s < e) endDate = dateAt(now, 0, rule.end);
        else if (now.getHours() * 60 + now.getMinutes() >= s) endDate = dateAt(now, 1, rule.end);
        else endDate = dateAt(now, 0, rule.end);
        if (endDate > now) candidate = { date: endDate, kind: 'off', rule: index };
      } else {
        for (var offset = 0; offset <= 7; offset++) {
          var startDate = dateAt(now, offset, rule.start);
          if (startDate <= now) continue;
          if (rule.days.indexOf(isoDay(startDate)) < 0) continue;
          candidate = { date: startDate, kind: 'on', rule: index };
          break;
        }
      }
      if (candidate && (!best || candidate.date < best.date)) best = candidate;
    });
    return best;
  }

  function pad2(value) {
    return (value < 10 ? '0' : '') + value;
  }

  function fmtNext(date) {
    var now = new Date();
    var tomorrow = new Date(now);
    tomorrow.setDate(now.getDate() + 1);
    var hh = pad2(date.getHours()) + ':' + pad2(date.getMinutes());
    if (date.toDateString() === now.toDateString()) return t('today') + ' ' + hh;
    if (date.toDateString() === tomorrow.toDateString()) return t('tomorrow') + ' ' + hh;
    return dayShort()[isoDay(date) - 1] + ' ' + hh;
  }

  function renderStatus() {
    var status = state.status;
    var pill = document.getElementById('n-statusPill');
    var statusValue = document.getElementById('n-statusValue');
    var currentDnd = document.getElementById('n-currentDnd');
    var currentRinger = document.getElementById('n-currentRinger');
    var versionLine = document.getElementById('n-versionLine');
    var nextSwitch = document.getElementById('n-nextSwitch');
    var nextHint = document.getElementById('n-nextHint');

    if (!status) {
      if (pill) { pill.textContent = state.bridge ? t('unknown') : '—'; pill.className = 'pill'; }
      if (statusValue) statusValue.textContent = state.bridge ? (state.statusError ? t('statusFailed') : t('waiting')) : t('noBridgeShort');
      if (currentDnd) currentDnd.textContent = '—';
      if (currentRinger) currentRinger.textContent = '—';
      if (versionLine) versionLine.textContent = '—';
    } else {
      var active = status.active === '1';
      if (pill) {
        pill.textContent = active ? t('active') : t('inactive');
        pill.className = 'pill ' + (active ? 'on' : 'off');
      }
      if (statusValue) statusValue.textContent = active ? t('running', { n: status.active_rules || '0' }) : t('waiting');
      if (currentDnd) currentDnd.textContent = dndLabel(status.dnd);
      if (currentRinger) currentRinger.textContent = ringerLabel(status.ringer);
      if (versionLine) versionLine.textContent = t('version') + ' ' + (status.version || '—');
    }

    var oldWarn = document.getElementById('n-old-warning');
    if (oldWarn) {
      var oldModule = !!status && status.old_module === '1';
      oldWarn.hidden = !oldModule;
      oldWarn.textContent = oldModule ? t('oldModuleWarning') : '';
    }

    if (!state.enabled) {
      if (statusValue) statusValue.textContent = t('moduleOffStatus');
      if (pill) { pill.textContent = t('inactive'); pill.className = 'pill off'; }
    }

    var next = computeNext();
    if (next) {
      if (nextSwitch) nextSwitch.textContent = fmtNext(next.date);
      if (nextHint) {
        var nextRule = state.rules[next.rule];
        var modeText = nextRule ? modeLabel(nextRule.mode) : '';
        nextHint.textContent = (next.kind === 'on' ? t('turnOn') : t('turnOff')) + ' · ' + t('ruleN', { n: next.rule + 1 }) + (modeText ? ' · ' + modeText : '');
      }
    } else {
      if (nextSwitch) nextSwitch.textContent = '—';
      if (nextHint) nextHint.textContent = t('nextNone');
    }
    if (state.noConfig && nextHint) nextHint.textContent = t('saveToEnable');
  }

  function applyI18n() {
    var root = document.getElementById('panel-notifications');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-n]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-n'));
    });
    var restore = document.getElementById('n-restore');
    if (restore) restore.checked = state.restore;
    var restoreMode = document.getElementById('n-restore-mode');
    if (restoreMode) restoreMode.value = state.restoreMode;
    var enabled = document.getElementById('n-enabled');
    if (enabled) enabled.checked = state.enabled;
    updateRestoreModeState();
    updateDirty();
  }

  function validate() {
    for (var i = 0; i < state.rules.length; i++) {
      var rule = state.rules[i];
      if (!rule.days.length) { MM.toast(t('validateDays'), 'err'); return false; }
      if (!validTime(rule.start) || !validTime(rule.end) || rule.start === rule.end) {
        MM.toast(t('validateTime', { n: i + 1 }), 'err');
        return false;
      }
    }
    return true;
  }

  function save() {
    if (!state.bridge) { MM.toast(t('noBridge'), 'err'); return; }
    if (!validate()) return;
    var text = serialize();
    var b64;
    try { b64 = btoa(text); }
    catch (e) { MM.toast(t('saveFailed') + ': ' + e.message, 'err'); return; }
    var cfg = CFG_DIR + '/config';
    var cmd = "mkdir -p '" + CFG_DIR + "' && printf %s '" + b64 + "' | base64 -d > '" + CFG_DIR + "/config.tmp' && mv '" + CFG_DIR + "/config.tmp' '" + cfg + "' && { chmod 600 '" + cfg + "' 2>/dev/null; if grep -q '^enabled=1' '" + cfg + "' && grep -q '^rule=' '" + cfg + "'; then sh '" + state.modDir + "/bin/notif-ctl.sh' enable; else sh '" + state.modDir + "/bin/notif-ctl.sh' tick; fi; }";
    setBusy(true);
    MM.run(cmd, 30000).then(function () {
      state.dirty = false;
      state.noConfig = false;
      MM.toast(t('saved'));
      return refreshStatus();
    }).catch(function (err) {
      MM.toast(t('saveFailed') + ': ' + err.message, 'err');
    }).then(function () {
      setBusy(false);
    });
  }

  function isActive() {
    var panel = document.getElementById('panel-notifications');
    return panel && !panel.hidden;
  }

  function refreshStatus() {
    if (!state.bridge || state.refreshing || document.hidden || !isActive()) return Promise.resolve();
    state.refreshing = true;
    return MM.run("sh '" + state.modDir + "/bin/notif-ctl.sh' status 2>&1", 20000).then(function (out) {
      state.status = MM.parseKV(out);
      state.statusError = false;
    }).catch(function () {
      state.status = null;
      state.statusError = true;
    }).then(function () {
      state.refreshing = false;
      renderStatus();
    });
  }

  function loadConfig() {
    if (!state.bridge) {
      state.rules = [defaultRule()];
      return Promise.resolve();
    }
    return MM.run("if [ -f '" + CFG_DIR + "/config' ]; then cat '" + CFG_DIR + "/config'; else echo '__NSS_NO_CONFIG__'; fi").then(function (out) {
      if (!out || out.trim() === '__NSS_NO_CONFIG__') {
        state.rules = [defaultRule()];
        state.restore = true;
        state.restoreMode = 'baseline';
        state.enabled = true;
        state.noConfig = true;
        return;
      }
      var parsed = parseConfig(out);
      state.noConfig = false;
      state.rules = rulesFromParsed(parsed, true);
      state.restore = parsed.restore;
      state.restoreMode = parsed.restoreMode;
      state.enabled = parsed.enabled;
    }).catch(function (err) {
      state.rules = [defaultRule()];
      state.restoreMode = 'baseline';
      state.enabled = true;
      state.noConfig = true;
      MM.toast(t('loadFailed') + ': ' + err.message, 'err');
    });
  }

  function applyEnabled(enabled) {
    if (!state.bridge) {
      state.enabled = enabled;
      markDirty();
      renderStatus();
      return;
    }
    setBusy(true);
    var cmd = "sh '" + state.modDir + "/bin/notif-ctl.sh' " + (enabled ? 'enable' : 'disable');
    MM.run(cmd, 30000).then(function () {
      state.enabled = enabled;
      MM.toast(enabled ? t('moduleOn') : t('moduleOffToast'));
      return refreshStatus();
    }).catch(function (err) {
      // The ctl already wrote enabled=<attempted value>; keep the UI in sync
      // with the config even when the daemon/restore failed.
      state.enabled = enabled;
      var el = document.getElementById('n-enabled');
      if (el) el.checked = enabled;
      MM.toast(t('saveFailed') + ': ' + err.message, 'err');
      return refreshStatus();
    }).then(function () { setBusy(false); });
  }

  function loadLog() {
    if (!state.bridge) return;
    MM.run("sh '" + state.modDir + "/bin/notif-ctl.sh' log 200 2>&1").then(function (out) {
      var el = document.getElementById('n-log');
      if (el) el.textContent = out && out.trim() ? out : t('logEmpty');
    }).catch(function (err) {
      var el = document.getElementById('n-log');
      if (el) el.textContent = err.message || String(err);
    });
  }

  function bindEvents() {
    document.getElementById('n-log-refresh').addEventListener('click', loadLog);
    document.getElementById('n-enabled').addEventListener('change', function (event) {
      applyEnabled(event.target.checked);
    });
    document.getElementById('n-rules').addEventListener('click', function (event) {
      var ruleEl = event.target.closest('.rule');
      if (!ruleEl) return;
      var index = Number(ruleEl.getAttribute('data-index'));
      var rule = state.rules[index];
      if (!rule) return;
      var dayButton = event.target.closest('.day');
      if (dayButton) {
        var day = Number(dayButton.getAttribute('data-day'));
        var at = rule.days.indexOf(day);
        if (at >= 0) rule.days.splice(at, 1); else rule.days.push(day);
        rule.days.sort(function (a, b) { return a - b; });
        var on = rule.days.indexOf(day) >= 0;
        dayButton.classList.toggle('active', on);
        dayButton.setAttribute('aria-pressed', on ? 'true' : 'false');
        markDirty();
        renderStatus();
        return;
      }
      if (event.target.closest('.delete')) {
        state.rules.splice(index, 1);
        renderRules();
        markDirty();
        renderStatus();
      }
    });

    document.getElementById('n-rules').addEventListener('change', function (event) {
      var ruleEl = event.target.closest('.rule');
      if (!ruleEl) return;
      var index = Number(ruleEl.getAttribute('data-index'));
      var rule = state.rules[index];
      if (!rule) return;
      if (event.target.classList.contains('rule-enabled')) {
        rule.enabled = event.target.checked;
        ruleEl.classList.toggle('is-off', !rule.enabled);
      } else if (event.target.classList.contains('start')) {
        rule.start = event.target.value;
      } else if (event.target.classList.contains('end')) {
        rule.end = event.target.value;
      } else if (event.target.classList.contains('mode')) {
        rule.mode = Number(event.target.value);
      } else {
        return;
      }
      markDirty();
      renderStatus();
    });

    document.getElementById('n-addRule').addEventListener('click', function () {
      state.rules.push(defaultRule());
      renderRules();
      markDirty();
      renderStatus();
    });

    document.getElementById('n-restore').addEventListener('change', function (event) {
      state.restore = event.target.checked;
      updateRestoreModeState();
      markDirty();
    });

    document.getElementById('n-restore-mode').addEventListener('change', function (event) {
      state.restoreMode = event.target.value;
      markDirty();
    });

    document.getElementById('n-save').addEventListener('click', save);

    document.addEventListener('visibilitychange', function () {
      if (!document.hidden && state.bridge) refreshStatus();
    });

    window.addEventListener('beforeunload', function (event) {
      if (state.dirty) { event.preventDefault(); event.returnValue = ''; }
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
      return loadConfig();
    }).then(function () {
      applyI18n();
      renderRules();
      updateDirty();
      if (!state.bridge) renderStatus();
    });
  }

  function onShow() {
    if (state.bridge) refreshStatus();
  }

  function setLang(next) {
    state.lang = next;
    applyI18n();
    renderRules();
    if (state.busy) setBusy(true);
    renderStatus();
  }

  MM.register('notifications', { init: init, setLang: setLang, onShow: onShow });
})();
