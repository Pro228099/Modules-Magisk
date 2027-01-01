'use strict';

const assert = require('assert');
const { execFileSync } = require('child_process');
const path = require('path');
const fs = require('fs');
const vm = require('vm');
const ui = require(path.join(__dirname, '..', 'module', 'webroot', 'hosts.js'));
const zram = require(path.join(__dirname, '..', 'module', 'webroot', 'zram.js'));
const notif = require(path.join(__dirname, '..', 'module', 'webroot', 'notifications.js'));
const tasks = require(path.join(__dirname, '..', 'module', 'webroot', 'tasks.js'));
const bt = require(path.join(__dirname, '..', 'module', 'webroot', 'bt.js'));
const home = require(path.join(__dirname, '..', 'module', 'webroot', 'home.js'));

let passed = 0;
const failures = [];

function t(name, fn) {
  try {
    fn();
    passed++;
  } catch (e) {
    failures.push(name + ': ' + e.message);
  }
}

t('normalizeDomain lowercases', () => assert.strictEqual(ui.normalizeDomain('Ads.Example.COM'), 'ads.example.com'));
t('normalizeDomain strips scheme', () => assert.strictEqual(ui.normalizeDomain('https://a.example.com/x'), 'a.example.com'));
t('normalizeDomain strips port', () => assert.strictEqual(ui.normalizeDomain('a.example.com:8080'), 'a.example.com'));
t('normalizeDomain strips trailing dot', () => assert.strictEqual(ui.normalizeDomain('a.example.com.'), 'a.example.com'));
t('normalizeDomain trims spaces', () => assert.strictEqual(ui.normalizeDomain('  a.example.com  '), 'a.example.com'));
t('normalizeDomain strips leading *.', () => assert.strictEqual(ui.normalizeDomain('*.a.example.com'), 'a.example.com'));

t('analyzeBlockInput plain', () => assert.deepStrictEqual(ui.analyzeBlockInput('example.com'), { domain: 'example.com', wildcard: false, path: false }));
t('analyzeBlockInput wildcard', () => assert.deepStrictEqual(ui.analyzeBlockInput('*.example.com'), { domain: 'example.com', wildcard: true, path: false }));
t('analyzeBlockInput url path', () => assert.deepStrictEqual(ui.analyzeBlockInput('https://example.com/page'), { domain: 'example.com', wildcard: false, path: true }));
t('analyzeBlockInput scheme wildcard path', () => assert.deepStrictEqual(ui.analyzeBlockInput('https://*.example.com/x'), { domain: 'example.com', wildcard: true, path: true }));

t('validDomain accepts normal', () => assert.ok(ui.validDomain('ads.example.com')));
t('validDomain accepts subdomain', () => assert.ok(ui.validDomain('a.b.example.co.uk')));
t('validDomain accepts punycode tld', () => assert.ok(ui.validDomain('example.xn--p1ai')));
t('validDomain rejects single label', () => assert.ok(!ui.validDomain('localhost')));
t('validDomain rejects wildcard', () => assert.ok(!ui.validDomain('*.example.com')));
t('validDomain rejects space', () => assert.ok(!ui.validDomain('a b.com')));
t('validDomain rejects double dot', () => assert.ok(!ui.validDomain('a..com')));
t('validDomain rejects leading dot', () => assert.ok(!ui.validDomain('.example.com')));
t('validDomain rejects trailing hyphen label', () => assert.ok(!ui.validDomain('a-.com')));
t('validDomain rejects long label', () => assert.ok(!ui.validDomain('a'.repeat(64) + '.com')));

t('validIpv4 accepts', () => assert.ok(ui.validIpv4('0.0.0.0') && ui.validIpv4('192.168.1.1')));
t('validIpv4 rejects 256', () => assert.ok(!ui.validIpv4('256.1.1.1')));
t('validIpv4 rejects leading zero', () => assert.ok(!ui.validIpv4('01.2.3.4')));
t('validIpv6 accepts', () => assert.ok(ui.validIpv6('::1') && ui.validIpv6('fe80::1')));
t('validIpv6 rejects triple colon', () => assert.ok(!ui.validIpv6(':::1')));
t('validIp accepts both', () => assert.ok(ui.validIp('10.0.0.1') && ui.validIp('::')));

