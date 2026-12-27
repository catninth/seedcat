const HEAD = 'M12 6 L25 16 Q32 14.5 39 16 L52 6 Q55.5 4.5 56 9 L58 36 Q58 59 32 59 Q6 59 6 36 L8 9 Q8.5 4.5 12 6Z';

export function CatHead({ size, asleep = false, eyes = 'var(--cat-eye)', outlined = false }: { size: number; asleep?: boolean; eyes?: string; outlined?: boolean }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <path d={HEAD} fill="var(--cat)" stroke={outlined ? 'var(--edge)' : undefined} strokeWidth="2.5" />
      {asleep ? <path d="M15 34q6 5 12 0M37 34q6 5 12 0" stroke={eyes} strokeWidth="3" fill="none" strokeLinecap="round" /> : (
        <>
          <ellipse cx="21" cy="34" rx="7" ry="7.5" fill={eyes} />
          <ellipse cx="43" cy="34" rx="7" ry="7.5" fill={eyes} />
        </>
      )}
    </svg>
  );
}

export function PeekingCat({ awake }: { awake: boolean }) {
  return (
    <svg className="cat" width="64" height="47" viewBox="0 0 64 47" aria-hidden="true">
      <path d="M12 4 L25 14 Q32 12.5 39 14 L52 4 Q55.5 2.5 56 7 L58 34 L58 40 L6 40 L6 34 L8 7 Q8.5 2.5 12 4Z" fill="var(--cat)" />
      {awake ? (
        <>
          <ellipse cx="21" cy="28" rx="6" ry="6.5" fill="var(--cat-eye)" />
          <ellipse cx="43" cy="28" rx="6" ry="6.5" fill="var(--cat-eye)" />
          <path d="M21 24.5v8M43 24.5v8" stroke="#17181f" strokeWidth="3" strokeLinecap="round" />
        </>
      ) : <path d="M15 28q6 5 12 0M37 28q6 5 12 0" stroke="var(--cat-eye)" strokeWidth="2.5" fill="none" strokeLinecap="round" />}
      <rect x="10" y="34" width="14" height="12" rx="6" fill="var(--cat)" />
      <rect x="40" y="34" width="14" height="12" rx="6" fill="var(--cat)" />
    </svg>
  );
}

export function SleepingCat() {
  return (
    <svg width="250" height="128" viewBox="0 0 250 128" aria-hidden="true">
      <ellipse cx="125" cy="116" rx="112" ry="9" fill="var(--line)" />
      <path d="M52 112 Q46 58 104 54 Q176 50 194 86 Q204 112 176 114 Z" fill="var(--cat)" />
      <path d="M180 104 Q232 112 224 78 Q221 66 211 71" fill="none" stroke="var(--cat)" strokeWidth="13" strokeLinecap="round" />
      <path d="M34 52 L47 63 Q58 60 69 63 L82 52 Q86 50 87 55 L89 84 Q89 112 58 112 Q27 112 27 84 L29 55 Q30 50 34 52Z" fill="var(--cat)" stroke="var(--surface)" strokeWidth="3" />
      <path d="M38 85q7 6 14 0M64 85q7 6 14 0" stroke="var(--cat-eye)" strokeWidth="3" fill="none" strokeLinecap="round" />
      <path d="M55 95l3 3 3-3" stroke="var(--cat-eye)" strokeWidth="2.5" fill="none" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
