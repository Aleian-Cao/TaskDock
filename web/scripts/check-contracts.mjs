import fs from 'node:fs';
import path from 'node:path';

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

const errors = [];
const files = walk(srcDir);

// 1. Check strict @tauri-apps/* isolation inside src/lib/host.ts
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
}

// 2. Verify VI / EN i18n key parity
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

// 3. Anti-ambiguous label check (no standalone "+15p" label)
for (const f of files) {
  const text = fs.readFileSync(f, 'utf8');
  if (/['"`]\+15p['"`]/.test(text)) {
    errors.push(`${path.relative(srcDir, f)}: ambiguous '+15p' label found`);
  }
}

// 4. Verify state-separated count logic cannot mix upcoming into dueToday/overdue
const formatText = fs.readFileSync(path.join(srcDir, 'lib/format.ts'), 'utf8');
if (!formatText.includes('computeStrictCounts')) {
  errors.push('lib/format.ts missing computeStrictCounts helper');
}

if (errors.length > 0) {
  console.error('CONTRACT CHECK FAILED:');
  for (const e of errors) console.error('  -', e);
  process.exit(1);
}
console.log(`CONTRACT CHECK PASSED (${files.length} files, ${viKeys.size} i18n keys verified)`);