t('validHostName accepts one-label names from adopt', () => {
  assert.ok(ui.validHostName('nas'));
  assert.ok(ui.validHostName('nasbox'));
  assert.ok(ui.validHostName('my-nas_1'));
  assert.ok(ui.validHostName('router2'));
});
t('validHostName rejects empty, spaces and bad edges', () => {
  assert.ok(!ui.validHostName(''));
  assert.ok(!ui.validHostName(null));
  assert.ok(!ui.validHostName('a b'));
  assert.ok(!ui.validHostName('*.nas'));
  assert.ok(!ui.validHostName('-nas'));
  assert.ok(!ui.validHostName('nas-'));
  assert.ok(!ui.validHostName('nas.example.com'));
  assert.ok(!ui.validHostName('a'.repeat(64)));
});
t('validHostName and validDomain together cover the removal input', () => {
  const removable = (raw) => {
    const dom = ui.normalizeDomain(raw);
    return ui.validDomain(dom) || ui.validHostName(dom);
  };
  assert.ok(removable('NAS'));
  assert.ok(removable('  nas  '));
  assert.ok(removable('ads.example.com'));
  assert.ok(removable('https://ads.example.com/x'));
  assert.ok(!removable(''));
  assert.ok(!removable('not a domain'));
  assert.ok(!removable('a*.example.com'));
});

t('parseStatus parses', () => {
  const s = ui.parseStatus('{"exists":1,"blocked":2}');
  assert.strictEqual(s.blocked, 2);
});
t('parseStatus handles garbage', () => assert.strictEqual(ui.parseStatus('nope'), null));
t('isPaused accepts numeric backend flag', () => {
  assert.strictEqual(ui.isPaused({ paused: 1 }), true);
  assert.strictEqual(ui.isPaused({ paused: '1' }), true);
  assert.strictEqual(ui.isPaused({ paused: 0 }), false);
  assert.strictEqual(ui.isPaused(null), false);
});
t('parseList parses B/M', () => {
  const l = ui.parseList('B\t0.0.0.0\ta.com\nM\t1.2.3.4\tb.com\n');
  assert.deepStrictEqual(l, [
    { type: 'block', ip: '0.0.0.0', host: 'a.com' },
    { type: 'map', ip: '1.2.3.4', host: 'b.com' }
  ]);
});
t('parseList ignores short lines', () => assert.strictEqual(ui.parseList('junk\n\n').length, 0));
t('parseSubsResult parses counts', () => {
  assert.deepStrictEqual(ui.parseSubsResult('updated=2 failed=1\n'), { updated: 2, failed: 1 });
  assert.deepStrictEqual(ui.parseSubsResult('updated=0 failed=3'), { updated: 0, failed: 3 });
  assert.strictEqual(ui.parseSubsResult('ok'), null);
});
t('parseImportResult parses added and skipped', () => {
  assert.deepStrictEqual(ui.parseImportResult('added=5 skipped=2\n'), { added: 5, skipped: 2 });
  assert.deepStrictEqual(ui.parseImportResult('added=0 skipped=0'), { added: 0, skipped: 0 });
  assert.strictEqual(ui.parseImportResult(''), null);
});
t('parseAdopted parses the adopted count', () => {
  assert.strictEqual(ui.parseAdopted('adopted=7\n'), 7);
  assert.strictEqual(ui.parseAdopted('adopted=0'), 0);
  assert.strictEqual(ui.parseAdopted('junk'), 0);
});

