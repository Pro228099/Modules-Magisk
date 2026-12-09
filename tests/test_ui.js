'use strict';

const assert = require('assert');
const { execFileSync } = require('child_process');
const path = require('path');
const ui = require(path.join(__dirname, '..', 'module', 'webroot', 'hosts.js'));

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

t('parseStatus parses', () => {
  const s = ui.parseStatus('{"exists":1,"blocked":2}');
  assert.strictEqual(s.blocked, 2);
});
t('parseStatus handles garbage', () => assert.strictEqual(ui.parseStatus('nope'), null));
t('parseList parses B/M', () => {
  const l = ui.parseList('B\t0.0.0.0\ta.com\nM\t1.2.3.4\tb.com\n');
  assert.deepStrictEqual(l, [
    { type: 'block', ip: '0.0.0.0', host: 'a.com' },
    { type: 'map', ip: '1.2.3.4', host: 'b.com' }
  ]);
});
t('parseList ignores short lines', () => assert.strictEqual(ui.parseList('junk\n\n').length, 0));

t('shQuote survives shell', () => {
  const value = "a'b c;$(echo pwn) `id` $HOME";
  const out = execFileSync('sh', ['-c', 'printf %s ' + ui.shQuote(value)]).toString();
  assert.strictEqual(out, value);
});

if (failures.length) {
  console.error(failures.map((f) => 'FAIL ' + f).join('\n'));
  process.exit(1);
}
console.log('ui tests passed: ' + passed);
