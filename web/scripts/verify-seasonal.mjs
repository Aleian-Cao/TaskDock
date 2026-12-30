import {
  getSeasonalSpec,
  resolveVietnameseHoliday,
  solarToVietnameseLunar,
} from '../src/lib/seasonal.ts';

// Independent 25-year golden ranges (2026-01-01 .. 2050-12-31, 9,131 solar days in UTC+7)
// cross-checked against JPL ephemeris astronomical lunar calendar rules.
const GOLDEN_RANGES = [
  ['new_year', '2026-01-01', '2026-01-02'],
  ['tet', '2026-02-02', '2026-02-22'],
  ['gio_to', '2026-04-25', '2026-04-26'],
  ['reunification', '2026-04-29', '2026-05-01'],
  ['war_invalids', '2026-07-26', '2026-07-27'],
  ['national_day', '2026-09-01', '2026-09-03'],
  ['mid_autumn', '2026-09-23', '2026-09-25'],
  ['culture_day', '2026-11-23', '2026-11-24'],
  ['christmas', '2026-12-22', '2026-12-26'],
  ['new_year', '2026-12-31', '2027-01-02'],
  ['tet', '2027-01-22', '2027-02-11'],
  ['gio_to', '2027-04-15', '2027-04-16'],
  ['reunification', '2027-04-29', '2027-05-01'],
  ['war_invalids', '2027-07-26', '2027-07-27'],
  ['national_day', '2027-09-01', '2027-09-03'],
  ['mid_autumn', '2027-09-13', '2027-09-15'],
  ['culture_day', '2027-11-23', '2027-11-24'],
  ['christmas', '2027-12-22', '2027-12-26'],
  ['new_year', '2027-12-31', '2028-01-02'],
  ['tet', '2028-01-11', '2028-01-31'],
  ['gio_to', '2028-04-03', '2028-04-04'],
  ['reunification', '2028-04-29', '2028-05-01'],
  ['war_invalids', '2028-07-26', '2028-07-27'],
  ['national_day', '2028-09-01', '2028-09-03'],
  ['mid_autumn', '2028-10-01', '2028-10-03'],
  ['culture_day', '2028-11-23', '2028-11-24'],
  ['christmas', '2028-12-22', '2028-12-26'],
  ['new_year', '2028-12-31', '2029-01-02'],
  ['tet', '2029-01-29', '2029-02-18'],
  ['gio_to', '2029-04-22', '2029-04-23'],
  ['reunification', '2029-04-29', '2029-05-01'],
  ['war_invalids', '2029-07-26', '2029-07-27'],
  ['national_day', '2029-09-01', '2029-09-03'],
  ['mid_autumn', '2029-09-20', '2029-09-22'],
  ['culture_day', '2029-11-23', '2029-11-24'],
  ['christmas', '2029-12-22', '2029-12-26'],
  ['new_year', '2029-12-31', '2030-01-02'],
  ['tet', '2030-01-18', '2030-02-07'],
  ['gio_to', '2030-04-11', '2030-04-12'],
  ['reunification', '2030-04-29', '2030-05-01'],
  ['war_invalids', '2030-07-26', '2030-07-27'],
  ['national_day', '2030-09-01', '2030-09-03'],
  ['mid_autumn', '2030-09-10', '2030-09-12'],
  ['culture_day', '2030-11-23', '2030-11-24'],
  ['christmas', '2030-12-22', '2030-12-26'],
  ['new_year', '2030-12-31', '2031-01-02'],
  ['tet', '2031-01-08', '2031-01-28'],
  ['gio_to', '2031-03-31', '2031-04-01'],
  ['reunification', '2031-04-29', '2031-05-01'],
  ['war_invalids', '2031-07-26', '2031-07-27'],
  ['national_day', '2031-09-01', '2031-09-03'],
  ['mid_autumn', '2031-09-29', '2031-10-01'],
  ['culture_day', '2031-11-23', '2031-11-24'],
  ['christmas', '2031-12-22', '2031-12-26'],
  ['new_year', '2031-12-31', '2032-01-02'],
  ['tet', '2032-01-27', '2032-02-16'],
  ['gio_to', '2032-04-18', '2032-04-19'],
  ['reunification', '2032-04-29', '2032-05-01'],
  ['war_invalids', '2032-07-26', '2032-07-27'],
  ['national_day', '2032-09-01', '2032-09-03'],
  ['mid_autumn', '2032-09-17', '2032-09-19'],
  ['culture_day', '2032-11-23', '2032-11-24'],
  ['christmas', '2032-12-22', '2032-12-26'],
  ['new_year', '2032-12-31', '2033-01-02'],
  ['tet', '2033-01-15', '2033-02-05'],
  ['gio_to', '2033-04-08', '2033-04-09'],
  ['reunification', '2033-04-29', '2033-05-01'],
  ['war_invalids', '2033-07-26', '2033-07-27'],
  ['national_day', '2033-09-01', '2033-09-03'],
  ['mid_autumn', '2033-09-06', '2033-09-08'],
  ['culture_day', '2033-11-23', '2033-11-24'],
  ['christmas', '2033-12-22', '2033-12-26'],
  ['new_year', '2033-12-31', '2034-01-02'],
  ['tet', '2034-02-03', '2034-02-24'],
  ['gio_to', '2034-04-27', '2034-04-28'],
  ['reunification', '2034-04-29', '2034-05-01'],
  ['war_invalids', '2034-07-26', '2034-07-27'],
  ['national_day', '2034-09-01', '2034-09-03'],
  ['mid_autumn', '2034-09-24', '2034-09-26'],
  ['culture_day', '2034-11-23', '2034-11-24'],
  ['christmas', '2034-12-22', '2034-12-26'],
  ['new_year', '2034-12-31', '2035-01-02'],
  ['tet', '2035-01-23', '2035-02-13'],
  ['gio_to', '2035-04-16', '2035-04-17'],
  ['reunification', '2035-04-29', '2035-05-01'],
  ['war_invalids', '2035-07-26', '2035-07-27'],
  ['national_day', '2035-09-01', '2035-09-03'],
  ['mid_autumn', '2035-09-14', '2035-09-16'],
  ['culture_day', '2035-11-23', '2035-11-24'],
  ['christmas', '2035-12-22', '2035-12-26'],
  ['new_year', '2035-12-31', '2036-01-02'],
  ['tet', '2036-01-12', '2036-02-02'],
  ['gio_to', '2036-04-05', '2036-04-06'],
  ['reunification', '2036-04-29', '2036-05-01'],
  ['war_invalids', '2036-07-26', '2036-07-27'],
  ['national_day', '2036-09-01', '2036-09-03'],
  ['mid_autumn', '2036-10-02', '2036-10-04'],
  ['culture_day', '2036-11-23', '2036-11-24'],
  ['christmas', '2036-12-22', '2036-12-26'],
  ['new_year', '2036-12-31', '2037-01-02'],
  ['tet', '2037-01-30', '2037-02-20'],
  ['gio_to', '2037-04-23', '2037-04-24'],
  ['reunification', '2037-04-29', '2037-05-01'],
  ['war_invalids', '2037-07-26', '2037-07-27'],
  ['national_day', '2037-09-01', '2037-09-03'],
  ['mid_autumn', '2037-09-22', '2037-09-24'],
  ['culture_day', '2037-11-23', '2037-11-24'],
  ['christmas', '2037-12-22', '2037-12-26'],
  ['new_year', '2037-12-31', '2038-01-02'],
  ['tet', '2038-01-19', '2038-02-09'],
  ['gio_to', '2038-04-12', '2038-04-13'],
  ['reunification', '2038-04-29', '2038-05-01'],
  ['war_invalids', '2038-07-26', '2038-07-27'],
  ['national_day', '2038-09-01', '2038-09-03'],
  ['mid_autumn', '2038-09-11', '2038-09-13'],
  ['culture_day', '2038-11-23', '2038-11-24'],
  ['christmas', '2038-12-22', '2038-12-26'],
  ['new_year', '2038-12-31', '2039-01-02'],
  ['tet', '2039-01-09', '2039-01-29'],
  ['gio_to', '2039-04-02', '2039-04-03'],
  ['reunification', '2039-04-29', '2039-05-01'],
  ['war_invalids', '2039-07-26', '2039-07-27'],
  ['national_day', '2039-09-01', '2039-09-03'],
  ['mid_autumn', '2039-09-30', '2039-10-02'],
  ['culture_day', '2039-11-23', '2039-11-24'],
  ['christmas', '2039-12-22', '2039-12-26'],
  ['new_year', '2039-12-31', '2040-01-02'],
  ['tet', '2040-01-28', '2040-02-17'],
  ['gio_to', '2040-04-19', '2040-04-20'],
  ['reunification', '2040-04-29', '2040-05-01'],
  ['war_invalids', '2040-07-26', '2040-07-27'],
  ['national_day', '2040-09-01', '2040-09-03'],
  ['mid_autumn', '2040-09-18', '2040-09-20'],
  ['culture_day', '2040-11-23', '2040-11-24'],
  ['christmas', '2040-12-22', '2040-12-26'],
  ['new_year', '2040-12-31', '2041-01-02'],
  ['tet', '2041-01-17', '2041-02-06'],
  ['gio_to', '2041-04-09', '2041-04-10'],
  ['reunification', '2041-04-29', '2041-05-01'],
  ['war_invalids', '2041-07-26', '2041-07-27'],
  ['national_day', '2041-09-01', '2041-09-03'],
  ['mid_autumn', '2041-09-07', '2041-09-09'],
  ['culture_day', '2041-11-23', '2041-11-24'],
  ['christmas', '2041-12-22', '2041-12-26'],
  ['new_year', '2041-12-31', '2042-01-02'],
  ['tet', '2042-01-06', '2042-01-27'],
  ['gio_to', '2042-04-28', '2042-04-29'],
  ['reunification', '2042-04-30', '2042-05-01'],
  ['war_invalids', '2042-07-26', '2042-07-27'],
  ['national_day', '2042-09-01', '2042-09-03'],
  ['mid_autumn', '2042-09-26', '2042-09-28'],
  ['culture_day', '2042-11-23', '2042-11-24'],
  ['christmas', '2042-12-22', '2042-12-26'],
  ['new_year', '2042-12-31', '2043-01-02'],
  ['tet', '2043-01-25', '2043-02-15'],
  ['gio_to', '2043-04-18', '2043-04-19'],
  ['reunification', '2043-04-29', '2043-05-01'],
  ['war_invalids', '2043-07-26', '2043-07-27'],
  ['national_day', '2043-09-01', '2043-09-03'],
  ['mid_autumn', '2043-09-15', '2043-09-17'],
  ['culture_day', '2043-11-23', '2043-11-24'],
  ['christmas', '2043-12-22', '2043-12-26'],
  ['new_year', '2043-12-31', '2044-01-02'],
  ['tet', '2044-01-14', '2044-02-04'],
  ['gio_to', '2044-04-06', '2044-04-07'],
  ['reunification', '2044-04-29', '2044-05-01'],
  ['war_invalids', '2044-07-26', '2044-07-27'],
  ['national_day', '2044-09-01', '2044-09-03'],
  ['mid_autumn', '2044-10-03', '2044-10-05'],
  ['culture_day', '2044-11-23', '2044-11-24'],
  ['christmas', '2044-12-22', '2044-12-26'],
  ['new_year', '2044-12-31', '2045-01-02'],
  ['tet', '2045-02-01', '2045-02-22'],
  ['gio_to', '2045-04-25', '2045-04-26'],
  ['reunification', '2045-04-29', '2045-05-01'],
  ['war_invalids', '2045-07-26', '2045-07-27'],
  ['national_day', '2045-09-01', '2045-09-03'],
  ['mid_autumn', '2045-09-23', '2045-09-25'],
  ['culture_day', '2045-11-23', '2045-11-24'],
  ['christmas', '2045-12-22', '2045-12-26'],
  ['new_year', '2045-12-31', '2046-01-02'],
  ['tet', '2046-01-21', '2046-02-11'],
  ['gio_to', '2046-04-14', '2046-04-15'],
  ['reunification', '2046-04-29', '2046-05-01'],
  ['war_invalids', '2046-07-26', '2046-07-27'],
  ['national_day', '2046-09-01', '2046-09-03'],
  ['mid_autumn', '2046-09-13', '2046-09-15'],
  ['culture_day', '2046-11-23', '2046-11-24'],
  ['christmas', '2046-12-22', '2046-12-26'],
  ['new_year', '2046-12-31', '2047-01-02'],
  ['tet', '2047-01-10', '2047-01-31'],
  ['gio_to', '2047-04-03', '2047-04-04'],
  ['reunification', '2047-04-29', '2047-05-01'],
  ['war_invalids', '2047-07-26', '2047-07-27'],
  ['national_day', '2047-09-01', '2047-09-03'],
  ['mid_autumn', '2047-10-02', '2047-10-04'],
  ['culture_day', '2047-11-23', '2047-11-24'],
  ['christmas', '2047-12-22', '2047-12-26'],
  ['new_year', '2047-12-31', '2048-01-02'],
  ['tet', '2048-01-29', '2048-02-19'],
  ['gio_to', '2048-04-21', '2048-04-22'],
  ['reunification', '2048-04-29', '2048-05-01'],
  ['war_invalids', '2048-07-26', '2048-07-27'],
  ['national_day', '2048-09-01', '2048-09-03'],
  ['mid_autumn', '2048-09-20', '2048-09-22'],
  ['culture_day', '2048-11-23', '2048-11-24'],
  ['christmas', '2048-12-22', '2048-12-26'],
  ['new_year', '2048-12-31', '2049-01-02'],
  ['tet', '2049-01-18', '2049-02-07'],
  ['gio_to', '2049-04-10', '2049-04-11'],
  ['reunification', '2049-04-29', '2049-05-01'],
  ['war_invalids', '2049-07-26', '2049-07-27'],
  ['national_day', '2049-09-01', '2049-09-03'],
  ['mid_autumn', '2049-09-09', '2049-09-11'],
  ['culture_day', '2049-11-23', '2049-11-24'],
  ['christmas', '2049-12-22', '2049-12-26'],
  ['new_year', '2049-12-31', '2050-01-02'],
  ['tet', '2050-01-08', '2050-01-28'],
  ['gio_to', '2050-03-31', '2050-04-01'],
  ['reunification', '2050-04-29', '2050-05-01'],
  ['war_invalids', '2050-07-26', '2050-07-27'],
  ['national_day', '2050-09-01', '2050-09-03'],
  ['mid_autumn', '2050-09-28', '2050-09-30'],
  ['culture_day', '2050-11-23', '2050-11-24'],
  ['christmas', '2050-12-22', '2050-12-26'],
  ['new_year', '2050-12-31', '2050-12-31'],
];