t('parseBulkLines block accepts domain and ip domain', () => {
  const r = ui.parseBulkLines('block', 'a.example.com\n0.0.0.0 b.example.com\n:: c.example.com\n# comment\nbad_domain\n');
  assert.deepStrictEqual(r.valid, ['a.example.com', 'b.example.com', 'c.example.com']);
  assert.strictEqual(r.bad, 1);
});
t('parseBulkLines block rejects a bare ip', () => {
  const r = ui.parseBulkLines('block', '0.0.0.0\n');
  assert.deepStrictEqual(r.valid, []);
  assert.strictEqual(r.bad, 1);
});
t('parseBulkLines map requires ip domain', () => {
  const r = ui.parseBulkLines('map', '10.0.0.1 a.example.com\na.example.com\n');
  assert.deepStrictEqual(r.valid, ['10.0.0.1 a.example.com']);
  assert.strictEqual(r.bad, 1);
});

t('splitImportChunks keeps a small list together', () => {
  const chunks = ui.splitImportChunks(['a.example.com', 'b.example.com']);
  assert.deepStrictEqual(chunks, [['a.example.com', 'b.example.com']]);
});
t('splitImportChunks splits by the base64 budget', () => {
  const lines = ['aaaa.example.com', 'bbbb.example.com', 'cccc.example.com'];
  const chunks = ui.splitImportChunks(lines, 40);
  const b64 = (chunk) => Buffer.from(chunk.join('\n')).toString('base64').length;
  assert.ok(chunks.length > 1);
  chunks.forEach((chunk) => assert.ok(b64(chunk) < 40));
  assert.deepStrictEqual([].concat.apply([], chunks), lines);
});
t('splitImportChunks keeps a lone oversized line', () => {
  const chunks = ui.splitImportChunks(['x'.repeat(100) + '.example.com'], 10);
  assert.strictEqual(chunks.length, 1);
});

t('validateImport accepts a normal file', () => {
  const r = ui.validateImport(1024, 'a.example.com\nb.example.com\n');
  assert.deepStrictEqual(r, { ok: true, reason: '', lines: 2 });
});
t('validateImport rejects a file over 5 MB', () => {
  const r = ui.validateImport(ui.IMPORT_MAX_BYTES + 1, 'a.example.com\n');
  assert.strictEqual(r.ok, false);
  assert.strictEqual(r.reason, 'size');
});
t('validateImport accepts exactly 5 MB', () => {
  assert.strictEqual(ui.validateImport(ui.IMPORT_MAX_BYTES, 'a.example.com\n').ok, true);
});
t('validateImport rejects more than 50000 lines', () => {
  const text = 'a.example.com\n'.repeat(ui.IMPORT_MAX_LINES + 1);
  const r = ui.validateImport(10, text);
  assert.strictEqual(r.ok, false);
  assert.strictEqual(r.reason, 'lines');
  assert.strictEqual(r.lines, ui.IMPORT_MAX_LINES + 1);
});
t('validateImport accepts exactly 50000 lines with a trailing newline', () => {
  const text = 'a.example.com\n'.repeat(ui.IMPORT_MAX_LINES);
  const r = ui.validateImport(10, text);
  assert.strictEqual(r.ok, true);
  assert.strictEqual(r.lines, ui.IMPORT_MAX_LINES);
});
t('validateImport counts empty input as zero lines', () => {
  assert.deepStrictEqual(ui.validateImport(0, ''), { ok: true, reason: '', lines: 0 });
});

t('shQuote survives shell', () => {
  const value = "a'b c;$(echo pwn) `id` $HOME";
  const out = execFileSync('sh', ['-c', 'printf %s ' + ui.shQuote(value)]).toString();
  assert.strictEqual(out, value);
});

