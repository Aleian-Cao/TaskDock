import type { Lang } from '../i18n';
import type { ResolvedTheme } from './theme';

export type SeasonalMood = 'festive' | 'commemorative' | 'memorial';

export type SeasonalHoliday =
  | 'tet'
  | 'new_year'
  | 'gio_to'
  | 'reunification'
  | 'war_invalids'
  | 'mid_autumn'
  | 'national_day'
  | 'culture_day'
  | 'christmas';

export const ALL_HOLIDAYS: SeasonalHoliday[] = [
  'new_year',
  'tet',
  'gio_to',
  'reunification',
  'war_invalids',
  'mid_autumn',
  'national_day',
  'culture_day',
  'christmas',
];

export interface LunarDate {
  day: number;
  month: number;
  year: number;
  isLeap: boolean;
}

export interface SeasonalSpec {
  holiday: SeasonalHoliday;
  mood: SeasonalMood;
  stateKey: string;
  ribbonHeightPx: 2 | 3;
  ribbonGradient: string;
  headerWash: string;
  footerWash: string;
  pillBg: string;
  pillBorder: string;
  pillText: string;
  pillAccent: string;
  shortLabel: string;
  tooltip: string;
}

// Astronomical Vietnamese Lunar Calendar (UTC+7 / Asia/Ho_Chi_Minh), Ho Ngoc Duc / Jean Meeus algorithm.
// 100% offline, deterministic, handles 29/30-day lunar months and leap months across 1900-2100+.
const VN_TZ = 7.0;

function jdFromDate(dd: number, mm: number, yy: number): number {
  const a = Math.floor((14 - mm) / 12);
  const y = yy + 4800 - a;
  const m = mm + 12 * a - 3;
  let jd =
    dd +
    Math.floor((153 * m + 2) / 5) +
    365 * y +
    Math.floor(y / 4) -
    Math.floor(y / 100) +
    Math.floor(y / 400) -
    32045;
  if (jd < 2299161) {
    jd =
      dd +
      Math.floor((153 * m + 2) / 5) +
      365 * y +
      Math.floor(y / 4) -
      32083;
  }
  return jd;
}

function newMoon(k: number): number {
  const T = k / 1236.85;
  const T2 = T * T;
  const T3 = T2 * T;
  const dr = Math.PI / 180.0;
  let jd1 = 2415020.75933 + 29.53058868 * k + 0.0001178 * T2 - 0.000000155 * T3;
  jd1 += 0.00033 * Math.sin((166.56 + 132.87 * T - 0.009173 * T2) * dr);
  const M = 359.2242 + 29.10535608 * k - 0.0000333 * T2 - 0.00000347 * T3;
  const Mpr = 306.0253 + 385.81691806 * k + 0.0107306 * T2 + 0.00001236 * T3;
  const F = 21.2964 + 390.67050646 * k - 0.0016528 * T2 - 0.00000239 * T3;
  let c1 = (0.1734 - 0.000393 * T) * Math.sin(M * dr) + 0.0021 * Math.sin(2 * dr * M);
  c1 = c1 - 0.4068 * Math.sin(Mpr * dr) + 0.0161 * Math.sin(dr * 2 * Mpr);
  c1 = c1 - 0.0004 * Math.sin(dr * 3 * Mpr);
  c1 = c1 + 0.0104 * Math.sin(dr * 2 * F) - 0.0051 * Math.sin(dr * (M + Mpr));
  c1 = c1 - 0.0074 * Math.sin(dr * (M - Mpr)) + 0.0004 * Math.sin(dr * (2 * F + M));
  c1 = c1 - 0.0004 * Math.sin(dr * (2 * F - M)) - 0.0006 * Math.sin(dr * (2 * F + Mpr));
  c1 = c1 + 0.001 * Math.sin(dr * (2 * F - Mpr)) + 0.0005 * Math.sin(dr * (2 * Mpr + M));
  const deltat =
    T < -11
      ? 0.001 + 0.000839 * T + 0.0002261 * T2 - 0.00000845 * T3 - 0.000000081 * T * T3
      : -0.000278 + 0.000265 * T + 0.000262 * T2;
  return jd1 + c1 - deltat;
}

