import { ICON_PATHS, type IconName } from '@/components/icon_paths';

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={ICON_PATHS[name]} />
    </svg>
  );
}

export function LabelledIcon({ name, size, label, className = 'icon-box' }: { name: IconName; size: number; label: string; className?: string }) {
  return <span role="img" aria-label={label} title={label} className={className}><Icon name={name} size={size} /></span>;
}