t('zram parseStatus parses', () => {
  const s = zram.parseStatus('enabled=true\ndisksize_mb=2048\nversion=v2.2.0\n');
  assert.strictEqual(s.enabled, 'true');
  assert.strictEqual(s.disksize_mb, '2048');
  assert.strictEqual(s.version, 'v2.2.0');
});
t('zram parseAlgos', () => assert.deepStrictEqual(zram.parseAlgos('lzo lz4 zstd'), ['lzo', 'lz4', 'zstd']));
t('zram parseSwaps finds device', () => {
  const s = zram.parseSwaps('Filename Type Size Used Priority\n/dev/block/zram0 partition 2097152 1048576 100\n', 'zram0');
  assert.strictEqual(s.active, true);
  assert.strictEqual(s.node, '/dev/block/zram0');
  assert.strictEqual(s.sizeMb, 2048);
  assert.strictEqual(s.usedMb, 1024);
  assert.strictEqual(s.priority, 100);
});
t('zram parseSwaps ignores other devices', () => {
  const s = zram.parseSwaps('Filename Type Size Used Priority\n/dev/block/zram1 partition 1024 0 100\n', 'zram0');
  assert.strictEqual(s.active, false);
});
t('zram targetMb percent', () => assert.strictEqual(zram.targetMb({ mem_total_mb: '8192', size_percent: '50' }), 4096));
t('zram targetMb fixed', () => assert.strictEqual(zram.targetMb({ mem_total_mb: '8192', size_percent: '50', size_mb: '2048' }), 2048));
t('zram targetMb system keeps current', () => assert.strictEqual(zram.targetMb({ mem_total_mb: '8192', size_percent: '0', size_mb: '0', disksize_mb: '12288' }), 12288));
t('zram targetMb system fallback', () => assert.strictEqual(zram.targetMb({ mem_total_mb: '8192', size_percent: '0', size_mb: '0', disksize_mb: '0' }), 4096));
t('zram clampSizeMb min', () => assert.strictEqual(zram.clampSizeMb(100, 8192), 256));
t('zram clampSizeMb max', () => assert.strictEqual(zram.clampSizeMb(999999, 8192), 16384));
t('zram clampSizeMb keeps', () => assert.strictEqual(zram.clampSizeMb(2048, 8192), 2048));
t('zram sizePreset preset', () => assert.strictEqual(zram.sizePreset({ size_percent: '50', size_mb: '0' }), '50'));
t('zram sizePreset custom mb', () => assert.strictEqual(zram.sizePreset({ size_percent: '0', size_mb: '1024' }), 'custom'));
t('zram sizePreset system', () => assert.strictEqual(zram.sizePreset({ size_percent: '0', size_mb: '0' }), 'system'));
t('zram sizePreset custom percent', () => assert.strictEqual(zram.sizePreset({ size_percent: '60', size_mb: '0' }), 'custom'));
t('zram sizePreset full', () => assert.strictEqual(zram.sizePreset({ size_percent: '100', size_mb: '0' }), '100'));
t('zram formatSize mb', () => assert.strictEqual(zram.formatSize(512, 'ru'), '512 МБ'));
t('zram formatSize gb', () => assert.strictEqual(zram.formatSize(12288, 'en'), '12 GB'));
t('zram algoDescription known', () => assert.ok(zram.algoDescription('zstd', 'ru').indexOf('zstd') !== -1));
t('zram algoDescription fallback', () => assert.ok(zram.algoDescription('weird', 'en').length > 0));
t('zram validVm range', () => assert.ok(zram.validVm('swappiness', '200') && !zram.validVm('swappiness', '201')));
t('zram validVm empty allowed', () => assert.ok(zram.validVm('swappiness', '')));
t('zram validVm rejects text', () => assert.ok(!zram.validVm('swappiness', 'abc')));
t('zram formatSize zero ru', () => assert.strictEqual(zram.formatSize(0, 'ru'), '0 МБ'));
t('zram formatSize zero en', () => assert.strictEqual(zram.formatSize(0, 'en'), '0 MB'));
t('zram statusHint applied', () => {
  const h = zram.statusHint({ supported: '1', configured: 'true', enabled: 'true', applied: '1' }, 'ru');
  assert.strictEqual(h.key, 'hintEnabled');
});
t('zram statusHint vm reason', () => {
  const h = zram.statusHint({
    supported: '1', configured: 'true', enabled: 'true', applied: '0',
    applied_reason: 'vm', vm_fail_key: 'swappiness'
  }, 'ru');
  assert.strictEqual(h.key, 'hintReasonVm');
  assert.strictEqual(h.params.key, 'swappiness');
});
t('zram statusHint vm reason fallback', () => {
  const h = zram.statusHint({
    supported: '1', configured: 'true', enabled: 'true', applied: '0',
    applied_reason: 'vm'
  }, 'ru');
  assert.strictEqual(h.key, 'hintReasonVm');
  assert.strictEqual(h.params.key, 'vm.*');
});
t('zram statusHint priority reason', () => {
  const h = zram.statusHint({
    supported: '1', configured: 'true', enabled: 'true', applied: '0',
    applied_reason: 'priority', priority: '100', priority_cfg: '50'
  }, 'ru');
  assert.strictEqual(h.key, 'hintReasonPriority');
  assert.strictEqual(h.params.cur, '100');
  assert.strictEqual(h.params.target, '50');
});
t('zram lmkdHint applied', () => {
  const h = zram.lmkdHint({ lmkd_running: '1', lmkd_enabled: 'true', lmkd_applied: '1', lmkd_preset: 'light' });
  assert.strictEqual(h.key, 'lmkdApplied');
  assert.strictEqual(h.applied, true);
});
t('zram lmkdHint not applied', () => {
  const h = zram.lmkdHint({ lmkd_running: '1', lmkd_enabled: 'true', lmkd_applied: '0', lmkd_fail_key: 'LMKD_USE_PSI' });
  assert.strictEqual(h.key, 'lmkdNotAppliedKey');
  assert.strictEqual(h.failKey, 'LMKD_USE_PSI');
});
t('zram lmkdHint incomplete preset', () => {
  const h = zram.lmkdHint({ lmkd_running: '1', lmkd_enabled: 'true', lmkd_applied: '0', lmkd_fail_key: 'LMKD_PRESET' });
  assert.strictEqual(h.key, 'lmkdNotAppliedPreset');
});
t('notifications zero rules stay empty', () => {
  assert.strictEqual(notif.rulesFromParsed({ rules: [] }, true).length, 0);
});
t('notifications no config gets default rule', () => {
  assert.strictEqual(notif.rulesFromParsed({ rules: [] }, false).length, 1);
});
t('notifications parse empty config', () => {
  assert.strictEqual(notif.parseConfig('# empty\n').rules.length, 0);
});
t('notifications modeToPair dnd none', () => {
  assert.deepStrictEqual(notif.modeToPair(6), { dnd: 2, ringer: 0 });
});
t('notifications visible mode choices', () => {
  assert.deepStrictEqual(notif.modeChoices().map((item) => item[0]), [0, 2, 3, 4, 6]);
});
t('notifications legacy sound maps to dont-change', () => {
  const rule = notif.parseConfig('rule=1|1|09:00|17:00|0|3\n').rules[0];
  assert.strictEqual(rule.mode, 0);
});
t('notifications legacy alarms map to priority', () => {
  const rule = notif.parseConfig('rule=1|1|09:00|17:00|3|0\n').rules[0];
  assert.strictEqual(rule.mode, 4);
});
t('notifications parse restore_mode', () => {
  assert.strictEqual(notif.parseConfig('restore=1\nrestore_mode=vibrate\n').restoreMode, 'vibrate');
});
t('notifications parse restore_mode sound', () => {
  assert.strictEqual(notif.parseConfig('restore=1\nrestore_mode=sound\n').restoreMode, 'sound');
});
t('notifications parse restore_mode default', () => {
  assert.strictEqual(notif.parseConfig('restore=1\n').restoreMode, 'baseline');
});
t('notifications parse restore_mode rejects unknown', () => {
  assert.strictEqual(notif.parseConfig('restore_mode=bogus\n').restoreMode, 'baseline');
});
t('notifications serialize restore_mode round-trip', () => {
  const cfg = { enabled: true, lang: 'ru', restore: true, restoreMode: 'silent', rules: [] };
  const text = notif.serialize(cfg);
  assert.ok(text.indexOf('restore_mode=silent\n') >= 0);
  assert.strictEqual(notif.parseConfig(text).restoreMode, 'silent');
});
t('notifications serialize restore_mode sound round-trip', () => {
  const cfg = { enabled: true, lang: 'ru', restore: true, restoreMode: 'sound', rules: [] };
  const text = notif.serialize(cfg);
  assert.ok(text.indexOf('restore_mode=sound\n') >= 0);
  assert.strictEqual(notif.parseConfig(text).restoreMode, 'sound');
});
t('notifications serialize default restore_mode', () => {
  const cfg = { enabled: true, lang: 'ru', restore: true, rules: [] };
  assert.ok(notif.serialize(cfg).indexOf('restore_mode=baseline\n') >= 0);
});
t('notifications computeNext all-day ends at midnight', () => {
  const rules = [{ enabled: true, days: [1], start: '09:00', end: '09:00', mode: 0 }];
  const now = new Date(2026, 11, 21, 12, 0, 0);
  const next = notif.computeNext(rules, now);
  assert.strictEqual(next.kind, 'off');
  assert.strictEqual(next.date.getTime(), new Date(2026, 11, 22, 0, 0, 0).getTime());
});
t('notifications computeNext normal end', () => {
  const rules = [{ enabled: true, days: [1], start: '09:00', end: '17:00', mode: 0 }];
  const now = new Date(2026, 11, 21, 12, 0, 0);
  const next = notif.computeNext(rules, now);
  assert.strictEqual(next.kind, 'off');
  assert.strictEqual(next.date.getTime(), new Date(2026, 11, 21, 17, 0, 0).getTime());
});
t('notifications computeNext next start', () => {
  const rules = [{ enabled: true, days: [1], start: '09:00', end: '17:00', mode: 0 }];
  const now = new Date(2026, 11, 21, 8, 0, 0);
  const next = notif.computeNext(rules, now);
  assert.strictEqual(next.kind, 'on');
  assert.strictEqual(next.date.getTime(), new Date(2026, 11, 21, 9, 0, 0).getTime());
});

