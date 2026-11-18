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

export function MarkIcon(props: IconProps) {
  return (
    <svg {...base(props)}>
      <rect x="5" y="5" width="14" height="14" />
      <circle cx="12" cy="12" r="2.2" fill="currentColor" stroke="none" />
    </svg>
  )
}
