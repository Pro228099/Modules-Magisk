(function () {
  'use strict';

  // ---------- чистые функции (тестируются в tests/test_ui.js) ----------

  function num(value, fallback) {
    var n = Number(value);
    return isFinite(n) ? n : fallback;
  }

  function parseStatus(out) {
    var result = {};
    String(out || '').split(/\r?\n/).forEach(function (line) {
      var at = line.indexOf('=');
      if (at > 0) result[line.slice(0, at)] = line.slice(at + 1);
    });
    return result;
  }

  function parseAlgos(value) {
    return String(value || '').split(/\s+/).filter(function (part) { return !!part; });
  }

  function parseSwaps(out, device) {
    var result = { active: false, sizeMb: 0, usedMb: 0, priority: 0, node: '' };
    String(out || '').split(/\r?\n/).forEach(function (line, index) {
      if (index === 0 || !line.trim()) return;
      var parts = line.trim().split(/\s+/);
      if (parts.length < 5) return;
      var base = parts[0].split('/').pop();
      if (base !== device) return;
      result.active = true;
      result.node = parts[0];
      result.sizeMb = Math.round(num(parts[2], 0) / 1024);
      result.usedMb = Math.round(num(parts[3], 0) / 1024);
      result.priority = num(parts[4], 0);
    });
    return result;
  }

  function targetMb(status) {
    var mem = num(status && status.mem_total_mb, 0);
    var mb = num(status && status.size_mb, 0);
    var pct = num(status && status.size_percent, 0);
    var cur = num(status && status.disksize_mb, 0);
    var target;
    var clamp;
    if (mb > 0) {
      target = mb;
      clamp = true;
    } else if (pct > 0) {
      target = Math.floor(mem * pct / 100);
      clamp = true;
    } else {
      target = cur > 0 ? cur : Math.floor(mem * 50 / 100);
      clamp = cur <= 0;
    }
    if (clamp) {
      var min = 256;
      var max = mem > 0 ? mem * 2 : 0;
      if (target < min && (max === 0 || max >= min)) target = min;
      if (max > 0 && target > max) target = max;
    }
    return Math.max(0, Math.round(target));
  }

  function clampSizeMb(value, memTotalMb) {
    var v = Math.round(num(value, 0));
    var max = num(memTotalMb, 0) > 0 ? num(memTotalMb, 0) * 2 : 0;
    if (v < 256) v = 256;
    if (max > 0 && v > max) v = max;
    return v;
  }

  function sizePreset(status) {
    var mb = num(status && status.size_mb, 0);
    var pct = num(status && status.size_percent, 0);
    if (mb > 0) return 'custom';
    if (pct === 25 || pct === 50 || pct === 75 || pct === 100) return String(pct);
    if (pct > 0) return 'custom';
    return 'system';
  }

  function formatSize(mb, lang) {
    var v = num(mb, 0);
    if (v <= 0) return lang === 'en' ? '0 MB' : '0 МБ';
    var unit = lang === 'en' ? ' GB' : ' ГБ';
    if (v >= 1024) {
      var gb = v / 1024;
      var text = gb >= 10 ? gb.toFixed(1) : gb.toFixed(2);
      text = text.replace(/\.0+$/, '').replace(/(\.\d)0$/, '$1');
      return text + unit;
    }
    return Math.round(v) + (lang === 'en' ? ' MB' : ' МБ');
  }

  var ALGO_DESC = {
    ru: {
      auto: 'Авто: zstd, если ядро поддерживает, иначе lz4, затем lzo-rle или lzo.',
      zstd: 'zstd: лучшее сжатие, немного выше нагрузка на CPU.',
      lz4: 'lz4: быстрое сжатие, средняя экономия RAM.',
      'lzo-rle': 'lzo-rle: самое быстрое, слабее сжимает; часто есть на старых ядрах.',
      lzo: 'lzo: старый алгоритм, слабее lzo-rle.',
      deflate: 'deflate: хорошее сжатие, но медленнее.',
      unknown: 'Алгоритм поддерживается ядром. Сравните скорость и степень сжатия.'
    },
    en: {
      auto: 'Auto: zstd when the kernel supports it, otherwise lz4, then lzo-rle or lzo.',
      zstd: 'zstd: best compression, slightly higher CPU load.',
      lz4: 'lz4: fast compression, average RAM savings.',
      'lzo-rle': 'lzo-rle: fastest, weaker compression; common on older kernels.',
      lzo: 'lzo: legacy algorithm, weaker than lzo-rle.',
      deflate: 'deflate: good compression, but slower.',
      unknown: 'The kernel supports this algorithm. Compare speed and compression.'
    }
  };

  function algoDescription(algo, lang) {
    var table = ALGO_DESC[lang] || ALGO_DESC.ru;
    return table[algo] || table.unknown;
  }

  function validVm(key, value) {
    if (value === '' || value == null) return true;
    if (!/^\d+$/.test(String(value))) return false;
    var limits = {
      swappiness: 200,
      page_cluster: 6,
      vfs_cache_pressure: 1000,
      watermark_boost_factor: 1000000,
      watermark_scale_factor: 1000000
    };
    var max = limits[key];
    return max != null && Number(value) <= max;
  }

  function statusHint(status, lang) {
    if (!status) return { key: 'unknown' };
    var supported = status.supported === '1';
    var configured = status.configured === 'true';
    var enabled = status.enabled === 'true';
    var applied = status.applied === '1';
    if (!supported) return { key: 'hintUnsupported' };
    if (!configured) return { key: 'hintNotConfigured' };
    if (!enabled) return { key: 'hintDisabled' };
    if (applied) return { key: 'hintEnabled' };
    var reason = status.applied_reason || '';
    if (reason === 'size') {
      return { key: 'hintReasonSize', params: {
        cur: formatSize(num(status.disksize_mb, 0), lang),
        target: formatSize(targetMb(status), lang)
      } };
    }
    if (reason === 'algo') {
      return { key: 'hintReasonAlgo', params: {
        cur: status.algo_effective || '—',
        target: status.algo_target || '—'
      } };
    }
    if (reason === 'mem_limit') {
      return { key: 'hintReasonMemLimit', params: {
        cur: status.mem_limit_mb || '0',
        target: status.mem_limit_cfg_mb || '0'
      } };
    }
    if (reason === 'vm') {
      return { key: 'hintReasonVm', params: { key: status.vm_fail_key || 'ro.lmk.*' } };
    }
    if (reason === 'swap_off') return { key: 'hintReasonSwapOff' };
    return { key: 'hintNotApplied' };
  }

  function lmkdHint(status) {
    if (!status) return { key: 'unknown' };
    if (status.lmkd_running !== '1') return { key: 'lmkdNotRunning' };
    if (status.lmkd_enabled !== 'true') return { key: 'lmkdOff' };
    var applied = status.lmkd_applied === '1';
    if (!applied && status.lmkd_fail_key === 'LMKD_PRESET') {
      return {
        key: 'lmkdNotAppliedPreset',
        applied: false,
        preset: status.lmkd_preset || 'custom',
        failKey: ''
      };
    }
    return {
      key: applied ? 'lmkdApplied' : 'lmkdNotAppliedKey',
      applied: applied,
      preset: status.lmkd_preset || 'custom',
      failKey: status.lmkd_fail_key || 'ro.lmk.*'
    };
  }

  if (typeof document === 'undefined') {
    if (typeof module !== 'undefined' && module.exports) {
      module.exports = {
        parseStatus: parseStatus,
        parseAlgos: parseAlgos,
        parseSwaps: parseSwaps,
        targetMb: targetMb,
        clampSizeMb: clampSizeMb,
        sizePreset: sizePreset,
        formatSize: formatSize,
        algoDescription: algoDescription,
        validVm: validVm,
        statusHint: statusHint,
        lmkdHint: lmkdHint
      };
    }
    return;
  }

  var MM = window.MM;

  var I18N = {
    ru: {
      status: 'Статус',
      moduleEnabled: 'Управлять zram',
      moduleEnabledHint: 'Swap в сжатой памяти. Выключение полностью отключает swap.',
      autoStart: 'Применять при загрузке',
      autoStartHint: 'После перезагрузки применить выбранное состояние, когда система уже настроит zram. Работает, только пока «Управлять zram» включено.',
      device: 'Устройство',
      deviceSelect: 'Устройство',
      deviceAuto: 'Авто (zram0, иначе активный)',
      size: 'Размер',
      algorithm: 'Алгоритм',
      compression: 'Сжатие',
      used: 'Занято',
      swap: 'Swap',
      sizeLabel: 'Размер',
      sizeEconomy: 'Экономный · 25% RAM',
      sizeBalanced: 'Сбалансированный · 50% RAM',
      sizeAggressive: 'Агрессивный · 75% RAM',
      sizeFull: 'Максимальный · 100% RAM',
      sizeSystem: 'Системный · не менять',
      sizeCustom: 'Свой размер…',
      sizeMbLabel: 'Свой размер, МБ',
      algoLabel: 'Алгоритм',
      algoAuto: 'Авто (рекомендуется)',
      priorityLabel: 'Приоритет swap',
      memLimitLabel: 'Лимит памяти, МБ (0 — не менять)',
      swappinessHint: 'Насколько агрессивно ядро выгружает анонимные страницы в swap. Для zram обычно 100–150; 0 — не выгружать.',
      pageClusterHint: 'Сколько страниц читать за один swap-in (2^n). Для zram лучше 0 — по одной странице.',
      advanced: 'Дополнительно (vm.*)',
      vfsHint: 'Насколько агрессивно ядро освобождает кэш dentry/inode. 100 — баланс; выше — агрессивнее. Пусто — не менять.',
      wmHint: 'watermark_boost_factor — boost резерва при фрагментации (0 отключает). watermark_scale_factor — размер резерва памяти. Пусто — не менять.',
      applyNow: 'Применить сейчас',
      restoreSystem: 'Сбросить к системному',
      swapOff: 'Выключить swap',
      refresh: 'Обновить',
      applyHint: 'Изменения размера и алгоритма вступают в силу после «Применить сейчас».',
      logTitle: 'Лог',
      refreshLog: 'Обновить',
      stateOn: 'Управление включено',
      stateOff: 'Swap выключен',
      stateNotConfigured: 'Ещё не настроено',
      appliedYes: 'Активно',
      appliedNo: 'Не применено',
      notConfigured: 'Не настроено',
      on: 'Вкл',
      off: 'Выкл',
      unknown: '—',
      yes: 'Да',
      no: 'Нет',
      saved: 'Сохранено',
      enabledToast: 'Zram включён',
      disabledToast: 'Swap выключен',
      restoredToast: 'Системные настройки восстановлены',
      appliedToast: 'Настройки применены',
      confirmDisable: 'Полностью выключить swap? Подкачки не будет до включения или перезагрузки; на малой RAM возможен OOM.',
      confirmSwapOff: 'Полностью выключить swap? Подкачки не будет до включения или перезагрузки; на малой RAM возможен OOM.',
      confirmRestore: 'Вернуть системные настройки zram и перестать управлять? Модуль больше не будет применять свои значения при загрузке.',
      confirmResize: 'Изменить размер или алгоритм zram? Текущий swap будет выключен, страницы вернутся в RAM. Возможен кратковременный лаг.',
      noBridge: 'Нет root-моста',
      error: 'Ошибка: {e}',
      numberRequired: 'Введите число',
      logEmpty: '(лог пуст)',
      hintEnabled: 'Zram активен и совпадает с настройками.',
      hintDisabled: 'Swap выключен. Включите «Управлять zram», чтобы создать swap в сжатой памяти.',
      hintUnsupported: 'В ядре нет zram или /sys/block/zram0. Модуль ничего не меняет.',
      hintNotConfigured: 'Модуль ещё не управляет zram. Включите «Управлять zram», чтобы применить настройки.',
      hintPending: 'Настройки сохранены, но ещё не применены. Сейчас {cur}, цель {target}.',
      hintReasonSize: 'Не применено: размер. Сейчас {cur}, цель {target}.',
      hintReasonAlgo: 'Не применено: алгоритм. Сейчас {cur}, цель {target}.',
      hintReasonMemLimit: 'Не применено: mem_limit. Сейчас {cur} МБ, цель {target} МБ.',
      hintReasonVm: 'Не применено: {key}. Значение не совпало или не записалось. Проверьте лог.',
      hintReasonSwapOff: 'Swap выключен. Нажмите «Применить сейчас», чтобы включить.',
      hintNotApplied: 'Настройки сохранены, но не применены. Проверьте лог.',
      hintSystemMode: 'Размер не меняется: остаётся системный {cur}.',
      otherSwapHint: 'Система также использует swap-файл на {size}. Модуль управляет только zram; чтобы оставить только zram, отключите «Расширение памяти» в настройках.',
      vendorSwapHint: 'Обнаружен вендорский swap-service (Xiaomi Integrated Memory Swap). Он может перезаписывать размер zram0; отключите «Расширение памяти» в настройках.',
      vendorTitle: 'Вендорский swap (Xiaomi)',
      vendorStopBoot: 'Останавливать при загрузке',
      vendorStopBootHint: 'Останавливать vendor.swap-hal в service.sh, чтобы он не перезаписывал zram0. Применится после перезагрузки.',
      vendorStopNow: 'Остановить сейчас',
      vendorStartNow: 'Запустить обратно',
      vendorHint: 'Xiaomi Integrated Memory Swap (vendor.swap-hal) может перезаписывать размер zram0. Остановка отключит его; вернуть — кнопкой или перезагрузкой.',
      vendorState: 'Сервис {service}: {state}',
      vendorRunning: 'работает',
      vendorStopped: 'остановлен',
      vendorStopConfirm: 'Остановить vendor.swap-hal? Xiaomi Integrated Memory Swap перестанет управлять swap, пока вы не запустите его обратно или не перезагрузитесь.',
      vendorStartConfirm: 'Запустить vendor.swap-hal обратно? Он может снова перезаписать размер zram0.',
      vendorStartBlocked: 'Сначала выключите «Останавливать при загрузке», иначе сервис снова остановится после перезагрузки.',
      vendorBootSaved: 'Сохранено. Применится после перезагрузки.',
      vendorStoppedToast: 'Вендорский swap остановлен, zram применён',
      vendorStartedToast: 'Вендорский swap запущен обратно',
      version: 'Версия',
      unavailable: '(недоступен)',
      sizeHintSystem: 'Оставить текущий системный размер: {cur}.',
      sizeHintSystemEmpty: 'Системного zram нет. При включении будет создан размер 50% RAM.',
      sizeHintCustom: '{mb} МБ. Максимум для этого устройства — {max} МБ (200% RAM).',
      sizeHintTarget: '≈ {mb} МБ ({pct}% RAM).',
      noOriginal: 'Нет сохранённого системного состояния. Перезагрузите устройство или включите модуль заново.',
      lmkdTitle: 'LMKD — мягкое ослабление (осторожно)',
      lmkdEnabled: 'Ослаблять LMKD',
      lmkdEnabledHint: 'LMKD решает, когда убивать приложения. Ослабление даёт zram заполниться сильнее, но слишком сильное может вызвать лаги и OOM.',
      lmkdBoot: 'Применять при загрузке',
      lmkdBootHint: 'Выставлять ro.lmk.* в post-fs-data, до старта lmkd.',
      lmkdPreset: 'Пресет',
      lmkdPresetLight: 'Мягкое · swap 5% · PSI 100/1000 мс',
      lmkdPresetBalanced: 'Среднее · swap 3% · PSI 150/1200 мс',
      lmkdPresetAggressive: 'Сильное · swap 2% · PSI 200/1500 мс',
      lmkdPresetCustom: 'Свои значения',
      lmkdPresetDescLight: 'Мягкое: минимальное вмешательство, безопасный старт.',
      lmkdPresetDescBalanced: 'Среднее: заметнее держит приложения, может добавлять лаги.',
      lmkdPresetDescAggressive: 'Сильное: максимум удержания, высокий риск лагов/OOM.',
      lmkdPresetDescCustom: 'Свои значения: поля ниже можно менять вручную.',
      lmkdPresetHint: '{desc} Значения: swap_free_low={swap}%, psi_partial={partial} мс, psi_complete={complete} мс, use_psi=true, critical_upgrade=false, use_minfree_levels=false.',
      notChange: 'не менять',
      lmkdHint: 'Пресеты задают swap_free_low_percentage, psi_partial_stall_ms, psi_complete_stall_ms, use_psi, critical_upgrade и use_minfree_levels. Остальные поля — для тонкой настройки. «Применить LMKD» перезапускает lmkd, чтобы он перечитал свойства; это может кратко повлиять на управление памятью.',
      lmkdApply: 'Применить LMKD',
      lmkdRestore: 'Вернуть системные',
      lmkdRunning: 'LMKD работает',
      lmkdNotRunning: 'LMKD не найден',
      lmkdOff: 'ослабление выключено',
      lmkdApplied: 'применено',
      lmkdNotApplied: 'не применено',
      lmkdNotAppliedKey: 'не применено: {key}',
      lmkdNotAppliedPreset: 'не применено: пресет не заполнен',
      lmkdRestartConfirm: 'Применить настройки LMKD и перезапустить lmkd? Это может кратко повлиять на управление памятью.',
      lmkdRestoreConfirm: 'Вернуть системные значения ro.lmk.* и выключить ослабление? lmkd будет перезапущен.',
      lmkdAppliedToast: 'LMKD обновлён, lmkd перезапущен',
      lmkdRestoredToast: 'Системные значения LMKD восстановлены'
    },
    en: {
      status: 'Status',
      moduleEnabled: 'Manage zram',
      moduleEnabledHint: 'Swap in compressed memory. Turning it off fully disables swap.',
      autoStart: 'Apply on boot',
      autoStartHint: 'After reboot apply the selected state once the system has configured zram. Only applies while "Manage zram" is on.',
      device: 'Device',
      deviceSelect: 'Device',
      deviceAuto: 'Auto (zram0, otherwise active)',
      size: 'Size',
      algorithm: 'Algorithm',
      compression: 'Compression',
      used: 'Used',
      swap: 'Swap',
      sizeLabel: 'Size',
      sizeEconomy: 'Economy · 25% RAM',
      sizeBalanced: 'Balanced · 50% RAM',
      sizeAggressive: 'Aggressive · 75% RAM',
      sizeFull: 'Full · 100% RAM',
      sizeSystem: 'System · keep current',
      sizeCustom: 'Custom size…',
      sizeMbLabel: 'Custom size, MB',
      algoLabel: 'Algorithm',
      algoAuto: 'Auto (recommended)',
      priorityLabel: 'Swap priority',
      memLimitLabel: 'Memory limit, MB (0 = do not change)',
      swappinessHint: 'How aggressively the kernel moves anonymous pages to swap. For zram usually 100–150; 0 disables swapping.',
      pageClusterHint: 'Pages read per swap-in (2^n). For zram 0 is best — one page at a time.',
      advanced: 'Advanced (vm.*)',
      vfsHint: 'How aggressively the kernel reclaims dentry/inode cache. 100 is balanced; higher is more aggressive. Empty — do not change.',
      wmHint: 'watermark_boost_factor — reserve boost under fragmentation (0 disables). watermark_scale_factor — memory reserve size. Empty — do not change.',
      applyNow: 'Apply now',
      restoreSystem: 'Restore system',
      swapOff: 'Turn swap off',
      refresh: 'Refresh',
      applyHint: 'Size and algorithm changes take effect after “Apply now”.',
      logTitle: 'Log',
      refreshLog: 'Refresh',
      stateOn: 'Management enabled',
      stateOff: 'Swap is off',
      stateNotConfigured: 'Not configured yet',
      appliedYes: 'Active',
      appliedNo: 'Not applied',
      notConfigured: 'Not configured',
      on: 'On',
      off: 'Off',
      unknown: '—',
      yes: 'Yes',
      no: 'No',
      saved: 'Saved',
      enabledToast: 'Zram enabled',
      disabledToast: 'Swap disabled',
      restoredToast: 'System settings restored',
      appliedToast: 'Settings applied',
      confirmDisable: 'Turn swap off completely? There will be no swap until you enable it again or reboot; low-RAM devices may hit OOM.',
      confirmSwapOff: 'Turn swap off completely? There will be no swap until you enable it again or reboot; low-RAM devices may hit OOM.',
      confirmRestore: 'Restore the system zram settings and stop managing it? The module will no longer apply its values on boot.',
      confirmResize: 'Change zram size or algorithm? Current swap will be turned off and pages returned to RAM. A short lag is possible.',
      noBridge: 'No root bridge',
      error: 'Error: {e}',
      numberRequired: 'Enter a number',
      logEmpty: '(log is empty)',
      hintEnabled: 'Zram is active and matches the settings.',
      hintDisabled: 'Swap is off. Enable “Manage zram” to create swap in compressed memory.',
      hintUnsupported: 'The kernel has no zram or /sys/block/zram0. The module changes nothing.',
      hintNotConfigured: 'The module does not manage zram yet. Enable “Manage zram” to apply the settings.',
      hintPending: 'Settings are saved but not applied. Current {cur}, target {target}.',
      hintReasonSize: 'Not applied: size. Current {cur}, target {target}.',
      hintReasonAlgo: 'Not applied: algorithm. Current {cur}, target {target}.',
      hintReasonMemLimit: 'Not applied: mem_limit. Current {cur} MB, target {target} MB.',
      hintReasonVm: 'Not applied: {key}. The value did not match or did not stick. Check the log.',
      hintReasonSwapOff: 'Swap is off. Press “Apply now” to enable it.',
      hintNotApplied: 'Settings are saved but not applied. Check the log.',
      hintSystemMode: 'Size is left unchanged: keeping the system value {cur}.',
      otherSwapHint: 'The system also uses a swap file of {size}. The module manages zram only; disable Memory Extension in settings to keep zram only.',
      vendorSwapHint: 'Vendor swap-service detected (Xiaomi Integrated Memory Swap). It may overwrite zram0 size; disable Memory Extension in settings.',
      vendorTitle: 'Vendor swap (Xiaomi)',
      vendorStopBoot: 'Stop on boot',
      vendorStopBootHint: 'Stop vendor.swap-hal in service.sh so it cannot overwrite zram0. Applies after reboot.',
      vendorStopNow: 'Stop now',
      vendorStartNow: 'Start back',
      vendorHint: 'Xiaomi Integrated Memory Swap (vendor.swap-hal) may overwrite zram0 size. Stopping it disables the feature; use the button or reboot to restore it.',
      vendorState: 'Service {service}: {state}',
      vendorRunning: 'running',
      vendorStopped: 'stopped',
      vendorStopConfirm: 'Stop vendor.swap-hal? Xiaomi Integrated Memory Swap will stop managing swap until you start it back or reboot.',
      vendorStartConfirm: 'Start vendor.swap-hal back? It may overwrite zram0 size again.',
      vendorStartBlocked: 'Turn off “Stop on boot” first, otherwise the service will be stopped again after reboot.',
      vendorBootSaved: 'Saved. Applies after reboot.',
      vendorStoppedToast: 'Vendor swap stopped, zram applied',
      vendorStartedToast: 'Vendor swap started back',
      version: 'Version',
      unavailable: '(unavailable)',
      sizeHintSystem: 'Keep the current system size: {cur}.',
      sizeHintSystemEmpty: 'There is no system zram. Enabling will create a 50% RAM device.',
      sizeHintCustom: '{mb} MB. The maximum for this device is {max} MB (200% RAM).',
      sizeHintTarget: '≈ {mb} MB ({pct}% RAM).',
      noOriginal: 'No saved system state. Reboot the device or enable the module again.',
      lmkdTitle: 'LMKD — gentle relaxation (careful)',
      lmkdEnabled: 'Relax LMKD',
      lmkdEnabledHint: 'LMKD decides when to kill apps. Relaxation lets zram fill more, but too much can cause lag and OOM.',
      lmkdBoot: 'Apply on boot',
      lmkdBootHint: 'Set ro.lmk.* in post-fs-data before lmkd starts.',
      lmkdPreset: 'Preset',
      lmkdPresetLight: 'Light · swap 5% · PSI 100/1000 ms',
      lmkdPresetBalanced: 'Balanced · swap 3% · PSI 150/1200 ms',
      lmkdPresetAggressive: 'Strong · swap 2% · PSI 200/1500 ms',
      lmkdPresetCustom: 'Custom',
      lmkdPresetDescLight: 'Light: minimal intervention, a safe start.',
      lmkdPresetDescBalanced: 'Balanced: holds apps longer, may add lag.',
      lmkdPresetDescAggressive: 'Strong: maximum retention, high risk of lag/OOM.',
      lmkdPresetDescCustom: 'Custom: edit the fields below manually.',
      lmkdPresetHint: '{desc} Values: swap_free_low={swap}%, psi_partial={partial} ms, psi_complete={complete} ms, use_psi=true, critical_upgrade=false, use_minfree_levels=false.',
      notChange: 'do not change',
      lmkdHint: 'Presets set swap_free_low_percentage, psi_partial_stall_ms, psi_complete_stall_ms, use_psi, critical_upgrade and use_minfree_levels. Other fields are for fine tuning. “Apply LMKD” restarts lmkd so it rereads the properties; this may briefly affect memory management.',
      lmkdApply: 'Apply LMKD',
      lmkdRestore: 'Restore system',
      lmkdRunning: 'LMKD is running',
      lmkdNotRunning: 'LMKD not found',
      lmkdOff: 'relaxation is off',
      lmkdApplied: 'applied',
      lmkdNotApplied: 'not applied',
      lmkdNotAppliedKey: 'not applied: {key}',
      lmkdNotAppliedPreset: 'not applied: preset is incomplete',
      lmkdRestartConfirm: 'Apply LMKD settings and restart lmkd? This may briefly affect memory management.',
      lmkdRestoreConfirm: 'Restore the system ro.lmk.* values and turn relaxation off? lmkd will be restarted.',
      lmkdAppliedToast: 'LMKD updated, lmkd restarted',
      lmkdRestoredToast: 'System LMKD values restored'
    }
  };

  var state = {
    lang: 'ru',
    bridge: false,
    modDir: '/data/adb/modules/modules_magisk',
    status: null,
    formLoaded: false,
    lmkdLoaded: false,
    busy: false,
    inited: false
  };

  var ZRAM_CONTROLS = [
    'z-enabled', 'z-auto-start', 'z-size-preset', 'z-size-mb', 'z-algo',
    'z-swappiness', 'z-page-cluster', 'z-priority', 'z-mem-limit',
    'z-vfs', 'z-wm-boost', 'z-wm-scale', 'z-apply', 'z-restore', 'z-swapoff'
  ];
  var LMKD_CONTROLS = [
    'z-lmkd-enabled', 'z-lmkd-boot', 'z-lmkd-preset', 'z-lmkd-use-psi',
    'z-lmkd-swap-low', 'z-lmkd-psi-partial', 'z-lmkd-psi-complete',
    'z-lmkd-critical', 'z-lmkd-minfree', 'z-lmkd-kill-heaviest',
    'z-lmkd-kill-timeout', 'z-lmkd-thr-min', 'z-lmkd-thr-max',
    'z-lmkd-upgrade', 'z-lmkd-downgrade', 'z-lmkd-apply', 'z-lmkd-restore'
  ];
  var VENDOR_CONTROLS = ['z-vendor-stop-boot', 'z-vendor-stop-now', 'z-vendor-start-now'];
  var DEVICE_CONTROLS = ['z-device-select'];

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
    var root = $('panel-zram');
    if (!root) return;
    Array.prototype.forEach.call(root.querySelectorAll('[data-i18n-z]'), function (el) {
      el.textContent = t(el.getAttribute('data-i18n-z'));
    });
  }

  function isActive() {
    var panel = $('panel-zram');
    return panel && !panel.hidden;
  }

  function syncSupported() {
    if (state.busy) return;
    var zramOk = state.bridge && state.status && state.status.supported === '1';
    MM.setDisabled(ZRAM_CONTROLS, !zramOk);
    MM.setDisabled(DEVICE_CONTROLS, !state.bridge);
    MM.setDisabled(LMKD_CONTROLS, !state.bridge);
    MM.setDisabled(VENDOR_CONTROLS, !state.bridge);
  }

  function setBusy(value) {
    state.busy = value;
    MM.setDisabled(ZRAM_CONTROLS.concat(DEVICE_CONTROLS).concat(LMKD_CONTROLS).concat(VENDOR_CONTROLS).concat(['z-refresh', 'z-log-refresh']), value);
    if (!value) syncSupported();
  }

  function rebuildAlgoOptions(desired) {
    var sel = $('z-algo');
    if (!sel) return;
    var current = desired || sel.value || 'auto';
    var status = state.status || {};
    var algos = parseAlgos(status.algo_available);
    sel.innerHTML = '';
    var auto = document.createElement('option');
    auto.value = 'auto';
    auto.textContent = t('algoAuto');
    sel.appendChild(auto);
    algos.forEach(function (algo) {
      var opt = document.createElement('option');
      opt.value = algo;
      opt.textContent = algo;
      sel.appendChild(opt);
    });
    if (current !== 'auto' && algos.indexOf(current) === -1) {
      var extra = document.createElement('option');
      extra.value = current;
      extra.textContent = current + ' ' + t('unavailable');
      sel.appendChild(extra);
    }
    sel.value = current;
  }

  function updateAlgoDesc() {
    var sel = $('z-algo');
    var desc = $('z-algo-desc');
    if (sel && desc) desc.textContent = algoDescription(sel.value, state.lang);
  }

  function updateSizeHint() {
    var hint = $('z-size-hint');
    var preset = $('z-size-preset');
    if (!hint || !preset) return;
    var status = state.status || {};
    var mem = num(status.mem_total_mb, 0);
    var current = formatSize(status.disksize_mb, state.lang);
    if (preset.value === 'system') {
      hint.textContent = num(status.disksize_mb, 0) > 0
        ? t('sizeHintSystem', { cur: current })
        : t('sizeHintSystemEmpty');
    } else if (preset.value === 'custom') {
      var input = $('z-size-mb');
      var mb = clampSizeMb(input ? input.value : 0, mem);
      hint.textContent = t('sizeHintCustom', { mb: mb, max: mem * 2 });
    } else {
      var pct = num(preset.value, 50);
      hint.textContent = t('sizeHintTarget', { mb: Math.floor(mem * pct / 100), pct: pct });
    }
  }

  function populateForm(status) {
    var enabled = $('z-enabled');
    var autoStart = $('z-auto-start');
    var preset = $('z-size-preset');
    var sizeMb = $('z-size-mb');
    var wrap = $('z-size-mb-wrap');
    if (!enabled || !autoStart || !preset || !sizeMb || !wrap) return;

    enabled.checked = status.enabled === 'true';
    autoStart.checked = status.auto_start === 'true';

    var mode = sizePreset(status);
    preset.value = mode;
    wrap.hidden = mode !== 'custom';
    if (mode === 'custom') {
      sizeMb.value = num(status.size_mb, 0) > 0 ? status.size_mb : targetMb(status);
    } else {
      sizeMb.value = '';
    }

    rebuildAlgoOptions(status.algo || 'auto');
    $('z-swappiness').value = status.swappiness != null ? status.swappiness : '';
    $('z-page-cluster').value = status.page_cluster != null ? status.page_cluster : '';
    $('z-priority').value = status.priority_cfg != null ? status.priority_cfg
      : (status.priority != null ? status.priority : '');
    $('z-mem-limit').value = status.mem_limit_cfg_mb != null ? status.mem_limit_cfg_mb
      : (status.mem_limit_mb != null ? status.mem_limit_mb : '');
    $('z-vfs').value = status.vfs_cache_pressure || '';
    $('z-wm-boost').value = status.watermark_boost_factor || '';
    $('z-wm-scale').value = status.watermark_scale_factor || '';

    state.formLoaded = true;
    updateSizeHint();
    updateAlgoDesc();
    populateDevices(status);
    populateLmkd(status);
    populateVendor(status);
  }

  function populateDevices(status) {
    var sel = $('z-device-select');
    if (!sel) return;
    var current = (status && (status.device_cfg || status.device)) || 'zram0';
    var list = String((status && status.devices) || '').split(/\s+/).filter(function (part) { return !!part; });
    if (!list.length && status && status.device) list = [status.device];
    var seen = {};
    sel.innerHTML = '';
    function add(value, label) {
      if (!value || seen[value]) return;
      seen[value] = 1;
      var option = document.createElement('option');
      option.value = value;
      option.textContent = label;
      sel.appendChild(option);
    }
    add('auto', t('deviceAuto'));
    list.forEach(function (device) { add(device, device); });
    if (current !== 'auto' && !seen[current]) add(current, current);
    sel.value = current;
  }

  function saveDevice(value) {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl('set DEVICE ' + MM.shQuote(value)).then(function () {
      MM.toast(t('saved'));
      state.formLoaded = false;
      return refreshStatus(true);
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    });
  }

  var LMKD_PRESET_LABELS = {
    light: 'lmkdPresetLight',
    balanced: 'lmkdPresetBalanced',
    aggressive: 'lmkdPresetAggressive',
    custom: 'lmkdPresetCustom'
  };

  var LMKD_PRESETS = {
    light: { swapFreeLow: 5, psiPartial: 100, psiComplete: 1000, usePsi: 'true', critical: 'false', minfree: 'false' },
    balanced: { swapFreeLow: 3, psiPartial: 150, psiComplete: 1200, usePsi: 'true', critical: 'false', minfree: 'false' },
    aggressive: { swapFreeLow: 2, psiPartial: 200, psiComplete: 1500, usePsi: 'true', critical: 'false', minfree: 'false' }
  };

  var LMKD_LIMITS = {
    LMKD_SWAP_FREE_LOW: 100,
    LMKD_PSI_PARTIAL_MS: 10000,
    LMKD_PSI_COMPLETE_MS: 10000,
    LMKD_THR_MIN: 100,
    LMKD_THR_MAX: 100,
    LMKD_UPGRADE_PRESSURE: 100,
    LMKD_DOWNGRADE_PRESSURE: 100,
    LMKD_KILL_TIMEOUT_MS: 10000
  };

  function fillLmkdPreset(preset) {
    var values = LMKD_PRESETS[preset];
    if (!values) return;
    $('z-lmkd-use-psi').value = values.usePsi;
    $('z-lmkd-swap-low').value = values.swapFreeLow;
    $('z-lmkd-psi-partial').value = values.psiPartial;
    $('z-lmkd-psi-complete').value = values.psiComplete;
    $('z-lmkd-critical').value = values.critical;
    $('z-lmkd-minfree').value = values.minfree;
    $('z-lmkd-thr-min').value = '';
    $('z-lmkd-thr-max').value = '';
    $('z-lmkd-upgrade').value = '';
    $('z-lmkd-downgrade').value = '';
    $('z-lmkd-kill-heaviest').value = '';
    $('z-lmkd-kill-timeout').value = '';
  }

  function updateLmkdPresetHint() {
    var select = $('z-lmkd-preset');
    var hint = $('z-lmkd-preset-hint');
    if (!select || !hint) return;
    var preset = select.value;
    var values = LMKD_PRESETS[preset];
    if (!values) {
      hint.textContent = t('lmkdPresetDescCustom');
      return;
    }
    var descKey = 'lmkdPresetDesc' + preset.charAt(0).toUpperCase() + preset.slice(1);
    hint.textContent = t('lmkdPresetHint', {
      desc: t(descKey),
      swap: values.swapFreeLow,
      partial: values.psiPartial,
      complete: values.psiComplete
    });
  }

  function renderLmkd(status) {
    var el = $('z-lmkd-status');
    if (!el) return;
    if (!state.bridge) {
      el.textContent = t('noBridge');
      return;
    }
    if (!status) {
      el.textContent = t('unknown');
      return;
    }
    var view = lmkdHint(status);
    if (view.key === 'lmkdNotRunning') {
      el.textContent = t('lmkdNotRunning');
      return;
    }
    if (view.key === 'lmkdOff') {
      el.textContent = t('lmkdRunning') + ' · ' + t('lmkdOff');
      return;
    }
    var presetKey = LMKD_PRESET_LABELS[view.preset] || 'lmkdPresetCustom';
    var appliedText;
    if (view.applied) appliedText = t('lmkdApplied');
    else if (view.key === 'lmkdNotAppliedPreset') appliedText = t('lmkdNotAppliedPreset');
    else appliedText = t('lmkdNotAppliedKey', { key: view.failKey });
    el.textContent = t('lmkdRunning') + ' · ' + t(presetKey) + ' · ' + appliedText;
  }

  function populateLmkd(status) {
    if (!status) return;
    var enabled = $('z-lmkd-enabled');
    var boot = $('z-lmkd-boot');
    if (!enabled || !boot) return;
    enabled.checked = status.lmkd_enabled === 'true';
    boot.checked = status.lmkd_auto_start === 'true';
    var preset = status.lmkd_preset || 'light';
    $('z-lmkd-preset').value = preset;
    if (preset !== 'custom') {
      fillLmkdPreset(preset);
    } else {
      ['z-lmkd-use-psi', 'z-lmkd-swap-low', 'z-lmkd-psi-partial', 'z-lmkd-psi-complete',
        'z-lmkd-critical', 'z-lmkd-minfree', 'z-lmkd-kill-heaviest', 'z-lmkd-kill-timeout',
        'z-lmkd-thr-min', 'z-lmkd-thr-max', 'z-lmkd-upgrade', 'z-lmkd-downgrade'].forEach(function (id) {
        $(id).value = '';
      });
    }
    if (status.lmkd_use_psi) $('z-lmkd-use-psi').value = status.lmkd_use_psi;
    if (status.lmkd_swap_free_low) $('z-lmkd-swap-low').value = status.lmkd_swap_free_low;
    if (status.lmkd_psi_partial_ms) $('z-lmkd-psi-partial').value = status.lmkd_psi_partial_ms;
    if (status.lmkd_psi_complete_ms) $('z-lmkd-psi-complete').value = status.lmkd_psi_complete_ms;
    if (status.lmkd_critical_upgrade) $('z-lmkd-critical').value = status.lmkd_critical_upgrade;
    if (status.lmkd_use_minfree) $('z-lmkd-minfree').value = status.lmkd_use_minfree;
    if (status.lmkd_kill_heaviest) $('z-lmkd-kill-heaviest').value = status.lmkd_kill_heaviest;
    if (status.lmkd_kill_timeout_ms) $('z-lmkd-kill-timeout').value = status.lmkd_kill_timeout_ms;
    if (status.lmkd_thr_min) $('z-lmkd-thr-min').value = status.lmkd_thr_min;
    if (status.lmkd_thr_max) $('z-lmkd-thr-max').value = status.lmkd_thr_max;
    if (status.lmkd_upgrade_pressure) $('z-lmkd-upgrade').value = status.lmkd_upgrade_pressure;
    if (status.lmkd_downgrade_pressure) $('z-lmkd-downgrade').value = status.lmkd_downgrade_pressure;
    state.lmkdLoaded = true;
    renderLmkd(status);
    updateLmkdPresetHint();
  }

  function saveLmkdValue(key, id, numeric) {
    var el = $(id);
    if (!el) return;
    var value = String(el.value || '').trim();
    if (numeric && value !== '' && !/^\d+$/.test(value)) {
      MM.toast(t('error', { e: value }), 'err');
      return;
    }
    if (numeric && value !== '' && LMKD_LIMITS[key] != null && Number(value) > LMKD_LIMITS[key]) {
      MM.toast(t('error', { e: value }), 'err');
      return;
    }
    ctl('set ' + key + ' ' + MM.shQuote(value)).then(function () {
      MM.toast(t('saved'));
      var preset = $('z-lmkd-preset');
      if (preset && key !== 'LMKD_PRESET') preset.value = 'custom';
      return refreshStatus(true);
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    });
  }

  function applyLmkdEnabled(enabled) {
    var el = $('z-lmkd-enabled');
    if (!state.bridge) {
      if (el) el.checked = !enabled;
      MM.toast(t('noBridge'), 'err');
      return;
    }
    MM.confirm(enabled ? t('lmkdRestartConfirm') : t('lmkdRestoreConfirm')).then(function (ok) {
      if (!ok) {
        if (el) el.checked = !enabled;
        return;
      }
      setBusy(true);
      var first = enabled ? ctl('set LMKD_ENABLED true') : ctl('lmkd-restore', 30000);
      return first.then(function () {
        if (enabled) return ctl('lmkd-apply', 30000);
      }).then(function () {
        MM.toast(enabled ? t('lmkdAppliedToast') : t('lmkdRestoredToast'));
        state.lmkdLoaded = false;
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        state.lmkdLoaded = false;
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function applyLmkdBoot(enabled) {
    var el = $('z-lmkd-boot');
    if (!state.bridge) {
      if (el) el.checked = !enabled;
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl('set LMKD_AUTO_START ' + (enabled ? 'true' : 'false')).then(function () {
      MM.toast(t('saved'));
      return refreshStatus(true);
    }).catch(function (err) {
      if (el) el.checked = !enabled;
      MM.toast(err.message || String(err), 'err');
    });
  }

  function onLmkdPresetChange() {
    var preset = $('z-lmkd-preset');
    if (!preset) return;
    fillLmkdPreset(preset.value);
    updateLmkdPresetHint();
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl('lmkd-preset ' + preset.value).then(function () {
      MM.toast(t('saved'));
      state.lmkdLoaded = false;
      return refreshStatus(true);
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
      state.lmkdLoaded = false;
      return refreshStatus(true);
    });
  }

  function applyLmkdNow() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    var enabled = state.status && state.status.lmkd_enabled === 'true';
    MM.confirm(enabled ? t('lmkdRestartConfirm') : t('lmkdRestoreConfirm')).then(function (ok) {
      if (!ok) return;
      setBusy(true);
      return ctl('lmkd-apply', 30000).then(function () {
        MM.toast(enabled ? t('lmkdAppliedToast') : t('lmkdRestoredToast'));
        state.lmkdLoaded = false;
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function restoreLmkd() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    MM.confirm(t('lmkdRestoreConfirm')).then(function (ok) {
      if (!ok) return;
      setBusy(true);
      return ctl('lmkd-restore', 30000).then(function () {
        MM.toast(t('lmkdRestoredToast'));
        state.lmkdLoaded = false;
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function renderVendor(status) {
    var el = $('z-vendor-status');
    if (!el) return;
    if (!state.bridge) {
      el.textContent = t('noBridge');
      return;
    }
    if (!status) {
      el.textContent = t('unknown');
      return;
    }
    var st = status.vendor_swap_state;
    var stateLabel = st === 'running' ? t('vendorRunning')
      : (st === 'stopped' ? t('vendorStopped') : (st || '—'));
    el.textContent = t('vendorState', {
      service: status.vendor_swap_service || 'vendor.swap-hal',
      state: stateLabel
    });
    var startBtn = $('z-vendor-start-now');
    if (startBtn) {
      var blocked = status.vendor_swap_stop === 'true';
      startBtn.disabled = blocked || !state.bridge;
      startBtn.title = blocked ? t('vendorStartBlocked') : '';
    }
  }

  function populateVendor(status) {
    if (!status) return;
    var boot = $('z-vendor-stop-boot');
    if (boot) boot.checked = status.vendor_swap_stop === 'true';
    renderVendor(status);
  }

  function applyVendorStopBoot(enabled) {
    var el = $('z-vendor-stop-boot');
    if (!state.bridge) {
      if (el) el.checked = !enabled;
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl('set STOP_VENDOR_SWAP ' + (enabled ? 'true' : 'false')).then(function () {
      MM.toast(enabled ? t('vendorBootSaved') : t('saved'));
      return refreshStatus(true);
    }).catch(function (err) {
      if (el) el.checked = !enabled;
      MM.toast(err.message || String(err), 'err');
    });
  }

  function stopVendorNow() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    MM.confirm(t('vendorStopConfirm')).then(function (ok) {
      if (!ok) return;
      setBusy(true);
      return ctl('vendor-stop').then(function () {
        return ctl('apply', 120000);
      }).then(function () {
        MM.toast(t('vendorStoppedToast'));
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function startVendorNow() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    if (state.status && state.status.vendor_swap_stop === 'true') {
      MM.toast(t('vendorStartBlocked'), 'err');
      return;
    }
    MM.confirm(t('vendorStartConfirm')).then(function (ok) {
      if (!ok) return;
      setBusy(true);
      return ctl('vendor-start').then(function () {
        MM.toast(t('vendorStartedToast'));
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function renderStatus() {
    var status = state.status;
    var stateEl = $('z-state');
    var pill = $('z-pill');
    var deviceEl = $('z-device');
    var sizeEl = $('z-disksize');
    var algoEl = $('z-algo-cur');
    var ratioEl = $('z-ratio');
    var usedEl = $('z-used');
    var swapEl = $('z-swap');
    var hint = $('z-hint');
    var otherSwap = $('z-other-swap');
    var vendorSwap = $('z-vendor-swap');
    var version = $('z-version');
    var warning = $('z-warning');

    if (!status) {
      if (stateEl) stateEl.textContent = state.bridge ? t('unknown') : t('noBridge');
      if (pill) { pill.textContent = '—'; pill.className = 'pill'; }
      if (deviceEl) deviceEl.textContent = '—';
      if (sizeEl) sizeEl.textContent = '—';
      if (algoEl) algoEl.textContent = '—';
      if (ratioEl) ratioEl.textContent = '—';
      if (usedEl) usedEl.textContent = '—';
      if (swapEl) swapEl.textContent = '—';
      if (hint) hint.textContent = state.bridge ? '' : t('noBridge');
      if (otherSwap) { otherSwap.hidden = true; otherSwap.textContent = ''; }
      if (vendorSwap) { vendorSwap.hidden = true; vendorSwap.textContent = ''; }
      if (version) version.textContent = '—';
      if (warning) {
        warning.hidden = !!state.bridge;
        warning.textContent = state.bridge ? '' : t('noBridge');
      }
      renderLmkd(null);
      renderVendor(null);
      syncSupported();
      return;
    }

    var supported = status.supported === '1';
    var configured = status.configured === 'true';
    var enabled = status.enabled === 'true';
    var applied = status.applied === '1';

    if (warning) {
      if (!state.bridge) {
        warning.hidden = false;
        warning.textContent = t('noBridge');
      } else if (!supported) {
        warning.hidden = false;
        warning.textContent = t('hintUnsupported');
      } else {
        warning.hidden = true;
        warning.textContent = '';
      }
    }

    if (stateEl) {
      stateEl.textContent = !configured ? t('stateNotConfigured') : (enabled ? t('stateOn') : t('stateOff'));
    }
    if (pill) {
      pill.textContent = !configured ? t('notConfigured') : (applied ? t('appliedYes') : t('appliedNo'));
      pill.className = 'pill' + (!configured ? '' : (applied ? ' on' : ' off'));
    }
    if (deviceEl) deviceEl.textContent = status.device || '—';
    if (sizeEl) sizeEl.textContent = formatSize(status.disksize_mb, state.lang);
    if (algoEl) algoEl.textContent = status.algo_effective || '—';
    var ratio = num(status.ratio, 0);
    if (ratioEl) ratioEl.textContent = ratio > 0 ? ratio.toFixed(2) + '×' : '—';
    if (usedEl) usedEl.textContent = formatSize(status.mem_used_mb, state.lang);
    var swapTotal = num(status.swap_total_mb, 0);
    var swapUsed = num(status.swap_used_mb, 0);
    if (swapEl) {
      swapEl.textContent = swapTotal > 0
        ? formatSize(swapUsed, state.lang) + ' / ' + formatSize(swapTotal, state.lang)
        : '—';
    }

    if (hint) {
      var hintView = statusHint(status, state.lang);
      hint.textContent = t(hintView.key, hintView.params);
    }
    if (otherSwap) {
      if (status.other_swap === '1') {
        otherSwap.hidden = false;
        otherSwap.textContent = t('otherSwapHint', { size: formatSize(status.other_swap_mb, state.lang) });
      } else {
        otherSwap.hidden = true;
        otherSwap.textContent = '';
      }
    }
    if (vendorSwap) {
      if (status.vendor_swap === '1') {
        vendorSwap.hidden = false;
        vendorSwap.textContent = t('vendorSwapHint');
      } else {
        vendorSwap.hidden = true;
        vendorSwap.textContent = '';
      }
    }
    if (version) version.textContent = t('version') + ' ' + (status.version || '—');
    populateDevices(status);
    renderLmkd(status);
    renderVendor(status);
    syncSupported();
  }

  function refreshStatus(force) {
    if (!state.bridge) {
      renderStatus();
      return Promise.resolve();
    }
    if (!force && (document.hidden || !isActive())) return Promise.resolve();
    return MM.run("sh '" + state.modDir + "/bin/zramctl' status 2>&1", 10000).then(function (out) {
      state.status = parseStatus(out);
      renderStatus();
      if (!state.formLoaded) populateForm(state.status);
      else if (state.status && state.status.supported === '1') {
        rebuildAlgoOptions($('z-algo').value || state.status.algo);
        updateAlgoDesc();
        updateSizeHint();
      }
      if (!state.lmkdLoaded) populateLmkd(state.status);
      populateVendor(state.status);
    }).catch(function () {
      state.status = null;
      renderStatus();
    });
  }

  function ctl(args, timeoutMs) {
    return MM.run("sh '" + state.modDir + "/bin/zramctl' " + args, timeoutMs || 10000);
  }

  function saveKey(key, value) {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return Promise.resolve();
    }
    return ctl('set ' + key + ' ' + MM.shQuote(String(value))).then(function () {
      MM.toast(t('saved'));
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
    });
  }

  function applyEnabled(enabled) {
    var el = $('z-enabled');
    if (!state.bridge) {
      if (el) el.checked = !enabled;
      MM.toast(t('noBridge'), 'err');
      return;
    }
    var proceed = enabled ? Promise.resolve(true) : MM.confirm(t('confirmDisable'));
    proceed.then(function (ok) {
      if (!ok) {
        if (el) el.checked = !enabled;
        return;
      }
      setBusy(true);
      return ctl(enabled ? 'enable' : 'disable', 120000).then(function () {
        MM.toast(enabled ? t('enabledToast') : t('disabledToast'));
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        state.formLoaded = false;
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function applyAutoStart(enabled) {
    var el = $('z-auto-start');
    if (!state.bridge) {
      if (el) el.checked = !enabled;
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl('set AUTO_START ' + (enabled ? 'true' : 'false')).then(function () {
      MM.toast(t('saved'));
      return refreshStatus(true);
    }).catch(function (err) {
      if (el) el.checked = !enabled;
      MM.toast(err.message || String(err), 'err');
    });
  }

  function onSizePresetChange() {
    var preset = $('z-size-preset');
    var wrap = $('z-size-mb-wrap');
    var value = preset ? preset.value : 'system';
    if (wrap) wrap.hidden = value !== 'custom';
    if (value === 'custom') {
      var input = $('z-size-mb');
      if (input) {
        var status = state.status || {};
        if (!input.value) input.value = targetMb(status);
        input.value = clampSizeMb(input.value, num(status.mem_total_mb, 0));
        saveKey('SIZE_MB', input.value);
        input.focus();
      }
      updateSizeHint();
      return;
    }
    var args;
    if (value === 'system') {
      args = 'preset system';
    } else if (value === '25') {
      args = 'preset economy';
    } else if (value === '75') {
      args = 'preset aggressive';
    } else if (value === '100') {
      args = 'preset full';
    } else {
      args = 'preset balanced';
    }
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl(args).then(function () {
      MM.toast(t('saved'));
      updateSizeHint();
    }).catch(function (err) {
      MM.toast(err.message || String(err), 'err');
      if (state.status) {
        preset.value = sizePreset(state.status);
        if (wrap) wrap.hidden = preset.value !== 'custom';
        updateSizeHint();
      }
    });
  }

  function onCustomSizeChange() {
    var input = $('z-size-mb');
    if (!input) return;
    var status = state.status || {};
    var mem = num(status.mem_total_mb, 0);
    var value = clampSizeMb(input.value, mem);
    input.value = value;
    saveKey('SIZE_MB', value).then(updateSizeHint);
  }

  var VM_KEYS = {
    SWAPPINESS: 'swappiness',
    PAGE_CLUSTER: 'page_cluster',
    VFS_CACHE_PRESSURE: 'vfs_cache_pressure',
    WATERMARK_BOOST_FACTOR: 'watermark_boost_factor',
    WATERMARK_SCALE_FACTOR: 'watermark_scale_factor'
  };

  function saveNumeric(id, key, allowEmpty) {
    var el = $(id);
    if (!el) return;
    var value = String(el.value || '').trim();
    if (value === '' && !allowEmpty) {
      MM.toast(t('numberRequired'), 'err');
      return;
    }
    if (value !== '' && !/^\d+$/.test(value)) {
      MM.toast(t('error', { e: value }), 'err');
      return;
    }
    if (value !== '' && VM_KEYS[key] && !validVm(VM_KEYS[key], value)) {
      MM.toast(t('error', { e: value }), 'err');
      return;
    }
    if (value !== '' && key === 'PRIORITY' && Number(value) > 32767) {
      MM.toast(t('error', { e: value }), 'err');
      return;
    }
    if (value !== '' && key === 'MEM_LIMIT_MB' && Number(value) > 2097152) {
      MM.toast(t('error', { e: value }), 'err');
      return;
    }
    saveKey(key, value);
  }

  function applyNow() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    setBusy(true);
    refreshStatus(true).then(function () {
      var status = state.status;
      var needConfirm = null;
      if (status) {
        if (status.enabled !== 'true') {
          needConfirm = t('confirmSwapOff');
        } else {
          var target = targetMb(status);
          var current = num(status.disksize_mb, 0);
          var algoPending = status.algo_target && status.algo_effective !== status.algo_target;
          if (status.swap_active === '1' && (target !== current || algoPending)) {
            needConfirm = t('confirmResize');
          }
        }
      }
      var proceed = needConfirm ? MM.confirm(needConfirm) : Promise.resolve(true);
      return proceed.then(function (ok) {
        if (!ok) return;
        return ctl('apply', 120000).then(function () {
          MM.toast(t('appliedToast'));
          return refreshStatus(true);
        }).catch(function (err) {
          MM.toast(err.message || String(err), 'err');
          return refreshStatus(true);
        });
      });
    }).then(function () {
      setBusy(false);
    });
  }

  function restoreSystem() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    MM.confirm(t('confirmRestore')).then(function (ok) {
      if (!ok) return;
      setBusy(true);
      return ctl('restore', 120000).then(function () {
        MM.toast(t('restoredToast'));
        state.formLoaded = false;
        return refreshStatus(true);
      }).catch(function (err) {
        var message = err.message || String(err);
        if (message.indexOf('no saved system state') !== -1) message = t('noOriginal');
        MM.toast(message, 'err');
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function swapOff() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    MM.confirm(t('confirmSwapOff')).then(function (ok) {
      if (!ok) return;
      setBusy(true);
      return ctl('disable', 120000).then(function () {
        MM.toast(t('disabledToast'));
        state.formLoaded = false;
        return refreshStatus(true);
      }).catch(function (err) {
        MM.toast(err.message || String(err), 'err');
        return refreshStatus(true);
      }).then(function () {
        setBusy(false);
      });
    });
  }

  function loadLog() {
    if (!state.bridge) {
      MM.toast(t('noBridge'), 'err');
      return;
    }
    ctl('log 200').then(function (out) {
      var el = $('z-log');
      if (el) el.textContent = out && out.trim() ? out : t('logEmpty');
    }).catch(function (err) {
      var el = $('z-log');
      if (el) el.textContent = err.message || String(err);
    });
  }

  function bindEvents() {
    $('z-enabled').addEventListener('change', function (event) {
      applyEnabled(event.target.checked);
    });
    $('z-auto-start').addEventListener('change', function (event) {
      applyAutoStart(event.target.checked);
    });
    $('z-size-preset').addEventListener('change', onSizePresetChange);
    $('z-size-mb').addEventListener('change', onCustomSizeChange);
    $('z-algo').addEventListener('change', function () {
      updateAlgoDesc();
      saveKey('ALGO', $('z-algo').value);
    });
    $('z-swappiness').addEventListener('change', function () {
      saveNumeric('z-swappiness', 'SWAPPINESS', true);
    });
    $('z-page-cluster').addEventListener('change', function () {
      saveNumeric('z-page-cluster', 'PAGE_CLUSTER', true);
    });
    $('z-priority').addEventListener('change', function () {
      saveNumeric('z-priority', 'PRIORITY', false);
    });
    $('z-mem-limit').addEventListener('change', function () {
      saveNumeric('z-mem-limit', 'MEM_LIMIT_MB', false);
    });
    $('z-vfs').addEventListener('change', function () {
      saveNumeric('z-vfs', 'VFS_CACHE_PRESSURE', true);
    });
    $('z-wm-boost').addEventListener('change', function () {
      saveNumeric('z-wm-boost', 'WATERMARK_BOOST_FACTOR', true);
    });
    $('z-wm-scale').addEventListener('change', function () {
      saveNumeric('z-wm-scale', 'WATERMARK_SCALE_FACTOR', true);
    });
    $('z-apply').addEventListener('click', applyNow);
    $('z-restore').addEventListener('click', restoreSystem);
    $('z-swapoff').addEventListener('click', swapOff);
    $('z-refresh').addEventListener('click', function () { refreshStatus(true); });
    $('z-log-refresh').addEventListener('click', loadLog);
    $('z-lmkd-enabled').addEventListener('change', function (event) {
      applyLmkdEnabled(event.target.checked);
    });
    $('z-lmkd-boot').addEventListener('change', function (event) {
      applyLmkdBoot(event.target.checked);
    });
    $('z-lmkd-preset').addEventListener('change', onLmkdPresetChange);
    $('z-lmkd-use-psi').addEventListener('change', function () {
      saveLmkdValue('LMKD_USE_PSI', 'z-lmkd-use-psi', false);
    });
    $('z-lmkd-swap-low').addEventListener('change', function () {
      saveLmkdValue('LMKD_SWAP_FREE_LOW', 'z-lmkd-swap-low', true);
    });
    $('z-lmkd-psi-partial').addEventListener('change', function () {
      saveLmkdValue('LMKD_PSI_PARTIAL_MS', 'z-lmkd-psi-partial', true);
    });
    $('z-lmkd-psi-complete').addEventListener('change', function () {
      saveLmkdValue('LMKD_PSI_COMPLETE_MS', 'z-lmkd-psi-complete', true);
    });
    $('z-lmkd-critical').addEventListener('change', function () {
      saveLmkdValue('LMKD_CRITICAL_UPGRADE', 'z-lmkd-critical', false);
    });
    $('z-lmkd-minfree').addEventListener('change', function () {
      saveLmkdValue('LMKD_USE_MINFREE', 'z-lmkd-minfree', false);
    });
    $('z-lmkd-kill-heaviest').addEventListener('change', function () {
      saveLmkdValue('LMKD_KILL_HEAVIEST', 'z-lmkd-kill-heaviest', false);
    });
    $('z-lmkd-kill-timeout').addEventListener('change', function () {
      saveLmkdValue('LMKD_KILL_TIMEOUT_MS', 'z-lmkd-kill-timeout', true);
    });
    $('z-lmkd-thr-min').addEventListener('change', function () {
      saveLmkdValue('LMKD_THR_MIN', 'z-lmkd-thr-min', true);
    });
    $('z-lmkd-thr-max').addEventListener('change', function () {
      saveLmkdValue('LMKD_THR_MAX', 'z-lmkd-thr-max', true);
    });
    $('z-lmkd-upgrade').addEventListener('change', function () {
      saveLmkdValue('LMKD_UPGRADE_PRESSURE', 'z-lmkd-upgrade', true);
    });
    $('z-lmkd-downgrade').addEventListener('change', function () {
      saveLmkdValue('LMKD_DOWNGRADE_PRESSURE', 'z-lmkd-downgrade', true);
    });
    $('z-lmkd-apply').addEventListener('click', applyLmkdNow);
    $('z-lmkd-restore').addEventListener('click', restoreLmkd);
    $('z-vendor-stop-boot').addEventListener('change', function (event) {
      applyVendorStopBoot(event.target.checked);
    });
    $('z-vendor-stop-now').addEventListener('click', stopVendorNow);
    $('z-vendor-start-now').addEventListener('click', startVendorNow);
    $('z-device-select').addEventListener('change', function (event) {
      saveDevice(event.target.value);
    });
    document.addEventListener('visibilitychange', function () {
      if (!document.hidden && state.bridge) refreshStatus(false);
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
      if (!state.bridge) renderStatus();
    });
  }

  function onShow() {
    if (state.bridge) refreshStatus(true);
  }

  function setLang(next) {
    state.lang = next;
    applyI18n();
    renderStatus();
    rebuildAlgoOptions($('z-algo') ? $('z-algo').value : 'auto');
    updateAlgoDesc();
    updateSizeHint();
    updateLmkdPresetHint();
    renderVendor(state.status);
  }

  MM.register('zram', { init: init, setLang: setLang, onShow: onShow });
})();