t('tasks parseAutostart reads the protected flag', () => {
  const apps = tasks.parseAutostart('P|com.app|1|0|0|0|0|0|0\nP|android|1|0|0|0|0|0|1\n');
  assert.strictEqual(apps.length, 2);
  assert.strictEqual(apps[0].protected, false);
  assert.strictEqual(apps[1].pkg, 'android');
  assert.strictEqual(apps[1].protected, true);
});

t('bt isBlocked requires both properties', () => {
  assert.strictEqual(bt.isBlocked({ prop_value: 'false', new_prop_value: 'false' }), true);
  assert.strictEqual(bt.isBlocked({ prop_value: 'false', new_prop_value: 'true' }), false);
  assert.strictEqual(bt.isBlocked({ prop_value: 'true', new_prop_value: 'false' }), false);
  assert.strictEqual(bt.isBlocked(null), false);
});

t('home chips are neutral before the first response', () => {
  const chips = home.buildHomeChips({}, 'ru');
  ['hosts', 'notifications', 'tasks', 'zram', 'bluetooth'].forEach((name) => {
    assert.strictEqual(chips[name].text, '…');
  });
  assert.strictEqual(chips.debloat.text, 'Отключение с бэкапом');
});

t('home hosts chip counts domains and marks live', () => {
  const chips = home.buildHomeChips({ hosts: { blocked: 5, subs_domains: 3, live: 1, paused: 0 } }, 'ru');
  assert.strictEqual(chips.hosts.text, '8 доменов');
  assert.strictEqual(chips.hosts.tone, 'on');
});