const GOLDEN_TET_DAY1 = [
  [2026, '2026-02-17'],
  [2027, '2027-02-06'],
  [2028, '2028-01-26'],
  [2029, '2029-02-13'],
  [2030, '2030-02-02'],
  [2031, '2031-01-23'],
  [2032, '2032-02-11'],
  [2033, '2033-01-31'],
  [2034, '2034-02-19'],
  [2035, '2035-02-08'],
  [2036, '2036-01-28'],
  [2037, '2037-02-15'],
  [2038, '2038-02-04'],
  [2039, '2039-01-24'],
  [2040, '2040-02-12'],
  [2041, '2041-02-01'],
  [2042, '2042-01-22'],
  [2043, '2043-02-10'],
  [2044, '2044-01-30'],
  [2045, '2045-02-17'],
  [2046, '2046-02-06'],
  [2047, '2047-01-26'],
  [2048, '2048-02-14'],
  [2049, '2049-02-02'],
  [2050, '2050-01-23'],
];

function formatDate(d) {
  const y = d.getUTCFullYear();
  const m = String(d.getUTCMonth() + 1).padStart(2, '0');
  const day = String(d.getUTCDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

const expectedByDate = new Map();
for (const [code, startStr, endStr] of GOLDEN_RANGES) {
  const cur = new Date(`${startStr}T00:00:00Z`);
  const end = new Date(`${endStr}T00:00:00Z`);
  while (cur <= end) {
    expectedByDate.set(formatDate(cur), code);
    cur.setUTCDate(cur.getUTCDate() + 1);
  }
}

const errors = [];
let totalDays = 0;
const cur = new Date('2026-01-01T00:00:00Z');
const end = new Date('2050-12-31T00:00:00Z');
while (cur <= end) {
  const iso = formatDate(cur);
  const actual = resolveVietnameseHoliday(iso);
  const expected = expectedByDate.get(iso) ?? null;
  if (actual !== expected) {
    errors.push(`Date ${iso}: expected=${expected}, actual=${actual}`);
    if (errors.length >= 20) break;
  }
  totalDays += 1;
  cur.setUTCDate(cur.getUTCDate() + 1);
}

// Verify all 25 Lunar New Year Day 1 (01/01 Lunar, non-leap)
for (const [year, iso] of GOLDEN_TET_DAY1) {
  const [yy, mm, dd] = iso.split('-').map(Number);
  const l = solarToVietnameseLunar(dd, mm, yy);
  if (l.day !== 1 || l.month !== 1 || l.isLeap || l.year !== year) {
    errors.push(`Tet Day 1 ${iso}: got ${JSON.stringify(l)}`);
  }
}

// Critical edge cases
const ny2026 = getSeasonalSpec({ enabled: true, todayVn: '2026-12-31', theme: 'ins', lang: 'vi' });
if (!ny2026 || ny2026.stateKey !== 'new_year:2027' || !ny2026.shortLabel.includes('2027')) {
  errors.push(`31/12/2026 must greet 2027, got ${JSON.stringify(ny2026)}`);
}
const dec30 = getSeasonalSpec({ enabled: true, todayVn: '2026-12-30', theme: 'ins', lang: 'vi' });
if (dec30 !== null) {
  errors.push(`30/12/2026 must be normal day (null), got ${dec30.holiday}`);
}
const offSpec = getSeasonalSpec({ enabled: false, todayVn: '2026-12-31', previewHoliday: 'tet', theme: 'ins', lang: 'vi' });
if (offSpec !== null) {
  errors.push(`enabled=false must return null even with previewHoliday set`);
}
const memorial = getSeasonalSpec({ enabled: true, todayVn: '2026-07-27', theme: 'dark', lang: 'vi' });
if (!memorial || memorial.mood !== 'memorial' || memorial.ribbonHeightPx !== 2) {
  errors.push(`27/7 must be Memorial mood with 2px ribbon, got ${JSON.stringify(memorial)}`);
}
if (resolveVietnameseHoliday('2042-04-29') !== 'gio_to' || resolveVietnameseHoliday('2042-04-30') !== 'reunification') {
  errors.push('2042-04-29 lunar priority (gio_to over reunification) failed');
}

if (errors.length > 0) {
  console.error('SEASONAL GOLDEN VERIFICATION FAILED:');
  for (const e of errors) console.error('  -', e);
  process.exit(1);
}
console.log(`SEASONAL GOLDEN PASSED (${totalDays}/9131 days 2026-2050, 25/25 Tet 1/1 Lunar, all edge cases 0 drift)`);