function getNewMoonDay(k: number, tz = VN_TZ): number {
  return Math.floor(newMoon(k) + 0.5 + tz / 24.0);
}

function sunLongitude(jdn: number): number {
  const T = (jdn - 2451545.0) / 36525.0;
  const T2 = T * T;
  const dr = Math.PI / 180.0;
  const M = 357.5291 + 35999.0503 * T - 0.0001559 * T2 - 0.00000048 * T * T2;
  const L0 = 280.46645 + 36000.76983 * T + 0.0003032 * T2;
  let DL = (1.9146 - 0.004817 * T - 0.000014 * T2) * Math.sin(dr * M);
  DL += (0.019993 - 0.000101 * T) * Math.sin(dr * 2 * M) + 0.00029 * Math.sin(dr * 3 * M);
  let L = (L0 + DL) * dr;
  L -= Math.PI * 2 * Math.floor(L / (Math.PI * 2));
  return L;
}

function getSunLongitude(dayNumber: number, tz = VN_TZ): number {
  return Math.floor((sunLongitude(dayNumber - 0.5 - tz / 24.0) / Math.PI) * 6.0);
}

function getLunarMonth11(yy: number, tz = VN_TZ): number {
  const off = jdFromDate(31, 12, yy) - 2415021;
  const k = Math.floor(off / 29.530588853);
  let nm = getNewMoonDay(k, tz);
  if (getSunLongitude(nm, tz) >= 9) {
    nm = getNewMoonDay(k - 1, tz);
  }
  return nm;
}

function getLeapMonthOffset(a11: number, tz = VN_TZ): number {
  const k = Math.floor((a11 - 2415021.076998695) / 29.530588853 + 0.5);
  let last = 0;
  let i = 1;
  let arc = getSunLongitude(getNewMoonDay(k + i, tz), tz);
  do {
    last = arc;
    i += 1;
    arc = getSunLongitude(getNewMoonDay(k + i, tz), tz);
  } while (arc !== last && i < 14);
  return i - 1;
}

export function solarToVietnameseLunar(dd: number, mm: number, yy: number): LunarDate {
  const dayNumber = jdFromDate(dd, mm, yy);
  const k = Math.floor((dayNumber - 2415021.076998695) / 29.530588853);
  let monthStart = getNewMoonDay(k + 1, VN_TZ);
  if (monthStart > dayNumber) monthStart = getNewMoonDay(k, VN_TZ);
  let a11 = getLunarMonth11(yy, VN_TZ);
  let b11 = a11;
  let lunarYear: number;
  if (a11 >= monthStart) {
    lunarYear = yy;
    a11 = getLunarMonth11(yy - 1, VN_TZ);
  } else {
    lunarYear = yy + 1;
    b11 = getLunarMonth11(yy + 1, VN_TZ);
  }
  const lunarDay = dayNumber - monthStart + 1;
  const diff = Math.floor((monthStart - a11) / 29.0);
  let lunarLeap = false;
  let lunarMonth = diff + 11;
  if (b11 - a11 > 365) {
    const leapMonthDiff = getLeapMonthOffset(a11, VN_TZ);
    if (diff >= leapMonthDiff) {
      lunarMonth = diff + 10;
      if (diff === leapMonthDiff) lunarLeap = true;
    }
  }
  if (lunarMonth > 12) lunarMonth -= 12;
  if (lunarMonth >= 11 && diff < 4) lunarYear -= 1;
  return { day: lunarDay, month: lunarMonth, year: lunarYear, isLeap: lunarLeap };
}

export function parseVnIsoDate(isoDate: string): { yy: number; mm: number; dd: number } | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate.trim());
  if (!m) return null;
  return { yy: Number(m[1]), mm: Number(m[2]), dd: Number(m[3]) };
}

export function newYearDisplayYear(yy: number, mm: number): number {
  return mm === 12 ? yy + 1 : yy;
}

// Day-keyed cache (zero background timer rollover — UI_SEASONAL_EFFECTS.md §4.2).
let cachedDateKey = '';
let cachedHoliday: SeasonalHoliday | null = null;