t('home hosts chip counts redirects too', () => {
  const chips = home.buildHomeChips({ hosts: { blocked: 0, mapped: 4, subs_domains: 0, live: 1, paused: 0 } }, 'ru');
  assert.strictEqual(chips.hosts.text, '4 доменов');
  assert.strictEqual(chips.hosts.tone, 'on');
});

t('home hosts chip sums blocked, redirected and subscription domains', () => {
  const chips = home.buildHomeChips({ hosts: { blocked: 2, mapped: 3, subs_domains: 4, live: 1, paused: 0 } }, 'en');
  assert.strictEqual(chips.hosts.text, '9 domains');
});

t('home hosts chip counts redirects from a string status', () => {
  const chips = home.buildHomeChips({ hosts: { blocked: '1', mapped: '2', subs_domains: '0', live: '1', paused: '0' } }, 'ru');
  assert.strictEqual(chips.hosts.text, '3 доменов');
});

t('home hosts chip marks pause', () => {
  const chips = home.buildHomeChips({ hosts: { blocked: 2, subs_domains: 0, live: 1, paused: 1 } }, 'ru');
  assert.ok(chips.hosts.text.indexOf('пауза') !== -1);
  assert.strictEqual(chips.hosts.tone, 'warn');
});

t('home hosts chip marks not applied', () => {
  const chips = home.buildHomeChips({ hosts: { blocked: 2, subs_domains: 0, live: 0, paused: 0 } }, 'ru');
  assert.ok(chips.hosts.text.indexOf('не применено') !== -1);
  assert.strictEqual(chips.hosts.tone, 'warn');
});

