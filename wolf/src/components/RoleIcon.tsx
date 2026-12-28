interface RoleIconProps {
  role: string;
  size?: number;
}

/**
 * Íconos SVG geométricos minimalistas de cada línea de League of Legends.
 * Sin dependencias ni assets externos.
 */
export function RoleIcon({ role, size = 20 }: RoleIconProps) {
  const code = (role || 'UNSELECTED').toUpperCase();

  switch (code) {
    case 'TOP':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M4 4h14l-3 3H7v8l-3 3V4z" fill="currentColor" />
          <path d="M20 7v13H7l3-3h7v-7l3-3z" fill="currentColor" fillOpacity="0.28" />
          <rect x="10" y="10" width="4" height="4" fill="currentColor" fillOpacity="0.55" />
        </svg>
      );
    case 'JUNGLE':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path
            d="M12 3c1.6 3.5 2.4 6.6 2.1 9.8C16.2 10.6 18 8.3 19.3 5.5c.3 3.9-.8 7.5-3.3 10.7L14 19l-2 2-2-2-2-2.8C5.5 13 4.4 9.4 4.7 5.5 6 8.3 7.8 10.6 9.9 12.8 9.6 9.6 10.4 6.5 12 3z"
            fill="currentColor"
          />
        </svg>
      );
    case 'MIDDLE':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M4 4h9l-3 3H7v3l-3 3V4z" fill="currentColor" fillOpacity="0.28" />
          <path d="M20 20h-9l3-3h3v-3l3-3v9z" fill="currentColor" fillOpacity="0.28" />
          <path d="M5 17L17 5l2 2L7 19l-2-2z" fill="currentColor" />
        </svg>
      );
    case 'BOTTOM':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M20 20H6l3-3h8V9l3-3v14z" fill="currentColor" />
          <path d="M4 17V4h13l-3 3H7v7l-3 3z" fill="currentColor" fillOpacity="0.28" />
          <rect x="10" y="10" width="4" height="4" fill="currentColor" fillOpacity="0.55" />
        </svg>
      );
    case 'UTILITY':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path
            d="M12 4l2.2 4.3L20 7.2l-3.4 4.2 1.9 2.6-4.1-.4L12 20l-2.4-6.4-4.1.4 1.9-2.6L4 7.2l5.8 1.1L12 4z"
            fill="currentColor"
          />
        </svg>
      );
    case 'FILL':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M12 4l8 8-8 8-8-8 8-8z" stroke="currentColor" strokeWidth="2.2" />
          <circle cx="12" cy="12" r="2.6" fill="currentColor" />
        </svg>
      );
    default:
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <circle cx="12" cy="12" r="6" stroke="currentColor" strokeWidth="1.8" strokeOpacity="0.45" />
        </svg>
      );
  }
}