export function resolveVietnameseHoliday(isoDateVn: string): SeasonalHoliday | null {
  if (isoDateVn === cachedDateKey) return cachedHoliday;
  const parsed = parseVnIsoDate(isoDateVn);
  if (!parsed) return null;
  const { dd, mm, yy } = parsed;
  const l = solarToVietnameseLunar(dd, mm, yy);

  let result: SeasonalHoliday | null = null;
  // Lunar occasions always checked before solar (e.g. 29/04/2042 = 10/03 AL -> Gio To wins).
  if ((l.month === 12 && (l.isLeap || l.day >= 15)) || (!l.isLeap && l.month === 1 && l.day <= 6)) {
    result = 'tet';
  } else if (!l.isLeap && l.month === 3 && (l.day === 9 || l.day === 10)) {
    result = 'gio_to';
  } else if (!l.isLeap && l.month === 8 && l.day >= 13 && l.day <= 15) {
    result = 'mid_autumn';
  } else if ((mm === 12 && dd === 31) || (mm === 1 && dd <= 2)) {
    result = 'new_year';
  } else if ((mm === 4 && dd >= 29) || (mm === 5 && dd === 1)) {
    result = 'reunification';
  } else if (mm === 7 && (dd === 26 || dd === 27)) {
    result = 'war_invalids';
  } else if (mm === 9 && dd >= 1 && dd <= 3) {
    result = 'national_day';
  } else if (mm === 11 && (dd === 23 || dd === 24)) {
    result = 'culture_day';
  } else if (mm === 12 && dd >= 22 && dd <= 26) {
    result = 'christmas';
  }

  cachedDateKey = isoDateVn;
  cachedHoliday = result;
  return result;
}

export function isValidHoliday(raw: string | null | undefined): raw is SeasonalHoliday {
  return !!raw && (ALL_HOLIDAYS as string[]).includes(raw);
}