t('home hosts chip shows a dash on failure', () => {
  const chips = home.buildHomeChips({ hosts: null }, 'ru');
  assert.strictEqual(chips.hosts.text, '—');
  assert.strictEqual(chips.hosts.tone, 'warn');
});

t('home notif chip shows disabled', () => {
  const chips = home.buildHomeChips({ notif: { enabled: '0' } }, 'ru');
  assert.strictEqual(chips.notifications.text, 'выключен');
  assert.strictEqual(chips.notifications.tone, 'off');
});

t('home notif chip shows active until', () => {
  const chips = home.buildHomeChips({ notif: { enabled: '1', active: '1', next_kind: 'end', next_at: '17:00' } }, 'ru');
  assert.strictEqual(chips.notifications.text, 'активно до 17:00');
  assert.strictEqual(chips.notifications.tone, 'on');
});

t('home notif chip shows the next start', () => {
  const chips = home.buildHomeChips({ notif: { enabled: '1', active: '0', next_kind: 'start', next_at: '09:00' } }, 'ru');
  assert.strictEqual(chips.notifications.text, 'в 09:00');
});

t('home notif chip shows no rules', () => {
  const chips = home.buildHomeChips({ notif: { enabled: '1', active: '0', next_kind: 'none' } }, 'ru');
  assert.strictEqual(chips.notifications.text, 'нет правил');
});

t('home zram chip shows disabled', () => {
  const chips = home.buildHomeChips({ zram: { enabled: 'false' } }, 'ru');
  assert.strictEqual(chips.zram.text, 'выключен');
  assert.strictEqual(chips.zram.tone, 'off');
});

t('home zram chip shows swap usage', () => {
  const chips = home.buildHomeChips({ zram: { enabled: 'true', applied: '1', swap_used_mb: '512', swap_total_mb: '2048' } }, 'ru');
  assert.strictEqual(chips.zram.text, 'swap 0.5/2.0 ГБ');
  assert.strictEqual(chips.zram.tone, 'on');
});

t('home zram chip shows the reason', () => {
  const chips = home.buildHomeChips({ zram: { enabled: 'true', applied: '0', applied_reason: 'size' } }, 'ru');
  assert.strictEqual(chips.zram.text, 'не применено: размер');
  assert.strictEqual(chips.zram.tone, 'warn');
});

t('home zram chip keeps an unknown reason', () => {
  const chips = home.buildHomeChips({ zram: { enabled: 'true', applied: '0', applied_reason: 'weird' } }, 'ru');
  assert.ok(chips.zram.text.indexOf('weird') !== -1);
});

t('home bt chip shows blocked with bt state', () => {
  const chips = home.buildHomeChips({ bt: { enabled: 'true', prop_value: 'false', new_prop_value: 'false', bt_state: 'on' } }, 'ru');
  assert.strictEqual(chips.bluetooth.text, 'AVRCP заблокирован · BT вкл');
  assert.strictEqual(chips.bluetooth.tone, 'on');
});

t('home bt chip shows allowed', () => {
  const chips = home.buildHomeChips({ bt: { enabled: 'true', prop_value: 'true', new_prop_value: 'true', bt_state: 'off' } }, 'ru');
  assert.strictEqual(chips.bluetooth.text, 'AVRCP разрешён · BT выкл');
});

