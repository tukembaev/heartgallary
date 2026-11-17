import { HoverCard, StarRating } from '@heartgallery/ui'
import type { ReactNode } from 'react'
import type { PathMapTheme, PathNodeKind, PathNodeSummary } from '../api/types'
import styles from './Home.module.css'

const VIEW = { width: 360, height: 520 }

const LAYOUTS: Record<PathMapTheme, { d?: string; points: [number, number][] }> = {
  curve: {
    points: [
      [180, 48],
      [246, 118],
      [114, 186],
      [232, 258],
      [112, 332],
      [230, 404],
      [180, 478],
    ],
  },
  drift: {
    points: [
      [64, 64],
      [196, 92],
      [286, 168],
      [168, 246],
      [72, 328],
      [176, 404],
      [286, 492],
    ],
  },
  grid: {
    d: 'M64 64 H 292 V 248 H 64 V 432',
    points: [
      [64, 64],
      [178, 64],
      [292, 64],
      [292, 248],
      [178, 248],
      [64, 248],
      [64, 432],
    ],
  },
}

function through(points: [number, number][]): string {
  if (points.length === 0) return ''
  const fmt = (value: number) => String(Math.round(value * 10) / 10)
  let path = `M${fmt(points[0][0])} ${fmt(points[0][1])}`
  for (let index = 0; index < points.length - 1; index += 1) {
    const previous = points[Math.max(0, index - 1)]
    const start = points[index]
    const end = points[index + 1]
    const next = points[Math.min(points.length - 1, index + 2)]
    const c1x = start[0] + (end[0] - previous[0]) / 6
    const c1y = start[1] + (end[1] - previous[1]) / 6
    const c2x = end[0] - (next[0] - start[0]) / 6
    const c2y = end[1] - (next[1] - start[1]) / 6
    path += ` C ${fmt(c1x)} ${fmt(c1y)}, ${fmt(c2x)} ${fmt(c2y)}, ${fmt(end[0])} ${fmt(end[1])}`
  }
  return path
}

function Mark({ kind }: { kind: PathNodeKind }) {
  if (kind === 'exam') {
    return (
      <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">
        <path fill="currentColor" d="M12 2.5 14.7 8l6 .6-4.6 4 1.4 5.9L12 15.8 6.5 18.5 7.9 12.6 3.3 8.6 9.3 8 12 2.5Z" />
      </svg>
    )
  }
  if (kind === 'practice') {
    return (
      <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
        <path fill="currentColor" d="M4 5h7v7H4V5Zm9 0h7v7h-7V5ZM4 14h7v5H4v-5Zm9 2h7v3h-7v-3Z" />
      </svg>
    )
  }
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      <path fill="currentColor" d="M6 3.5h9.2L19 7.2V20.5H6V3.5Zm8 1.2V8h3.2L14 4.7ZM8 11h8v1.4H8V11Zm0 3h8v1.4H8V14Z" />
    </svg>
  )
}

export function PathMap({
  theme,
  nodes,
  labelFor,
  hoverFor,
  emptyLabel,
  starsLabel,
  onOpen,
}: {
  theme: PathMapTheme
  nodes: PathNodeSummary[]
  labelFor: (node: PathNodeSummary) => string
  hoverFor: (node: PathNodeSummary) => ReactNode
  emptyLabel: string
  starsLabel: (node: PathNodeSummary) => string
  onOpen: (id: string) => void
}) {
  if (nodes.length === 0) {
    return <p className={styles.meta}>{emptyLabel}</p>
  }
  const layout = LAYOUTS[theme] ?? LAYOUTS.curve
  const points = layout.points
  const current = nodes.find((node) => node.status === 'open')?.id ?? null

  function moveFocus(currentButton: HTMLButtonElement, direction: 1 | -1) {
    const buttons = Array.from(currentButton.closest('ol')?.querySelectorAll<HTMLButtonElement>('[data-node]') ?? [])
    const index = buttons.indexOf(currentButton)
    const next = buttons[index + direction]
    next?.focus()
  }

  return (
    <div className={styles.map}>
      <div className={styles.mapStage}>
        <svg
          className={styles.mapSvg}
          viewBox={`0 0 ${VIEW.width} ${VIEW.height}`}
          preserveAspectRatio="xMidYMid meet"
          aria-hidden="true"
        >
          <path className={styles.trail} d={layout.d ?? through(points)} />
        </svg>
        <ol className={styles.nodes}>
          {nodes.map((node, index) => {
            const point = points[index] ?? points[points.length - 1] ?? [180, 48]
            return (
              <li
                key={node.id}
                className={styles.node}
                style={{ left: `${(point[0] / VIEW.width) * 100}%`, top: `${(point[1] / VIEW.height) * 100}%` }}
              >
                <HoverCard title={node.title} content={hoverFor(node)}>
                  <button
                    type="button"
                    className={styles.marker}
                    data-node="true"
                    data-status={node.status}
                    data-kind={node.kind}
                    data-current={node.id === current ? 'true' : 'false'}
                    aria-label={labelFor(node)}
                    onClick={() => onOpen(node.id)}
                    onKeyDown={(event) => {
                      if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
                        event.preventDefault()
                        moveFocus(event.currentTarget, 1)
                      }
                      if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
                        event.preventDefault()
                        moveFocus(event.currentTarget, -1)
                      }
                    }}
                  >
                    <Mark kind={node.kind} />
                  </button>
                </HoverCard>
                <span className={styles.nodeTitle}>{node.title}</span>
                {node.bestStars > 0 ? <StarRating value={node.bestStars} label={starsLabel(node)} /> : null}
              </li>
            )
          })}
        </ol>
      </div>
    </div>
  )
}
