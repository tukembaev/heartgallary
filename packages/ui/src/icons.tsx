import type { SVGProps } from 'react'

type IconProps = SVGProps<SVGSVGElement>

function base(props: IconProps) {
  return {
    width: 20,
    height: 20,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    strokeWidth: 1.6,
    'aria-hidden': true as const,
    focusable: false as const,
    ...props,
  }
}

export function CoinIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <circle cx="12" cy="12" r="7.25" />
      <circle cx="12" cy="12" r="3.25" />
    </svg>
  )
}

export function ShardIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <path d="M12 3.5 19 9.2 15.5 20.5 7 18.2 5 8.5 12 3.5Z" />
      <path d="M12 3.5 10.2 12.2 15.5 20.5" />
    </svg>
  )
}

export function HeartIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <path d="M12 19.2s-6.4-3.9-6.4-8.1A3.5 3.5 0 0 1 12 8.2a3.5 3.5 0 0 1 6.4 2.9c0 4.2-6.4 8.1-6.4 8.1Z" />
    </svg>
  )
}

export function HuntIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <circle cx="12" cy="12" r="6.25" />
      <path d="M12 3.5v3.2M12 17.3v3.2M3.5 12h3.2M17.3 12h3.2" />
    </svg>
  )
}

export function DislikeIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <path d="M6 6.5 18 17.5M18 6.5 6 17.5" />
    </svg>
  )
}

export function SkipIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <path d="M6 7h12M6 12h8M6 17h12" />
    </svg>
  )
}

export function UndoIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <path d="M8 8.5H4.5V5" />
      <path d="M5 9.2A7 7 0 1 1 6.2 16" />
    </svg>
  )
}

export function MarkIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <rect x="5" y="5" width="14" height="14" />
      <circle cx="12" cy="12" r="2.2" fill="currentColor" stroke="none" />
    </svg>
  )
}
