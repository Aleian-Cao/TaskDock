import fs from 'node:fs';
import path from 'node:path';
import { ALL_HOLIDAYS, getSeasonalSpec } from '../src/lib/seasonal.ts';

const root = path.resolve(import.meta.dirname, '..');
const srcDir = path.join(root, 'src');

function walk(dir) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walk(p));
    else if (/\.(ts|tsx)$/.test(entry.name)) out.push(p);
  }
  return out;
}

function hexToRgb(hex) {
  const clean = hex.trim().replace(/^#/, '');
  const full = clean.length === 3 ? clean.split('').map((c) => c + c).join('') : clean;
  if (!/^[0-9a-fA-F]{6}$/.test(full)) {
    throw new Error(`Invalid hex color: ${hex}`);
  }
  return [
    parseInt(full.slice(0, 2), 16),
    parseInt(full.slice(2, 4), 16),
    parseInt(full.slice(4, 6), 16),
  ];
}

function relLuminance(hex) {
  const [r, g, b] = hexToRgb(hex).map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrastRatio(fgHex, bgHex) {
  const l1 = relLuminance(fgHex);
  const l2 = relLuminance(bgHex);
  const hi = Math.max(l1, l2);
  const lo = Math.min(l1, l2);
  return (hi + 0.05) / (lo + 0.05);
}

const errors = [];
const files = walk(srcDir);

// 1. Structural & anti-AI-UI hygiene checks
for (const f of files) {
  const rel = path.relative(srcDir, f).replace(/\\/g, '/');
  const text = fs.readFileSync(f, 'utf8');
  if (rel !== 'lib/host.ts' && /@tauri-apps\//.test(text)) {
    errors.push(`${rel}: forbidden @tauri-apps/* import outside src/lib/host.ts`);
  }
  if (/rounded-(?:xl|2xl|3xl)\b/.test(text)) {
    errors.push(`${rel}: avoid oversized rounded-xl/2xl/3xl blobs`);
  }
  if (/\bgray-\d{2,3}\b/.test(text)) {
    errors.push(`${rel}: use slate-* neutral palette instead of gray-*`);
  }
  if (/backdrop-blur/.test(text)) {
    errors.push(`${rel}: avoid glassmorphism backdrop-blur`);
  }
  if (/from-purple-|via-purple-|to-purple-|from-indigo-500/.test(text)) {
    errors.push(`${rel}: avoid generic purple-indigo gradient`);
  }
  if (/['"`]\+15p['"`]/.test(text)) {
    errors.push(`${rel}: ambiguous '+15p' label found`);
  }
  if (rel.startsWith('components/')) {
    const hardcodedHeaders = text.match(/<th[^>]*>\s*(Policy|Action|Time|Status|Summary|Log)\s*<\/th>/g);
    if (hardcodedHeaders) {
      errors.push(`${rel}: hardcoded untranslated <th> header: ${hardcodedHeaders.join(', ')}`);
    }
    if (/['"]G1 AUTO['"]|['"]G2 REMIND['"]|Mon \/ T2/.test(text)) {
      errors.push(`${rel}: hardcoded untranslated job badge or weekday label`);
    }
  }
}

// 2. Verify VI / EN i18n key parity across every section
function extractKeys(filePath) {
  const content = fs.readFileSync(filePath, 'utf8');
  const sectionMatches = [...content.matchAll(/^\s{2}([a-zA-Z0-9_]+):\s*\{([\s\S]*?)^\s{2}\},?/gm)];
  const keys = new Set();
  for (const m of sectionMatches) {
    const sec = m[1];
    for (const km of m[2].matchAll(/^\s{4}([a-zA-Z0-9_]+):/gm)) {
      keys.add(`${sec}.${km[1]}`);
    }
  }
  return keys;
}

const viKeys = extractKeys(path.join(srcDir, 'i18n/vi.ts'));
const enKeys = extractKeys(path.join(srcDir, 'i18n/en.ts'));
for (const k of viKeys) {
  if (!enKeys.has(k)) errors.push(`i18n/en.ts missing key: ${k}`);
}
for (const k of enKeys) {
  if (!viKeys.has(k)) errors.push(`i18n/vi.ts missing key: ${k}`);
}
if (viKeys.size === 0) {
  errors.push('i18n key extraction returned 0 keys');
}

// 3. Verify state-separated count logic & zero polling timer in seasonal engine
const formatText = fs.readFileSync(path.join(srcDir, 'lib/format.ts'), 'utf8');
if (!formatText.includes('computeStrictCounts')) {
  errors.push('lib/format.ts missing computeStrictCounts helper');
}
const seasonalSrc = fs.readFileSync(path.join(srcDir, 'lib/seasonal.ts'), 'utf8');
if (/\b(setInterval|setTimeout)\b/.test(seasonalSrc)) {
  errors.push('lib/seasonal.ts must NOT use polling timers (UI_SEASONAL_EFFECTS.md §4.2)');
}

// 4. Programmatic WCAG 2.2 AA contrast audit across Light / Dark / INS CSS tokens + 27 Seasonal pills
const cssText = fs.readFileSync(path.join(srcDir, 'index.css'), 'utf8');
function parseThemeTokens(blockRegex) {
  const m = cssText.match(blockRegex);
  if (!m) return null;
  const vars = {};
  for (const vm of m[1].matchAll(/--([a-z0-9-]+):\s*(#[0-9a-fA-F]{3,6})\s*;/g)) {
    vars[vm[1]] = vm[2];
  }
  return vars;
}

const themes = {
  light: parseThemeTokens(/\[data-theme='light'\]\s*\{([\s\S]*?)\}/),
  dark: parseThemeTokens(/\[data-theme='dark'\]\s*\{([\s\S]*?)\}/),
  ins: parseThemeTokens(/\[data-theme='ins'\]\s*\{([\s\S]*?)\}/),
};

let contrastChecks = 0;
let minRatio = 99;
let minPair = '';

function checkContrast(label, fg, bg, threshold = 4.5) {
  contrastChecks += 1;
  const ratio = contrastRatio(fg, bg);
  if (ratio < minRatio) {
    minRatio = ratio;
    minPair = `${label} (${fg} on ${bg})`;
  }
  if (ratio < threshold) {
    errors.push(`WCAG AA FAIL ${label}: ${fg} on ${bg} = ${ratio.toFixed(2)}:1 (need >= ${threshold}:1)`);
  }
}

for (const [name, vars] of Object.entries(themes)) {
  if (!vars) {
    errors.push(`index.css missing [data-theme='${name}'] token block`);
    continue;
  }
  checkContrast(`${name}: text/bg`, vars['td-text'], vars['td-bg'], 4.5);
  checkContrast(`${name}: text/surface`, vars['td-text'], vars['td-surface'], 4.5);
  checkContrast(`${name}: muted/surface`, vars['td-muted'], vars['td-surface'], 4.5);
  checkContrast(`${name}: muted/bg`, vars['td-muted'], vars['td-bg'], 4.5);
  checkContrast(`${name}: chrome-text/chrome`, vars['td-chrome-text'], vars['td-chrome'], 4.5);
  checkContrast(`${name}: chrome-muted/chrome`, vars['td-chrome-muted'], vars['td-chrome'], 4.5);
  checkContrast(`${name}: cta-fg/cta-bg`, vars['td-cta-fg'], vars['td-cta-bg'], 4.5);
  checkContrast(`${name}: pill-text/pill-bg`, vars['td-pill-text'], vars['td-pill-bg'], 4.5);
  checkContrast(`${name}: pill-muted/pill-bg`, vars['td-pill-muted'], vars['td-pill-bg'], 4.5);
}

// Verify INS Mode specific tokens (INS_MODE.md §3: #062C80 chrome, #2563EB CTA, #F3F6FA workspace)
if (themes.ins) {
  if (themes.ins['td-chrome']?.toLowerCase() !== '#062c80') {
    errors.push(`INS Mode --td-chrome must be #062c80, got ${themes.ins['td-chrome']}`);
  }
  if (themes.ins['td-cta-bg']?.toLowerCase() !== '#2563eb') {
    errors.push(`INS Mode --td-cta-bg must be #2563eb (blue-600), got ${themes.ins['td-cta-bg']}`);
  }
  if (themes.ins['td-bg']?.toLowerCase() !== '#f3f6fa') {
    errors.push(`INS Mode --td-bg must be #f3f6fa, got ${themes.ins['td-bg']}`);
  }
}

// Verify all 9 seasonal holidays x 3 themes pill text contrast >= 4.5:1
for (const theme of ['light', 'dark', 'ins']) {
  for (const h of ALL_HOLIDAYS) {
    const spec = getSeasonalSpec({
      enabled: true,
      todayVn: '2026-12-31',
      previewHoliday: h,
      theme,
      lang: 'vi',
    });
    if (!spec) {
      errors.push(`Seasonal spec missing for ${h} in ${theme}`);
      continue;
    }
    checkContrast(`seasonal ${h} (${theme}) pillText/pillBg`, spec.pillText, spec.pillBg, 4.5);
    if (h === 'war_invalids') {
      if (spec.mood !== 'memorial' || spec.ribbonHeightPx !== 2) {
        errors.push(`27/7 (${theme}) must be mood=memorial and ribbonHeightPx=2`);
      }
    }
  }
}

if (errors.length > 0) {
  console.error('CONTRACT CHECK FAILED:');
  for (const e of errors) console.error('  -', e);
  process.exit(1);
}
console.log(
  `CONTRACT CHECK PASSED (${files.length} files, ${viKeys.size} i18n keys, ${contrastChecks} WCAG AA checks; lowest=${minRatio.toFixed(2)}:1 [${minPair}])`
);