t('home bt chip shows disabled', () => {
  const chips = home.buildHomeChips({ bt: { enabled: 'false', bt_state: 'on' } }, 'ru');
  assert.strictEqual(chips.bluetooth.text, 'выключено · BT вкл');
  assert.strictEqual(chips.bluetooth.tone, 'off');
});

t('home tasks chip uses the cached list', () => {
  const chips = home.buildHomeChips({ tasks: { count: 12, at: '10:05' } }, 'ru');
  assert.strictEqual(chips.tasks.text, '12 приложений · 10:05');
});

t('home tasks chip falls back to the static text', () => {
  const chips = home.buildHomeChips({ tasks: null }, 'ru');
  assert.strictEqual(chips.tasks.text, 'Фоновые приложения и память');
});

t('home chips switch to English', () => {
  const chips = home.buildHomeChips({
    hosts: { blocked: 5, subs_domains: 3, live: 1, paused: 0 },
    notif: { enabled: '1', active: '1', next_kind: 'end', next_at: '17:00' }
  }, 'en');
  assert.strictEqual(chips.hosts.text, '8 domains');
  assert.strictEqual(chips.notifications.text, 'active until 17:00');
  assert.strictEqual(chips.debloat.text, 'Disable with backup');
});

function loadDebloatDb() {
  const file = path.join(__dirname, '..', 'module', 'webroot', 'debloat-db.js');
  const sandbox = { window: {} };
  vm.runInNewContext(fs.readFileSync(file, 'utf8'), sandbox);
  return sandbox.window.MM_DEBLOAT_DB;
}

t('debloat db has the expected shape and size', () => {
  const db = loadDebloatDb();
  assert.ok(db);
  assert.strictEqual(db.version, 1);
  assert.ok(db.packages && typeof db.packages === 'object');
  const pkgs = Object.keys(db.packages);
  assert.ok(pkgs.length >= 80 && pkgs.length <= 150, 'package count ' + pkgs.length);
});

t('debloat db entries have ru/en text, risk and oem', () => {
  const db = loadDebloatDb();
  Object.keys(db.packages).forEach((pkg) => {
    const entry = db.packages[pkg];
    assert.ok(entry.ru && typeof entry.ru.n === 'string' && entry.ru.n && entry.ru.d, pkg + ' ru');
    assert.ok(entry.en && typeof entry.en.n === 'string' && entry.en.n && entry.en.d, pkg + ' en');
    assert.ok(['safe', 'caution', 'danger'].indexOf(entry.risk) !== -1, pkg + ' risk');
    assert.ok(Array.isArray(entry.oem) && entry.oem.length > 0, pkg + ' oem');
    entry.oem.forEach((oem) => assert.ok(typeof oem === 'string' && oem, pkg + ' oem item'));
    assert.strictEqual(typeof entry.rec, 'boolean', pkg + ' rec');
  });
});

t('debloat db recommends only safe or caution packages', () => {
  const db = loadDebloatDb();
  Object.keys(db.packages).forEach((pkg) => {
    const entry = db.packages[pkg];
    if (entry.rec) assert.ok(entry.risk === 'safe' || entry.risk === 'caution', pkg + ' rec risk');
  });
});

t('debloat db does not include protected packages', () => {
  const taskRs = fs.readFileSync(path.join(__dirname, '..', 'rust', 'src', 'task.rs'), 'utf8');
  const match = taskRs.match(/PROTECTED_DEFAULT: &str =\s*"([^"]+)"/);
  assert.ok(match, 'PROTECTED_DEFAULT not found');
  const protectedPkgs = match[1].split(/\s+/).filter(Boolean);
  assert.ok(protectedPkgs.length > 0);
  const db = loadDebloatDb();
  protectedPkgs.forEach((pkg) => {
    assert.ok(!db.packages[pkg], 'protected package present: ' + pkg);
  });
});

if (failures.length) {
  console.error(failures.map((f) => 'FAIL ' + f).join('\n'));
  process.exit(1);
}
console.log('ui tests passed: ' + passed);
