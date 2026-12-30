import type { SeasonalHoliday, SeasonalSpec } from '../../lib/seasonal';

function SeasonalGlyph({ holiday, color }: { holiday: SeasonalHoliday; color: string }) {
  // Minimal geometric vector glyphs — Memorial (27/7) strictly uses serene lotus, zero festive motifs.
  switch (holiday) {
    case 'war_invalids':
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <path
            d="M8 2.5C6.8 5 6.8 7.6 8 9.8C9.2 7.6 9.2 5 8 2.5Z"
            fill={color}
            opacity="0.9"
          />
          <path
            d="M8 10C5.6 9.6 3.7 8 3 5.7C4.8 6.4 6.4 7.7 8 10Z"
            fill={color}
            opacity="0.65"
          />
          <path
            d="M8 10C10.4 9.6 12.3 8 13 5.7C11.2 6.4 9.6 7.7 8 10Z"
            fill={color}
            opacity="0.65"
          />
          <path d="M4 12.2H12" stroke={color} strokeWidth="1.2" strokeLinecap="round" />
        </svg>
      );
    case 'tet':
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <circle cx="8" cy="4.2" r="2.1" fill={color} />
          <circle cx="11.6" cy="6.8" r="2.1" fill={color} />
          <circle cx="10.2" cy="11.1" r="2.1" fill={color} />
          <circle cx="5.8" cy="11.1" r="2.1" fill={color} />
          <circle cx="4.4" cy="6.8" r="2.1" fill={color} />
          <circle cx="8" cy="8" r="1.4" fill="#ffffff" opacity="0.85" />
        </svg>
      );
    case 'mid_autumn':
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <circle cx="8" cy="8" r="5" fill={color} />
          <circle cx="10.2" cy="6.2" r="1.1" fill="#ffffff" opacity="0.35" />
        </svg>
      );
    case 'national_day':
    case 'reunification':
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <path
            d="M8 2.2L9.5 6.1L13.7 6.3L10.4 8.9L11.5 13L8 10.6L4.5 13L5.6 8.9L2.3 6.3L6.5 6.1Z"
            fill={color}
          />
        </svg>
      );
    case 'christmas':
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <path d="M8 2L12.8 11.5H3.2L8 2Z" fill={color} />
          <rect x="7.1" y="11.5" width="1.8" height="2.5" fill={color} />
        </svg>
      );
    case 'gio_to':
    case 'culture_day':
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <circle cx="8" cy="8" r="5.2" fill="none" stroke={color} strokeWidth="1.4" />
          <circle cx="8" cy="8" r="2.2" fill={color} />
        </svg>
      );
    default:
      return (
        <svg viewBox="0 0 16 16" className="h-3 w-3 shrink-0" aria-hidden="true">
          <path d="M8 1.8L9.6 6.4L14.2 8L9.6 9.6L8 14.2L6.4 9.6L1.8 8L6.4 6.4Z" fill={color} />
        </svg>
      );
  }
}

// Line layer: 2px for Memorial (27/7), 3px for Festive & Commemorative; zero layout shift.
export function SeasonalRibbon({ spec }: { spec: SeasonalSpec | null }) {
  if (!spec) return null;
  return (
    <div
      data-seasonal-ribbon={spec.holiday}
      data-seasonal-mood={spec.mood}
      aria-hidden="true"
      className="pointer-events-none absolute inset-x-0 bottom-0"
      style={{
        height: `${spec.ribbonHeightPx}px`,
        background: spec.ribbonGradient,
      }}
    />
  );
}

// Point layer: WCAG 2.2 AA greeting pill in StatusBar (hidden below 360px per UI_SEASONAL_EFFECTS.md §3).
export function SeasonalFooterPill({ spec }: { spec: SeasonalSpec | null }) {
  if (!spec) return null;
  return (
    <span
      data-seasonal-pill={spec.stateKey}
      title={spec.tooltip}
      className="hidden shrink-0 items-center gap-1 rounded border px-1.5 py-[1px] font-sans text-[10px] font-medium leading-tight min-[360px]:inline-flex"
      style={{
        backgroundColor: spec.pillBg,
        borderColor: spec.pillBorder,
        color: spec.pillText,
      }}
    >
      <SeasonalGlyph holiday={spec.holiday} color={spec.pillAccent} />
      <span className="hidden sm:inline">{spec.shortLabel}</span>
    </span>
  );
}

