(function () {
  'use strict';

  // ---------- чистые функции (тестируются в tests/test_ui.js) ----------

  function normalizeDomain(raw) {
    var d = String(raw == null ? '' : raw).trim().toLowerCase();
    d = d.replace(/^[a-z][a-z0-9+.-]*:\/\//, '');
    d = d.replace(/^\*\./, '');
    d = d.split(/[\/?#]/)[0];
    d = d.replace(/:\d+$/, '');
    d = d.replace(/\.+$/, '');
    return d;
  }

  function analyzeBlockInput(raw) {
    var text = String(raw == null ? '' : raw).trim();
    var withoutScheme = text.replace(/^[a-z][a-z0-9+.-]*:\/\//i, '');
    return {
      domain: normalizeDomain(text),
      wildcard: /^\*\./.test(withoutScheme),
      path: /[\/?#]/.test(withoutScheme)
    };
  }

  function validDomain(d) {
    if (!d || d.length > 253) return false;
    if (d.indexOf('*') !== -1) return false;
    if (!/^[a-z0-9._-]+$/.test(d)) return false;
    if (d.charAt(0) === '.' || d.indexOf('..') !== -1 || d.slice(-1) === '-') return false;
    return /^([a-z0-9]([a-z0-9_-]{0,61}[a-z0-9])?\.)+([a-z]{2,63}|xn--[a-z0-9-]{2,59})$/.test(d);
  }

  function validIpv4(s) {
    if (!/^(\d{1,3}\.){3}\d{1,3}$/.test(s)) return false;
    return s.split('.').every(function (p) {
      return Number(p) <= 255 && String(Number(p)) === p;
    });
  }

  function validIpv6(s) {
    if (s.indexOf(':') === -1) return false;
    if (!/^[0-9a-f:]+$/i.test(s)) return false;
    var halves = s.split('::');
    if (halves.length > 2) return false;
    var compressed = halves.length === 2;
    var groups = (halves[0] ? halves[0].split(':') : [])
      .concat(compressed && halves[1] ? halves[1].split(':') : []);
    if (!groups.every(function (g) {
      return /^[0-9a-f]{1,4}$/i.test(g);
    })) return false;
    return compressed ? groups.length < 8 : groups.length === 8;
  }

  function validIp(s) {
    return validIpv4(s) || validIpv6(s);
  }

  // A hosts file can hold one-label names (`nas`, `router`) that `adopt` copied
  // from another module. Removing such a record is safe, so the removal form
  // accepts any host-shaped token and lets the backend decide whether it is
  // really in the file; adding keeps the strict `validDomain`.
  function validHostName(s) {
    var host = String(s == null ? '' : s);
    if (!host || host.length > 63) return false;
    if (!/^[a-z0-9_][a-z0-9_-]*$/.test(host)) return false;
    return host.charAt(host.length - 1) !== '-';
  }

  function shQuote(s) {
    return "'" + String(s).replace(/'/g, "'\\''") + "'";
  }

  function parseStatus(out) {
    try {
      return JSON.parse(String(out).trim());
    } catch (e) {
      return null;
    }
  }

  function parseList(out) {
    var res = [];
    String(out).split('\n').forEach(function (line) {
      if (!line) return;
      var p = line.split('\t');
      if (p.length < 3) return;
      res.push({ type: p[0] === 'B' ? 'block' : 'map', ip: p[1], host: p[2] });
    });
    return res;
  }

  function isPaused(status) {
    return !!status && Number(status.paused) === 1;
  }

  // Parses a bulk import textarea. "block" accepts "domain" and "ip domain";
  // "map" requires "ip domain". Returns valid entries plus a skipped count.
  function parseBulkLines(kind, text) {
    var valid = [];
    var bad = 0;
    String(text || '').split(/\r?\n/).map(function (line) {
      return line.trim();
    }).forEach(function (line) {
      if (!line || line.charAt(0) === '#') return;
      var parts = line.split(/\s+/);
      if (kind === 'block') {
        var raw = parts[0];
        if (validIp(raw)) raw = parts.length > 1 ? parts[1] : '';
        var domain = normalizeDomain(raw);
        if (raw && validDomain(domain)) valid.push(domain); else bad++;
      } else if (parts.length >= 2 && validIp(parts[0]) && validDomain(normalizeDomain(parts[1]))) {
        valid.push(parts[0] + ' ' + normalizeDomain(parts[1]));
      } else {
        bad++;
      }
    });
    return { valid: valid, bad: bad };
  }

  // Splits import lines into chunks whose base64 stays under maxB64, so a
  // large list does not exceed the shell argv limit (E2BIG).
  function splitImportChunks(valid, maxB64) {
    var limit = Number(maxB64) > 0 ? Number(maxB64) : 96000;
    var chunks = [];
    var current = [];
    var length = 0;
    for (var i = 0; i < valid.length; i++) {
      var line = valid[i];
      var extra = line.length + (current.length ? 1 : 0);
      if (current.length && 4 * Math.ceil((length + extra) / 3) >= limit) {
        chunks.push(current);
        current = [];
        length = 0;
        extra = line.length;
      }
      current.push(line);
      length += extra;
    }
    if (current.length) chunks.push(current);
    return chunks;
  }

  var IMPORT_MAX_BYTES = 5 * 1024 * 1024;
  var IMPORT_MAX_LINES = 50000;

  function countImportLines(text) {
    if (!text) return 0;
    var lines = String(text).split(/\r?\n/);
    if (lines.length && lines[lines.length - 1] === '') lines.pop();
    return lines.length;
  }

  // Validates a picked file before anything is imported: the size cap keeps
  // FileReader cheap, the line cap keeps the chunked import bounded.
  function validateImport(size, text) {
    if (Number(size) > IMPORT_MAX_BYTES) {
      return { ok: false, reason: 'size', lines: 0 };
    }
    var lines = countImportLines(text);
    if (lines > IMPORT_MAX_LINES) {
      return { ok: false, reason: 'lines', lines: lines };
    }
    return { ok: true, reason: '', lines: lines };
  }

  // `import` answers "added=N skipped=M"; a bulk import sends several chunks,
  // so the caller sums these instead of trusting the client-side line count.
  function parseImportResult(out) {
    var m = /added=(\d+)\s+skipped=(\d+)/.exec(String(out || ''));
    if (!m) return null;
    return { added: Number(m[1]) || 0, skipped: Number(m[2]) || 0 };
  }

  function parseAdopted(out) {
    var m = /adopted=(\d+)/.exec(String(out || ''));
    return m ? Number(m[1]) || 0 : 0;
  }

  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined' && module.exports) {
      module.exports = {
        normalizeDomain: normalizeDomain,
        validDomain: validDomain,
        analyzeBlockInput: analyzeBlockInput,
        validIpv4: validIpv4,
        validIpv6: validIpv6,
        validIp: validIp,
        validHostName: validHostName,
        parseStatus: parseStatus,
        isPaused: isPaused,
        parseList: parseList,
        parseBulkLines: parseBulkLines,
        parseSubsResult: parseSubsResult,
        parseImportResult: parseImportResult,
        parseAdopted: parseAdopted,
        splitImportChunks: splitImportChunks,
        validateImport: validateImport,
        IMPORT_MAX_BYTES: IMPORT_MAX_BYTES,
        IMPORT_MAX_LINES: IMPORT_MAX_LINES,
        shQuote: shQuote
      };
    }
    return;
  }

  var MM = window.MM;

  var I18N = {
    ru: {
      subBlock: 'Блокировка',
      subMap: 'Перенаправление',
      subFile: 'Файл',
      blockPlaceholder: 'введите домен для блокировки',
      subsLabel: 'добавить частые поддомены (www, m, api…)',
      blockBtn: 'Заблокировать',
      blockHint: 'Домен уйдёт на <code>0.0.0.0</code>. Поддомен указывайте явно — <code>ads.example.com</code>.',
      blockHint2: 'hosts не умеет <code>*.домен</code> и отдельные страницы.',
      bulkSummary: 'Вставить список',
      bulkAdd: 'Добавить все',
      fileImport: 'Импорт из файла',
      fileTooBig: 'Файл больше 5 МБ — импорт отменён',
      fileTooMany: 'Больше 50 000 строк — импорт отменён',
      fileReadError: 'Не удалось прочитать файл',
      bulkBlockPh: 'ads.example.com\n0.0.0.0 tracker.example.org',
      mapIp: 'IP-адрес',
      mapDomain: 'домен',
      mapBtn: 'Добавить',
      mapHint: 'Перенаправление домена на указанный IP, например на локальный сервер.',
      bulkMapPh: '127.0.0.1 local.example.com\n10.0.0.5 nas.example.lan',
      fileLabel: 'Файл',
      copyFile: 'Копировать файл',
      removePlaceholder: 'домен или имя для удаления из hosts',
      removeBtn: 'Удалить из hosts',
      removeHint: 'Запись будет удалена из файла hosts и снова пойдёт через DNS. Однолейбловые имена (например nas) тоже можно удалять.',
      removedFromFile: 'Удалено из hosts: {d}',
      excludeLabel: 'Исключения подписок',
      excludeHint: 'Домены, которые подписки не должны возвращать при обновлении.',
      excludeRemove: 'Снять',
      excludeRemoved: 'Снято с исключений: {d}',
      excludeEmpty: 'Исключений нет',
      statusNone: 'хост-модуль не найден',
      statusCount: 'заблокировано: {b} · перенаправлено: {m}',
      foreignBanner: 'В файле есть {n} записей вне управления модуля',
      foreignImport: 'Импортировать',
      foreignAdopted: 'Импортировано: {n}',
      disabledBanner: 'Модуль hosts отключён в менеджере — записи не применяются.',
      enable: 'Включить',
      enabledMsg: 'Модуль включён. Перезагрузите устройство',
      notApplied: 'Изменения ещё не применены.',
      apply: 'Применить',
      applied: 'Готово',
      needHosts: 'Нужен systemless hosts. Создать модуль?',
      create: 'Создать',
      createdMsg: 'Создан. Перезагрузите устройство',
      emptyBlock: 'Пока ничего не заблокировано',
      emptyMap: 'Нет перенаправлений',
      appliedFoot: 'Применено',
      notAppliedFoot: 'Не применено',
      moduleNotFound: 'Модуль не найден',
      deleteConfirm: 'Нажмите ещё раз, чтобы удалить {host}',
      removed: 'Удалено: {host}',
      noBridge: 'Нет доступа к KsuWebUI',
      openInKsu: 'Откройте модуль через KsuWebUI',
      invalidDomain: 'Некорректный домен',
      invalidIp: 'Некорректный IP',
      blocked: 'Заблокировано: {d}',
      blockedSubs: 'Заблокировано: {d} + частые поддомены',
      wildcardNote: ' (hosts не умеет *, блокирую точное имя)',
      pathNote: ' (путь игнорируется)',
      added: 'Добавлено: {d}',
      listEmpty: 'Список пуст',
      noValid: 'Нет корректных строк',
      asciiOnly: 'Поддерживаются только ASCII-домены',
      imported: 'Импорт: {n}',
      importedSkipped: 'Импорт: {n}, пропущено: {k}',
      updated: 'Обновлено',
      fileCopied: 'Файл скопирован',
      fileEmpty: '(пусто)',
      fileError: 'Ошибка: {e}',
      rootDenied: 'Нет доступа к root',
      delete: 'Удалить',
      hostsEnabled: 'Блокировка включена',
      hostsEnabledHint: 'Выключите, чтобы временно отключить hosts, не удаляя список.',
      subsTitle: 'Подписки',
      subsUrl: 'https://example.com/hosts.txt',
      subsAdd: 'Добавить',
      subsUpdate: 'Обновить подписки',
      subsHint: 'Несколько списков, авто-дедупликация. Обновление — вручную.',
      presetPlaceholder: 'Готовый список…',
      addPreset: 'Добавить',
      presetChoose: 'Выберите список',
      subsEmpty: 'Подписок пока нет',
      subsCount: 'доменов: {n}',
      subsNotLoaded: 'не загружена',
      subsRetry: 'Повторить',
      subsReloaded: 'Подписка загружена',
      subsAdded: 'Подписка добавлена',
      subsRemoved: 'Подписка удалена',
      subsClear: 'Удалить все',
      subsClearConfirm: 'Удалить все подписки ({n})?',
      subsCleared: 'Все подписки удалены',
      subsUpdated: 'Подписки обновлены',
      subsUpdateResult: 'Обновлено: {updated}, ошибок: {failed}',
      subsConfirmRemove: 'Удалить подписку {url}?',
      pausedMsg: 'Блокировка приостановлена',
      resumedMsg: 'Блокировка включена',
      invalidUrl: 'Некорректный URL'
    },
    en: {
      subBlock: 'Block',
      subMap: 'Redirect',
      subFile: 'File',
      blockPlaceholder: 'enter a domain to block',
      subsLabel: 'add common subdomains (www, m, api…)',
      blockBtn: 'Block',
      blockHint: 'The domain goes to <code>0.0.0.0</code>. Specify subdomains explicitly — <code>ads.example.com</code>.',
      blockHint2: 'hosts has no <code>*.domain</code> or per-page blocking.',
      bulkSummary: 'Paste a list',
      bulkAdd: 'Add all',
      fileImport: 'Import from file',
      fileTooBig: 'File is larger than 5 MB, import cancelled',
      fileTooMany: 'More than 50,000 lines, import cancelled',
      fileReadError: 'Could not read the file',
      bulkBlockPh: 'ads.example.com\n0.0.0.0 tracker.example.org',
      mapIp: 'IP address',
      mapDomain: 'domain',
      mapBtn: 'Add',
      mapHint: 'Redirect a domain to the given IP, e.g. a local server.',
      bulkMapPh: '127.0.0.1 local.example.com\n10.0.0.5 nas.example.lan',
      fileLabel: 'File',
      copyFile: 'Copy file',
      removePlaceholder: 'domain or host name to remove',
      removeBtn: 'Remove from hosts',
      removeHint: 'The record is removed from the hosts file and resolves through DNS again. One-label names (e.g. nas) can be removed too.',
      removedFromFile: 'Removed from hosts: {d}',
      excludeLabel: 'Subscription exclusions',
      excludeHint: 'Domains that subscriptions must not bring back on update.',
      excludeRemove: 'Remove',
      excludeRemoved: 'Removed from exclusions: {d}',
      excludeEmpty: 'No exclusions',
      statusNone: 'hosts module not found',
      statusCount: 'blocked: {b} · redirected: {m}',
      foreignBanner: 'The file has {n} records outside the module',
      foreignImport: 'Import',
      foreignAdopted: 'Imported: {n}',
      disabledBanner: 'The hosts module is disabled in the manager — entries are not applied.',
      enable: 'Enable',
      enabledMsg: 'Module enabled. Reboot the device',
      notApplied: 'Changes are not applied yet.',
      apply: 'Apply',
      applied: 'Done',
      needHosts: 'Systemless hosts is required. Create the module?',
      create: 'Create',
      createdMsg: 'Created. Reboot the device',
      emptyBlock: 'Nothing blocked yet',
      emptyMap: 'No redirects',
      appliedFoot: 'Applied',
      notAppliedFoot: 'Not applied',
      moduleNotFound: 'Module not found',
      deleteConfirm: 'Tap again to delete {host}',
      removed: 'Removed: {host}',
      noBridge: 'No KsuWebUI access',
      openInKsu: 'Open the module through KsuWebUI',
      invalidDomain: 'Invalid domain',
      invalidIp: 'Invalid IP',
      blocked: 'Blocked: {d}',
      blockedSubs: 'Blocked: {d} + common subdomains',
      wildcardNote: ' (hosts has no *, blocking the exact name)',
      pathNote: ' (path ignored)',
      added: 'Added: {d}',
      listEmpty: 'The list is empty',
      noValid: 'No valid lines',
      asciiOnly: 'Only ASCII domains are supported',
      imported: 'Imported: {n}',
      importedSkipped: 'Imported: {n}, skipped: {k}',
      updated: 'Updated',
      fileCopied: 'File copied',
      fileEmpty: '(empty)',
      fileError: 'Error: {e}',
      rootDenied: 'No root access',
      delete: 'Delete',
      hostsEnabled: 'Blocking enabled',
      hostsEnabledHint: 'Turn off to pause hosts without deleting the list.',
      subsTitle: 'Subscriptions',
      subsUrl: 'https://example.com/hosts.txt',
      subsAdd: 'Add',
      subsUpdate: 'Update subscriptions',
      subsHint: 'Multiple lists, automatic deduplication. Updates are manual.',
      presetPlaceholder: 'Ready-made list…',
      addPreset: 'Add',
      presetChoose: 'Choose a list',
      subsEmpty: 'No subscriptions yet',
      subsCount: 'domains: {n}',
      subsNotLoaded: 'not loaded',
      subsRetry: 'Retry',
      subsReloaded: 'Subscription loaded',
      subsAdded: 'Subscription added',
      subsRemoved: 'Subscription removed',
      subsClear: 'Delete all',
      subsClearConfirm: 'Delete all subscriptions ({n})?',
      subsCleared: 'All subscriptions removed',
      subsUpdated: 'Subscriptions updated',
      subsUpdateResult: 'Updated: {updated}, failed: {failed}',
      subsConfirmRemove: 'Remove subscription {url}?',
      pausedMsg: 'Blocking paused',
      resumedMsg: 'Blocking enabled',
      invalidUrl: 'Invalid URL'
    }
  };

  var lang = 'ru';
  var state = {
    subs: [], status: null, entries: [], subsOpened: false };
  var busy = false;

  function t(key, params) {
    var table = I18N[lang] || I18N.ru;
    var value = table[key] != null ? table[key] : (I18N.ru[key] != null ? I18N.ru[key] : key);
    if (params) {
      Object.keys(params).forEach(function (name) {
        value = value.replace(new RegExp('\\{' + name + '\\}', 'g'), params[name]);
      });
    }
    return value;
  }

  function $(id) {
    return document.getElementById(id);
  }

  function toast(msg, kind) {
    MM.toast(msg, kind);
  }

  function ctl(args, timeoutMs) {
    return MM.modDir().then(function (md) {
      return MM.run('sh ' + MM.shQuote(md + '/bin/hostsctl') + ' ' + args, timeoutMs);
    });
  }

  function applyI18n() {
    var root = $('panel-hosts');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-h]'), function (el) {
      var value = t(el.getAttribute('data-i18n-h'));
      if (value.indexOf('<') !== -1) el.innerHTML = value;
      else el.textContent = value;
    });
    Array.prototype.forEach.call(root.querySelectorAll('[data-ph-h]'), function (el) {
      el.placeholder = t(el.getAttribute('data-ph-h'));
    });
  }

  function item(e) {
    var li = document.createElement('li');
    li.className = 'item';

    var main = document.createElement('div');
    main.className = 'item-main';
    var host = document.createElement('div');
    host.className = 'item-host';
    host.textContent = e.host;
    var ip = document.createElement('div');
    ip.className = 'item-ip';
    ip.textContent = e.ip;
    main.appendChild(host);
    main.appendChild(ip);

    var del = document.createElement('button');
    del.className = 'item-del';
    del.type = 'button';
    del.setAttribute('aria-label', t('delete'));
    del.textContent = '\u00d7';
    var armed = false;
    del.onclick = function () {
      if (!armed) {
        armed = true;
        del.classList.add('armed');
        del.textContent = '\u2713';
        toast(t('deleteConfirm', { host: e.host }));
        setTimeout(function () {
          armed = false;
          del.classList.remove('armed');
          del.textContent = '\u00d7';
        }, 3000);
        return;
      }
      run(function () {
        return ctl('remove ' + shQuote(e.host));
      }, t('removed', { host: e.host }));
    };

    li.appendChild(main);
    li.appendChild(del);
    return li;
  }

  function empty(text) {
    var li = document.createElement('li');
    li.className = 'empty';
    li.textContent = text;
    return li;
  }

  function parseSubs(out) {
    var list = [];
    String(out).split(/\r?\n/).forEach(function (line) {
      if (!line) return;
      var p = line.split('\t');
      if (p.length < 3) return;
      list.push({ url: p[0], count: Number(p[1]) || 0, cached: p[2] === '1' });
    });
    return list;
  }

  function parseSubsResult(out) {
    var m = /updated=(\d+)\s+failed=(\d+)/.exec(String(out || ''));
    if (!m) return null;
    return { updated: Number(m[1]) || 0, failed: Number(m[2]) || 0 };
  }

  function renderSubs() {
    var ul = $('h-subs-list');
    if (!ul) return;
    ul.innerHTML = '';
    if (!state.subs.length) {
      var li = document.createElement('li');
      li.className = 'subs-item muted';
      li.textContent = t('subsEmpty');
      ul.appendChild(li);
      return;
    }
    state.subs.forEach(function (sub) {
      var item = document.createElement('li');
      item.className = 'subs-item';
      var code = document.createElement('code');
      code.className = 'subs-url';
      code.textContent = sub.url;
      var count = document.createElement('span');
      count.className = 'subs-count';
      count.textContent = sub.cached ? t('subsCount', { n: sub.count }) : t('subsNotLoaded');
      var btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'btn small danger';
      btn.setAttribute('data-url', sub.url);
      btn.textContent = t('delete');
      item.appendChild(code);
      item.appendChild(count);
      if (!sub.cached) {
        var retry = document.createElement('button');
        retry.type = 'button';
        retry.className = 'btn small';
        retry.setAttribute('data-retry', sub.url);
        retry.textContent = t('subsRetry');
        item.appendChild(retry);
      }
      item.appendChild(btn);
      ul.appendChild(item);
    });
  }

  function render() {
    var st = state.status;
    var banner = $('h-banner');
    var btext = $('h-banner-text');
    var baction = $('h-banner-action');
    banner.hidden = true;
    baction.hidden = true;
    baction.onclick = null;

    if (st && st.exists && st.disabled) {
      banner.hidden = false;
      banner.className = 'banner warn';
      btext.textContent = t('disabledBanner');
      baction.hidden = false;
      baction.textContent = t('enable');
      baction.onclick = function () {
        run(function () { return ctl('enable'); }, t('enabledMsg'));
      };
    } else if (st && st.exists && !st.live) {
      banner.hidden = false;
      banner.className = 'banner info';
      btext.textContent = t('notApplied');
      baction.hidden = false;
      baction.textContent = t('apply');
      baction.onclick = function () {
        run(function () { return ctl('apply', 35000); }, t('applied'));
      };
    } else if (st && !st.exists) {
      banner.hidden = false;
      banner.className = 'banner info';
      btext.textContent = t('needHosts');
      baction.hidden = false;
      baction.textContent = t('create');
      baction.onclick = function () {
        run(function () { return ctl('ensure'); }, t('createdMsg'));
      };
    } else if (st && Number(st.foreign) > 0) {
      banner.hidden = false;
      banner.className = 'banner info';
      btext.textContent = t('foreignBanner', { n: Number(st.foreign) || 0 });
      baction.hidden = false;
      baction.textContent = t('foreignImport');
      baction.onclick = function () {
        var result = { out: '' };
        run(function () {
          return ctl('adopt').then(function (out) {
            result.out = out;
            return out;
          });
        }).then(function (ok) {
          if (!ok) return;
          toast(t('foreignAdopted', { n: parseAdopted(result.out) }));
        });
      };
    }

    var blockList = $('h-block-list');
    var mapList = $('h-map-list');
    blockList.innerHTML = '';
    mapList.innerHTML = '';
    var nb = 0;
    var nm = 0;
    state.entries.forEach(function (e) {
      if (e.type === 'block') { nb++; blockList.appendChild(item(e)); }
      else { nm++; mapList.appendChild(item(e)); }
    });
    if (!nb) blockList.appendChild(empty(t('emptyBlock')));
    if (!nm) mapList.appendChild(empty(t('emptyMap')));

    var enabled = $('h-enabled');
    if (enabled) enabled.checked = !isPaused(st);
    renderSubs();
    var subsClear = $('h-subs-clear');
    if (subsClear) subsClear.hidden = !state.subs.length;
    var subsDetails = $('h-subs');
    if (!state.subs.length) {
      state.subsOpened = false;
    } else if (subsDetails && !state.subsOpened) {
      subsDetails.open = true;
      state.subsOpened = true;
    }

    $('h-file-path').textContent = (st && st.path) ? st.path : '—';
    var foot = $('h-foot-info');
    if (!st) {
      foot.textContent = '';
    } else if (!st.exists) {
      foot.textContent = t('moduleNotFound');
    } else {
      var line = t('statusCount', { b: st.blocked, m: st.mapped });
      if (st.subs > 0) line += ' · ' + t('subsCount', { n: st.subs_domains });
      foot.textContent = line + ' · ' + (st.live ? t('appliedFoot') : t('notAppliedFoot'));
    }
  }

  function refresh() {
    return Promise.all([ctl('status'), ctl('list'), ctl('subs-list')]).then(function (r) {
      state.status = parseStatus(r[0]);
      state.entries = parseList(r[1]);
      state.subs = parseSubs(r[2]);
      render();
    });
  }

  // Resolves `true` only when the command really ran and the list was
  // refreshed: a skipped (busy) or failed call resolves `false`, so callers
  // keep the user's input instead of clearing it.
  function run(fn, okMsg) {
    if (busy) return Promise.resolve(false);
    busy = true;
    return Promise.resolve().then(fn).then(function (out) {
      return ctl('apply', 35000).catch(function () { return ''; }).then(function () {
        return refresh().then(function () {
          if (okMsg) toast(okMsg);
          return true;
        });
      });
    }).catch(function (e) {
      toast(e.message || String(e), 'err');
      return refresh().catch(function () { return ''; }).then(function () { return false; });
    }).then(function (ok) {
      busy = false;
      return ok;
    });
  }

  // Like run(), but the caller inspects the command output and receives the
  // error instead of a generic toast. The list is refreshed either way.
  // Resolves `false` when the call was skipped because another one is running.
  function runSubs(fn, onDone) {
    if (busy) return Promise.resolve(false);
    busy = true;
    return Promise.resolve()
      .then(fn)
      .then(
        function (out) { onDone(out, null); },
        function (e) { onDone(e && e.message ? e.message : String(e), e || new Error('error')); }
      )
      .then(function () {
        return ctl('apply', 35000).catch(function () { return ''; });
      })
      .then(function () {
        return refresh();
      })
      .then(
        function () { busy = false; return true; },
        function () { busy = false; return false; }
      );
  }

  function renderExcludes(domains) {
    var box = $('h-exclude-list');
    var card = $('h-exclude-card');
    if (!box) return;
    box.innerHTML = '';
    if (card) card.hidden = domains.length === 0;
    domains.forEach(function (domain) {
      var row = document.createElement('div');
      row.className = 'row';
      var code = document.createElement('code');
      code.className = 'path';
      code.textContent = domain;
      var btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'btn small';
      btn.setAttribute('data-exclude', domain);
      btn.textContent = t('excludeRemove');
      row.appendChild(code);
      row.appendChild(btn);
      box.appendChild(row);
    });
  }

  function loadFile() {
    return Promise.all([ctl('raw'), ctl('exclude-list')]).then(function (r) {
      $('h-file-raw').textContent = r[0] || t('fileEmpty');
      var domains = String(r[1] || '').split(/\r?\n/).filter(function (line) {
        return line.trim();
      });
      renderExcludes(domains);
    }).catch(function (e) {
      $('h-file-raw').textContent = t('fileError', { e: e.message });
    });
  }

  function bulkAdd(kind) {
    var ta = $(kind === 'block' ? 'h-block-bulk' : 'h-map-bulk');
    var parsed = parseBulkLines(kind, ta.value);
    var valid = parsed.valid;
    var bad = parsed.bad;
    if (!valid.length) { toast(t('noValid'), 'err'); return; }
    var payloads = [];
    try {
      splitImportChunks(valid).forEach(function (chunk) {
        payloads.push(btoa(chunk.join('\n')));
      });
    } catch (e) { toast(t('asciiOnly'), 'err'); return; }
    var totals = { added: 0, skipped: 0 };
    run(function () {
      // Send chunks one by one: the backend de-duplicates between them.
      var chain = Promise.resolve();
      payloads.forEach(function (payload) {
        chain = chain.then(function () {
          return ctl('import ' + kind + ' ' + shQuote(payload), 60000).then(function (out) {
            var r = parseImportResult(out);
            if (r) {
              totals.added += r.added;
              totals.skipped += r.skipped;
            }
          });
        });
      });
      return chain;
    }).then(function (ok) {
      if (!ok) return;
      var skipped = bad + totals.skipped;
      toast(skipped
        ? t('importedSkipped', { n: totals.added, k: skipped })
        : t('imported', { n: totals.added }));
      ta.value = '';
      var fileInput = $('h-' + kind + '-file');
      if (fileInput) fileInput.value = '';
    });
  }

  function importFile(kind, input) {
    var file = input.files && input.files[0];
    if (!file) return;
    var reader = new FileReader();
    reader.onload = function () {
      var text = String(reader.result || '');
      var check = validateImport(file.size, text);
      if (!check.ok) {
        toast(check.reason === 'size' ? t('fileTooBig') : t('fileTooMany'), 'err');
        input.value = '';
        return;
      }
      var ta = $(kind === 'block' ? 'h-block-bulk' : 'h-map-bulk');
      if (ta) ta.value = text;
      bulkAdd(kind);
    };
    reader.onerror = function () {
      toast(t('fileReadError'), 'err');
      input.value = '';
    };
    reader.readAsText(file);
  }

  function initSubTabs() {
    var tabs = Array.prototype.slice.call(document.querySelectorAll('.h-subtab'));
    tabs.forEach(function (tab) {
      tab.addEventListener('click', function () {
        var name = tab.getAttribute('data-sub');
        tabs.forEach(function (x) { x.classList.toggle('active', x === tab); });
        ['block', 'map', 'file'].forEach(function (n) {
          var panel = $('h-sub-' + n);
          if (panel) panel.hidden = n !== name;
        });
        if (name === 'file') loadFile();
      });
    });
  }

  function initForms() {
    $('h-block-form').addEventListener('submit', function (ev) {
      ev.preventDefault();
      var info = analyzeBlockInput($('h-block-input').value);
      if (!validDomain(info.domain)) { toast(t('invalidDomain'), 'err'); return; }
      var withSubs = $('h-block-subs').checked;
      var cmd = withSubs ? 'add block-subs ' + shQuote(info.domain) : 'add block ' + shQuote(info.domain);
      var msg = withSubs ? t('blockedSubs', { d: info.domain }) : t('blocked', { d: info.domain });
      if (info.wildcard) msg += t('wildcardNote');
      if (info.path) msg += t('pathNote');
      run(function () { return ctl(cmd); }, msg).then(function (ok) {
        if (!ok) return;
        $('h-block-input').value = '';
      });
    });

    $('h-map-form').addEventListener('submit', function (ev) {
      ev.preventDefault();
      var ip = $('h-map-ip').value.trim();
      var dom = normalizeDomain($('h-map-domain').value);
      if (!validIp(ip)) { toast(t('invalidIp'), 'err'); return; }
      if (!validDomain(dom)) { toast(t('invalidDomain'), 'err'); return; }
      run(function () {
        return ctl('add map ' + shQuote(ip) + ' ' + shQuote(dom));
      }, t('added', { d: dom })).then(function (ok) {
        if (!ok) return;
        $('h-map-domain').value = '';
      });
    });

    $('h-block-bulk-add').addEventListener('click', function () { bulkAdd('block'); });
    $('h-map-bulk-add').addEventListener('click', function () { bulkAdd('map'); });
    ['block', 'map'].forEach(function (kind) {
      var fileInput = $('h-' + kind + '-file');
      if (fileInput) {
        fileInput.addEventListener('change', function () { importFile(kind, fileInput); });
      }
    });

    $('h-remove-form').addEventListener('submit', function (ev) {
      ev.preventDefault();
      var dom = normalizeDomain($('h-remove-input').value);
      if (!validDomain(dom) && !validHostName(dom)) { toast(t('invalidDomain'), 'err'); return; }
      run(function () {
        return ctl('remove-domain ' + shQuote(dom));
      }, t('removedFromFile', { d: dom })).then(function (ok) {
        if (!ok) return;
        $('h-remove-input').value = '';
        loadFile();
      });
    });

    $('h-copy-raw').addEventListener('click', function () {
      MM.copyText($('h-file-raw').textContent).then(function () { toast(t('fileCopied')); });
    });
    $('h-exclude-list').addEventListener('click', function (event) {
      var btn = event.target.closest('button[data-exclude]');
      if (!btn) return;
      var domain = btn.getAttribute('data-exclude');
      run(function () {
        return ctl('exclude-remove ' + shQuote(domain));
      }, t('excludeRemoved', { d: domain })).then(loadFile);
    });

    var enabled = $('h-enabled');
    if (enabled) {
      enabled.addEventListener('change', function () {
        var on = enabled.checked;
        run(function () { return ctl(on ? 'resume' : 'pause'); }, on ? t('resumedMsg') : t('pausedMsg'));
      });
    }
    var subsAdd = $('h-subs-add');
    if (subsAdd) {
      subsAdd.addEventListener('click', function () {
        var url = $('h-subs-url').value.trim();
        if (!/^(https?|file):\/\//i.test(url)) { toast(t('invalidUrl'), 'err'); return; }
        runSubs(function () { return ctl('subs-add ' + shQuote(url), 120000); }, function (out, err) {
          if (err) { toast(err.message || String(err), 'err'); return; }
          toast(t('subsAdded'));
          $('h-subs-url').value = '';
        });
      });
    }
    var presetAdd = $('h-subs-preset-add');
    if (presetAdd) {
      presetAdd.addEventListener('click', function () {
        var url = $('h-subs-preset').value;
        if (!url) { toast(t('presetChoose'), 'err'); return; }
        runSubs(function () { return ctl('subs-add ' + shQuote(url), 120000); }, function (out, err) {
          if (err) { toast(err.message || String(err), 'err'); return; }
          toast(t('subsAdded'));
          $('h-subs-preset').value = '';
        });
      });
    }
    var subsUpdate = $('h-subs-update');
    if (subsUpdate) {
      subsUpdate.addEventListener('click', function () {
        runSubs(function () { return ctl('subs-update', 300000); }, function (out, err) {
          var r = parseSubsResult(out) || (err ? parseSubsResult(err.message) : null);
          if (r) {
            toast(t('subsUpdateResult', { updated: r.updated, failed: r.failed }), r.failed > 0 ? 'err' : 'ok');
          } else if (err) {
            toast(err.message || String(err), 'err');
          } else {
            toast(t('subsUpdated'));
          }
        });
      });
    }
    var subsClear = $('h-subs-clear');
    if (subsClear) {
      subsClear.addEventListener('click', function () {
        if (!state.subs.length) return;
        MM.confirm(t('subsClearConfirm', { n: state.subs.length }), t('subsClear')).then(function (confirmed) {
          if (!confirmed) return;
          run(function () { return ctl('subs-clear', 120000); }, t('subsCleared'));
        });
      });
    }
    var subsList = $('h-subs-list');
    if (subsList) {
      subsList.addEventListener('click', function (ev) {
        var retryBtn = ev.target.closest('button[data-retry]');
        if (retryBtn) {
          // A retry is just another "subs-add": the backend refetches a URL it
          // already knows instead of answering "exists".
          var retryUrl = retryBtn.getAttribute('data-retry');
          runSubs(function () { return ctl('subs-add ' + shQuote(retryUrl), 120000); }, function (out, err) {
            if (err) { toast(err.message || String(err), 'err'); return; }
            toast(t('subsReloaded'));
          });
          return;
        }
        var btn = ev.target.closest('button[data-url]');
        if (!btn) return;
        var url = btn.getAttribute('data-url');
        MM.confirm(t('subsConfirmRemove', { url: url }), t('delete')).then(function (confirmed) {
          if (!confirmed) return;
          run(function () { return ctl('subs-remove ' + shQuote(url), 120000); }, t('subsRemoved'));
        });
      });
    }
  }

  function init() {
    initSubTabs();
    initForms();
  }

  function onShow() {
    if (MM.hasBridge()) refresh().catch(function () { /* ignore */ });
  }

  function setLang(next) {
    lang = next;
    applyI18n();
    render();
  }

  applyI18n();
  MM.register('hosts', { init: init, setLang: setLang, onShow: onShow });
})();
