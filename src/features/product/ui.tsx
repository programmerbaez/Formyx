import {
  AlertOctagon,
  ArrowDown,
  ArrowUp,
  BookOpen,
  Bug,
  Circle,
  Code2,
  Cpu,
  Database,
  FlaskConical,
  Folder,
  Globe,
  Layers,
  Minus,
  Package,
  RefreshCw,
  Rocket,
  Shield,
  Sparkles,
  Terminal,
  TrendingUp,
  Wrench,
  type LucideIcon,
} from 'lucide-react';
import { useProduct } from './context';

export const ACCENT_PRESETS = [
  '#694185',
  '#a78bca',
  '#635bff',
  '#7770db',
  '#2563eb',
  '#0d9488',
  '#16a34a',
  '#d97706',
  '#dc2626',
  '#db2777',
];

export const PROJECT_ICON_MAP: Record<string, LucideIcon> = {
  folder: Folder,
  cpu: Cpu,
  rocket: Rocket,
  terminal: Terminal,
  code: Code2,
  layers: Layers,
  shield: Shield,
  database: Database,
  globe: Globe,
  package: Package,
  sparkles: Sparkles,
  wrench: Wrench,
};

export const PROJECT_ICON_KEYS = Object.keys(PROJECT_ICON_MAP);

export const STATUS_DOT_COLOR: Record<string, string> = {
  backlog: '#64748b',
  pending: '#3b82f6',
  planned: '#3b82f6',
  in_progress: '#6366f1',
  active: '#6366f1',
  review: '#d97706',
  paused: '#d97706',
  testing: '#0d9488',
  completed: '#16a34a',
  cancelled: '#6b7280',
  archived: '#6b7280',
  custom: '#8b5cf6',
};

const PRIORITY_ICON = {
  urgent: AlertOctagon,
  high: ArrowUp,
  medium: Minus,
  low: ArrowDown,
  none: Circle,
} as const;

const KIND_ICON = {
  feature: Sparkles,
  bug: Bug,
  improvement: TrendingUp,
  refactor: RefreshCw,
  documentation: BookOpen,
  test: FlaskConical,
  security: Shield,
  maintenance: Wrench,
} as const;

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return '?';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function suggestPrefix(name: string): string {
  const words = name
    .trim()
    .replace(/[^a-zA-Z0-9\s]/g, ' ')
    .split(/\s+/)
    .filter(Boolean);
  if (!words.length) return 'DEV';
  const raw =
    words.length >= 2
      ? words
          .slice(0, 4)
          .map((w) => w[0])
          .join('')
      : words[0].slice(0, 4);
  return raw.toUpperCase().padEnd(2, 'X').slice(0, 8);
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function ProjectIcon({
  icon,
  color,
  size = 16,
}: {
  icon?: string | null;
  color?: string | null;
  size?: number;
}) {
  const key = icon?.trim().toLowerCase() || 'folder';
  const Icon = Object.prototype.hasOwnProperty.call(PROJECT_ICON_MAP, key)
    ? PROJECT_ICON_MAP[key] : Folder;
  const fill = color && /^#[0-9a-f]{6}$/i.test(color) ? color : undefined;
  const luminance = fill ? [1, 3, 5].map((offset) => {
    const channel = parseInt(fill.slice(offset, offset + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  }).reduce((sum, channel, index) => sum + channel * [0.2126, 0.7152, 0.0722][index], 0) : null;
  const badgeSize = size + (size >= 24 ? 24 : 10);
  return (
    <span
      className="project-icon-badge"
      style={{
        width: badgeSize,
        height: badgeSize,
        background: fill || 'var(--accent)',
        color: luminance === null ? 'var(--accent-foreground)' : luminance > 0.179 ? '#101010' : '#ffffff',
      }}
      aria-hidden="true"
    >
      <Icon size={size} />
    </span>
  );
}

export function IconPicker({
  value,
  color,
  onChange,
}: {
  value: string;
  color: string;
  onChange: (key: string) => void;
}) {
  return (
    <div className="swatch-row">
      {PROJECT_ICON_KEYS.map((key) => {
        const Icon = PROJECT_ICON_MAP[key];
        const active = (value || 'folder') === key;
        return (
          <button
            key={key}
            type="button"
            className={`icon-choice ${active ? 'active' : ''}`}
            style={active ? { borderColor: color || 'var(--accent)', color: color || 'var(--accent)' } : undefined}
            onClick={() => onChange(key)}
            aria-label={key}
            aria-pressed={active}
          >
            <Icon size={15} />
          </button>
        );
      })}
    </div>
  );
}

export function StatusBadge({ value }: { value: string }) {
  const c = useProduct();
  const dot = STATUS_DOT_COLOR[value] ?? '#64748b';
  return (
    <span className={`pill status-${value}`}>
      <span className="pill-dot" style={{ background: dot }} aria-hidden="true" />
      {c.word(value)}
    </span>
  );
}

export function PriorityBadge({ value }: { value: string }) {
  const c = useProduct();
  const Icon = PRIORITY_ICON[value as keyof typeof PRIORITY_ICON] ?? Circle;
  return (
    <span className={`pill priority-${value}`}>
      <Icon size={11} aria-hidden="true" />
      {c.word(value)}
    </span>
  );
}

export function KindBadge({ value }: { value: string }) {
  const c = useProduct();
  const Icon = KIND_ICON[value as keyof typeof KIND_ICON] ?? Sparkles;
  return (
    <span className="pill">
      <Icon size={11} aria-hidden="true" />
      {c.word(value)}
    </span>
  );
}

export function AvatarChip({ name }: { name: string }) {
  return (
    <span className="avatar-chip" title={name}>
      <span className="avatar-circle" aria-hidden="true">
        {initials(name)}
      </span>
      <span className="avatar-name">{name}</span>
    </span>
  );
}

export function ColorSwatches({
  value,
  onChange,
  label,
}: {
  value: string;
  onChange: (hex: string) => void;
  label?: string;
}) {
  return (
    <div className="swatch-row">
      {ACCENT_PRESETS.map((hex) => (
        <button
          key={hex}
          type="button"
          className={`swatch ${value.toLowerCase() === hex ? 'active' : ''}`}
          style={{ background: hex }}
          onClick={() => onChange(hex)}
          aria-label={`${label ?? 'Color'} ${hex}`}
          aria-pressed={value.toLowerCase() === hex}
        />
      ))}
      <input
        type="color"
        aria-label={label ?? 'Custom color'}
        value={/^#[0-9a-f]{6}$/i.test(value) ? value : '#694185'}
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );
}