export function getSeasonalSpec(params: {
  enabled: boolean;
  todayVn: string;
  previewHoliday?: string | null;
  theme: ResolvedTheme;
  lang: Lang;
}): SeasonalSpec | null {
  if (!params.enabled) return null;
  const parsed = parseVnIsoDate(params.todayVn) ?? { yy: 2027, mm: 1, dd: 1 };
  const holiday: SeasonalHoliday | null = isValidHoliday(params.previewHoliday)
    ? params.previewHoliday
    : resolveVietnameseHoliday(params.todayVn);
  if (!holiday) return null;

  const dark = params.theme === 'dark';
  const ins = params.theme === 'ins';
  const vi = params.lang !== 'en';
  const nyYear = newYearDisplayYear(parsed.yy, parsed.mm);

  switch (holiday) {
    case 'tet':
      return {
        holiday,
        mood: 'festive',
        stateKey: 'tet',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #ef4444 0%, #fcd34d 50%, #dc2626 100%)'
          : ins
            ? 'linear-gradient(90deg, #f87171 0%, #fde047 50%, #fb7185 100%)'
            : 'linear-gradient(90deg, #dc2626 0%, #f59e0b 50%, #b91c1c 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(153,27,27,0.22) 0%, rgba(180,83,9,0.18) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(251,191,36,0.08) 0%, rgba(248,113,113,0.06) 100%)'
            : 'linear-gradient(90deg, rgba(220,38,38,0.08) 0%, rgba(245,158,11,0.10) 100%)',
        footerWash: dark ? 'rgba(153,27,27,0.16)' : ins ? 'rgba(251,191,36,0.06)' : 'rgba(245,158,11,0.09)',
        pillBg: dark ? '#3f1215' : ins ? '#3f1215' : '#fee2e2',
        pillBorder: dark ? '#dc2626' : ins ? '#f87171' : '#fca5a5',
        pillText: dark ? '#fecaca' : ins ? '#fee2e2' : '#991b1b',
        pillAccent: dark ? '#fcd34d' : ins ? '#fde047' : '#b45309',
        shortLabel: vi ? 'Tết Nguyên đán' : 'Lunar New Year',
        tooltip: vi ? 'An khang Thịnh vượng · Tết Nguyên đán' : 'Happy Lunar New Year · Prosperity & Peace',
      };

    case 'new_year':
      return {
        holiday,
        mood: 'festive',
        stateKey: `new_year:${nyYear}`,
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #60a5fa 0%, #fcd34d 50%, #38bdf8 100%)'
          : ins
            ? 'linear-gradient(90deg, #93c5fd 0%, #fde68a 50%, #7dd3fc 100%)'
            : 'linear-gradient(90deg, #2563eb 0%, #d97706 50%, #1d4ed8 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(29,78,216,0.20) 0%, rgba(180,83,9,0.16) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(37,99,235,0.20) 0%, rgba(217,119,6,0.22) 100%)'
            : 'linear-gradient(90deg, rgba(37,99,235,0.07) 0%, rgba(217,119,6,0.09) 100%)',
        footerWash: dark ? 'rgba(29,78,216,0.15)' : ins ? 'rgba(37,99,235,0.20)' : 'rgba(59,130,246,0.08)',
        pillBg: dark ? '#172b52' : ins ? '#173d8e' : '#dbeafe',
        pillBorder: dark ? '#3b82f6' : ins ? '#93c5fd' : '#93c5fd',
        pillText: dark ? '#bfdbfe' : ins ? '#ffffff' : '#1e3a8a',
        pillAccent: dark ? '#fcd34d' : ins ? '#fde68a' : '#b45309',
        shortLabel: vi ? `Năm mới ${nyYear}` : `New Year ${nyYear}`,
        tooltip: vi ? `Chúc mừng Năm mới ${nyYear}` : `Happy New Year ${nyYear}`,
      };

    case 'mid_autumn':
      return {
        holiday,
        mood: 'festive',
        stateKey: 'mid_autumn',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #818cf8 0%, #fcd34d 50%, #f59e0b 100%)'
          : ins
            ? 'linear-gradient(90deg, #a5b4fc 0%, #fde68a 50%, #fcd34d 100%)'
            : 'linear-gradient(90deg, #4338ca 0%, #f59e0b 50%, #b45309 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(49,46,129,0.22) 0%, rgba(180,83,9,0.18) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(67,56,202,0.20) 0%, rgba(245,158,11,0.22) 100%)'
            : 'linear-gradient(90deg, rgba(67,56,202,0.07) 0%, rgba(245,158,11,0.10) 100%)',
        footerWash: dark ? 'rgba(55,48,163,0.15)' : ins ? 'rgba(67,56,202,0.20)' : 'rgba(245,158,11,0.09)',
        pillBg: dark ? '#231e4f' : ins ? '#231e4f' : '#fef3c7',
        pillBorder: dark ? '#6366f1' : ins ? '#fcd34d' : '#fcd34d',
        pillText: dark ? '#fde68a' : ins ? '#fef3c7' : '#78350f',
        pillAccent: dark ? '#fbbf24' : ins ? '#fbbf24' : '#b45309',
        shortLabel: vi ? 'Trung thu · 15/8 ÂL' : 'Mid-Autumn Festival',
        tooltip: vi ? 'Tết Trung thu ấm áp · Rằm tháng 8 Âm lịch' : 'Happy Mid-Autumn Festival · 15th of 8th Lunar Month',
      };

    case 'christmas':
      return {
        holiday,
        mood: 'festive',
        stateKey: 'christmas',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #2dd4bf 0%, #fcd34d 50%, #f87171 100%)'
          : ins
            ? 'linear-gradient(90deg, #5eead4 0%, #fde68a 50%, #fda4af 100%)'
            : 'linear-gradient(90deg, #0f766e 0%, #b45309 50%, #991b1b 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(15,118,110,0.20) 0%, rgba(136,19,55,0.18) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(13,148,136,0.22) 0%, rgba(190,18,60,0.18) 100%)'
            : 'linear-gradient(90deg, rgba(15,118,110,0.08) 0%, rgba(153,27,27,0.08) 100%)',
        footerWash: dark ? 'rgba(15,118,110,0.15)' : ins ? 'rgba(13,148,136,0.18)' : 'rgba(13,148,136,0.08)',
        pillBg: dark ? '#0b322e' : ins ? '#0b322e' : '#ccfbf1',
        pillBorder: dark ? '#14b8a6' : ins ? '#5eead4' : '#5eead4',
        pillText: dark ? '#99f6e4' : ins ? '#ccfbf1' : '#115e59',
        pillAccent: dark ? '#f87171' : ins ? '#fda4af' : '#991b1b',
        shortLabel: vi ? 'Giáng sinh An lành' : 'Merry Christmas',
        tooltip: vi ? 'Chúc mùa Giáng sinh an lành' : 'Merry Christmas',
      };

    case 'gio_to':
      return {
        holiday,
        mood: 'commemorative',
        stateKey: 'gio_to',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #b45309 0%, #fbbf24 50%, #92400e 100%)'
          : ins
            ? 'linear-gradient(90deg, #d97706 0%, #fde68a 50%, #b45309 100%)'
            : 'linear-gradient(90deg, #92400e 0%, #d97706 50%, #78350f 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(120,53,15,0.20) 0%, rgba(180,83,9,0.18) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(146,64,14,0.22) 0%, rgba(217,119,6,0.18) 100%)'
            : 'linear-gradient(90deg, rgba(146,64,14,0.08) 0%, rgba(180,83,9,0.09) 100%)',
        footerWash: dark ? 'rgba(120,53,15,0.14)' : ins ? 'rgba(146,64,14,0.18)' : 'rgba(180,83,9,0.08)',
        pillBg: dark ? '#362309' : ins ? '#362309' : '#fef3c7',
        pillBorder: dark ? '#b45309' : ins ? '#fcd34d' : '#fcd34d',
        pillText: dark ? '#fde68a' : ins ? '#fef3c7' : '#78350f',
        pillAccent: dark ? '#f59e0b' : ins ? '#fbbf24' : '#92400e',
        shortLabel: vi ? 'Giỗ Tổ Hùng Vương · 10/3 ÂL' : "Hung Kings' Day · 10/3 Lunar",
        tooltip: vi ? 'Uống nước nhớ nguồn · Giỗ Tổ Hùng Vương 10/3 Âm lịch' : "Hung Kings' Commemoration Day",
      };

    case 'reunification':
      return {
        holiday,
        mood: 'commemorative',
        stateKey: 'reunification',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #ef4444 0%, #facc15 50%, #ef4444 100%)'
          : ins
            ? 'linear-gradient(90deg, #f87171 0%, #fde047 50%, #f87171 100%)'
            : 'linear-gradient(90deg, #dc2626 0%, #eab308 50%, #b91c1c 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(153,27,27,0.20) 0%, rgba(161,98,7,0.16) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(250,204,21,0.08) 0%, rgba(248,113,113,0.06) 100%)'
            : 'linear-gradient(90deg, rgba(220,38,38,0.08) 0%, rgba(202,138,4,0.08) 100%)',
        footerWash: dark ? 'rgba(153,27,27,0.14)' : ins ? 'rgba(250,204,21,0.06)' : 'rgba(220,38,38,0.08)',
        pillBg: dark ? '#3b1316' : ins ? '#3b1316' : '#fee2e2',
        pillBorder: dark ? '#b91c1c' : ins ? '#f87171' : '#fca5a5',
        pillText: dark ? '#fecaca' : ins ? '#fee2e2' : '#991b1b',
        pillAccent: dark ? '#facc15' : ins ? '#fde047' : '#a16207',
        shortLabel: vi ? 'Kỷ niệm 30/4 – 1/5' : '30/4 – 1/5 Holiday',
        tooltip: vi ? 'Kỷ niệm Ngày Giải phóng 30/4 & Quốc tế Lao động 1/5' : 'Reunification Day 30/4 & Labor Day 1/5',
      };

    case 'national_day':
      return {
        holiday,
        mood: 'commemorative',
        stateKey: 'national_day',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #dc2626 0%, #facc15 50%, #dc2626 100%)'
          : ins
            ? 'linear-gradient(90deg, #f87171 0%, #fde047 50%, #f87171 100%)'
            : 'linear-gradient(90deg, #b91c1c 0%, #eab308 50%, #b91c1c 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(153,27,27,0.22) 0%, rgba(127,29,29,0.20) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(250,204,21,0.08) 0%, rgba(248,113,113,0.06) 100%)'
            : 'linear-gradient(90deg, rgba(185,28,28,0.09) 0%, rgba(220,38,38,0.08) 100%)',
        footerWash: dark ? 'rgba(153,27,27,0.16)' : ins ? 'rgba(250,204,21,0.06)' : 'rgba(185,28,28,0.08)',
        pillBg: dark ? '#3b1316' : ins ? '#3b1316' : '#fee2e2',
        pillBorder: dark ? '#dc2626' : ins ? '#f87171' : '#fca5a5',
        pillText: dark ? '#fecaca' : ins ? '#fee2e2' : '#991b1b',
        pillAccent: dark ? '#facc15' : ins ? '#fde047' : '#a16207',
        shortLabel: vi ? 'Quốc khánh 2/9' : 'National Day 2/9',
        tooltip: vi ? 'Chào mừng Ngày Quốc khánh nước CHXHCN Việt Nam 2/9' : 'Vietnam National Day · September 2',
      };

    case 'culture_day':
      return {
        holiday,
        mood: 'commemorative',
        stateKey: 'culture_day',
        ribbonHeightPx: 3,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #2dd4bf 0%, #f59e0b 50%, #ea580c 100%)'
          : ins
            ? 'linear-gradient(90deg, #5eead4 0%, #fde68a 50%, #fdba74 100%)'
            : 'linear-gradient(90deg, #0f766e 0%, #b45309 50%, #9a3412 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(17,94,89,0.20) 0%, rgba(154,52,18,0.18) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(15,118,110,0.20) 0%, rgba(180,83,9,0.18) 100%)'
            : 'linear-gradient(90deg, rgba(15,118,110,0.08) 0%, rgba(180,83,9,0.08) 100%)',
        footerWash: dark ? 'rgba(17,94,89,0.14)' : ins ? 'rgba(15,118,110,0.18)' : 'rgba(15,118,110,0.08)',
        pillBg: dark ? '#0d2e2b' : ins ? '#0d2e2b' : '#f0fdfa',
        pillBorder: dark ? '#14b8a6' : ins ? '#5eead4' : '#5eead4',
        pillText: dark ? '#99f6e4' : ins ? '#ccfbf1' : '#115e59',
        pillAccent: dark ? '#f59e0b' : ins ? '#fde68a' : '#9a3412',
        shortLabel: vi ? 'Ngày Văn hóa VN · 24/11' : 'Vietnam Culture Day · 24/11',
        tooltip: vi ? 'Tôn vinh bản sắc & di sản văn hóa Việt Nam · 24/11' : 'Vietnamese Cultural Heritage Day · Nov 24',
      };

    case 'war_invalids':
      // Memorial mood: strictly solemn 2px muted ribbon, ivory lotus, NO bright red/gold or festive motifs.
      return {
        holiday,
        mood: 'memorial',
        stateKey: 'war_invalids',
        ribbonHeightPx: 2,
        ribbonGradient: dark
          ? 'linear-gradient(90deg, #64748b 0%, #d4b483 50%, #64748b 100%)'
          : ins
            ? 'linear-gradient(90deg, #94a3b8 0%, #e6d3b3 50%, #94a3b8 100%)'
            : 'linear-gradient(90deg, #64748b 0%, #a1804a 50%, #64748b 100%)',
        headerWash: dark
          ? 'linear-gradient(90deg, rgba(71,85,105,0.16) 0%, rgba(120,90,40,0.14) 100%)'
          : ins
            ? 'linear-gradient(90deg, rgba(51,65,85,0.18) 0%, rgba(161,128,74,0.16) 100%)'
            : 'linear-gradient(90deg, rgba(100,116,139,0.07) 0%, rgba(161,128,74,0.07) 100%)',
        footerWash: dark ? 'rgba(71,85,105,0.12)' : ins ? 'rgba(51,65,85,0.16)' : 'rgba(161,128,74,0.07)',
        pillBg: dark ? '#252b36' : ins ? '#252b36' : '#f8f5f0',
        pillBorder: dark ? '#786545' : ins ? '#b08d57' : '#d6c7ae',
        pillText: dark ? '#e6d8c3' : ins ? '#f5efe6' : '#4a3d28',
        pillAccent: dark ? '#d4b483' : ins ? '#e6d3b3' : '#92703a',
        shortLabel: vi ? 'Tri ân 27/7' : 'Remembrance 27/7',
        tooltip: vi ? 'Uống nước nhớ nguồn · Tri ân Ngày Thương binh – Liệt sĩ 27/7' : 'War Invalids and Martyrs Remembrance Day · July 27',
      };
  }
}
