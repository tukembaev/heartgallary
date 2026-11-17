import type { CSSProperties } from 'react'

import type { PathSummary } from '../api/types'
import { genreFace } from '../lib/genreFaces'
import styles from './Home.module.css'

export function StyleRail({
  paths,
  selected,
  label,
  sectionsLabel,
  xpLabel,
  onSelect,
}: {
  paths: PathSummary[]
  selected: string
  label: string
  sectionsLabel: (done: number, total: number) => string
  xpLabel: string
  onSelect: (slug: string) => void
}) {
  return (
    <nav className={styles.styles} aria-label={label}>
      <p className={styles.railTitle}>{label}</p>
      <ul className={styles.styleList}>
        {paths.map((path) => {
          const max = Math.max(path.xpMax, 1)
          const width = Math.max(0, Math.min(100, Math.round((path.xp / max) * 100)))
          const face = genreFace(path.slug, path.title)
          const tone = {
            '--path-hi': face.hi,
            '--path-mid': face.mid,
            '--path-ink': face.ink,
          } as CSSProperties
          return (
            <li key={path.slug}>
              <button
                type="button"
                className={styles.style}
                style={tone}
                aria-current={path.slug === selected ? 'true' : undefined}
                onClick={() => onSelect(path.slug)}
              >
                <strong>{path.title}</strong>
                {path.blurb ? <span className={styles.blurb}>{path.blurb}</span> : null}
                <span>{sectionsLabel(path.sectionsDone, path.sectionsTotal)}</span>
                <span
                  className={styles.meter}
                  role="meter"
                  aria-label={xpLabel}
                  aria-valuemin={0}
                  aria-valuemax={max}
                  aria-valuenow={Math.max(0, path.xp)}
                >
                  <span style={{ width: `${width}%` }} />
                </span>
              </button>
            </li>
          )
        })}
      </ul>
    </nav>
  )
}
