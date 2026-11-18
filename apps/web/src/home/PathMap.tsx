import { HoverCard, StarRating } from '@heartgallery/ui'
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'

import type { PathNodeKind, PathNodeSummary, PathReward, PathSection } from '../api/types'
import { initials, portraitFor } from '../lib/portrait'
import { buildUnits, type RoadAuthor, type RoadUnit } from './authors'
import { SectionOverview } from './SectionOverview'
import styles from './Home.module.css'

const WIDTH = 340
const ROW = 132

const SHIFTS = [52, -64, 58, -48, 36]

function curve(points: [number, number][]): string {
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

function rowsFor(count: number): { kind: 'node' | 'author' | 'chest'; index: number; shift: number }[] {
  const rows: { kind: 'node' | 'author' | 'chest'; index: number; shift: number }[] = []
  const after = count <= 1 ? Math.max(0, count - 1) : Math.ceil(count / 2) - 1
  for (let index = 0; index < count; index += 1) {
    rows.push({ kind: 'node', index, shift: SHIFTS[index % SHIFTS.length] ?? 0 })
    if (index === after) rows.push({ kind: 'author', index: -1, shift: 0 })
  }
  if (count === 0) rows.push({ kind: 'author', index: -1, shift: 0 })
  rows.push({ kind: 'chest', index: -1, shift: 0 })
  return rows
}

function Mark({ kind }: { kind: PathNodeKind }) {
  if (kind === 'exam') {
    return (
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
        <path fill="currentColor" d="M12 2.5 14.7 8l6 .6-4.6 4 1.4 5.9L12 15.8 6.5 18.5 7.9 12.6 3.3 8.6 9.3 8 12 2.5Z" />
      </svg>
    )
  }
  if (kind === 'practice') {
    return (
      <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
        <path fill="currentColor" d="M4 5h7v7H4V5Zm9 0h7v7h-7V5ZM4 14h7v5H4v-5Zm9 2h7v3h-7v-3Z" />
      </svg>
    )
  }
  return (
    <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
      <path fill="currentColor" d="M7 3.2h7.4L18.2 7v13.2H7V3.2Zm6.2 1.4V7.6h3.1L13.2 4.6ZM9 11.2h6.2V12.6H9v-1.4Zm0 3h6.2v1.4H9v-1.4Z" />
    </svg>
  )
}

function ChestIcon() {
  return (
    <svg viewBox="0 0 24 24" width="26" height="26" aria-hidden="true">
      <path
        fill="currentColor"
        d="M4.2 8.2 6 4.8h12l1.8 3.4v2.1H4.2V8.2Zm0 3.4h15.6V19a1.4 1.4 0 0 1-1.4 1.4H5.6A1.4 1.4 0 0 1 4.2 19v-7.4Zm6.2 1.6h3.2v2.3h-3.2v-2.3Z"
      />
    </svg>
  )
}

function AuthorMedal({ author, sectionTitle }: { author: RoadAuthor | null; sectionTitle: string }) {
  const name = author?.name ?? sectionTitle
  const [src, setSrc] = useState(author?.portrait ?? '')
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    setFailed(false)
    setSrc(author?.portrait ?? '')
    if (!author) return
    let live = true
    void portraitFor(author.qid).then((url) => {
      if (live && url) setSrc(url)
    })
    return () => {
      live = false
    }
  }, [author])
  return (
    <div className={styles.medalWrap}>
      <span className={styles.medal}>
        {src && !failed ? (
          <img src={src} alt="" onError={() => setFailed(true)} />
        ) : (
          <span className={styles.medalLetters}>{initials(name) || '·'}</span>
        )}
      </span>
      <span className={styles.medalName}>{name}</span>
      {author ? <span className={styles.medalYears}>{author.years}</span> : null}
    </div>
  )
}

export function PathMap({
  sections,
  rewards,
  pathTitle,
  pathBlurb,
  labelFor,
  kickerFor,
  hoverFor,
  emptyLabel,
  starsLabel,
  startLabel,
  unitKicker,
  chestLabel,
  onOpen,
  onClaimChest,
}: {
  sections: PathSection[]
  rewards: PathReward[]
  pathTitle: string
  pathBlurb: string
  labelFor: (node: PathNodeSummary) => string
  kickerFor: (node: PathNodeSummary) => string
  hoverFor: (node: PathNodeSummary) => ReactNode
  emptyLabel: string
  starsLabel: (node: PathNodeSummary) => string
  startLabel: string
  unitKicker: (position: number) => string
  chestLabel: (reward: PathReward | null) => string
  onOpen: (id: string) => void
  onClaimChest: (id: string) => void
}) {
  const { t } = useTranslation('paths')
  const units = useMemo(() => buildUnits(sections, rewards), [sections, rewards])
  const scroller = useRef<HTMLDivElement>(null)
  const [active, setActive] = useState(0)
  const [brief, setBrief] = useState<{ position: number; author: RoadAuthor | null } | null>(null)

  useEffect(() => {
    const openAt = units.findIndex((unit) => unit.nodes.some((node) => node.status === 'open'))
    setActive(openAt >= 0 ? openAt : 0)
  }, [units])

  useEffect(() => {
    const root = scroller.current
    if (!root) return
    const blocks = [...root.querySelectorAll<HTMLElement>('[data-unit]')]
    if (blocks.length === 0) return
    const observer = new IntersectionObserver(
      (entries) => {
        const visible = entries
          .filter((entry) => entry.isIntersecting)
          .sort((left, right) => right.intersectionRatio - left.intersectionRatio)[0]
        const index = Number((visible?.target as HTMLElement | undefined)?.dataset.unit)
        if (Number.isFinite(index)) setActive(index)
      },
      { root, threshold: [0.35, 0.6] },
    )
    for (const block of blocks) observer.observe(block)
    return () => observer.disconnect()
  }, [units])

  if (units.length === 0) return <p className={styles.meta}>{emptyLabel}</p>

  const current = units[active] ?? units[0]
  if (!current) return <p className={styles.meta}>{emptyLabel}</p>
  const bannerTitle = current.author?.name ?? current.title

  function moveFocus(currentButton: HTMLButtonElement, direction: 1 | -1) {
    const buttons = Array.from(currentButton.closest('[data-roadmap]')?.querySelectorAll<HTMLButtonElement>('[data-node]') ?? [])
    const index = buttons.indexOf(currentButton)
    buttons[index + direction]?.focus()
  }

  return (
    <div className={styles.roadmap} ref={scroller} data-roadmap="true">
      <div className={styles.bannerBar}>
        <div className={styles.banner}>
          <div className={styles.bannerCopy}>
            <p className={styles.bannerKicker}>
              {pathTitle}
              {current ? ` · ${unitKicker(current.sectionPosition)}` : ''}
            </p>
            <h2>{bannerTitle}</h2>
            {current.author && current.title ? <p className={styles.bannerSub}>{current.title}</p> : null}
          </div>
          <button
            type="button"
            className={styles.bannerMark}
            aria-label={t('sectionOpen')}
            onClick={() => setBrief({ position: current.sectionPosition, author: current.author })}
          >
            !
          </button>
        </div>
      </div>
      {units.map((unit, unitIndex) => (
        <Unit
          key={unit.id}
          unit={unit}
          index={unitIndex}
          labelFor={labelFor}
          kickerFor={kickerFor}
          hoverFor={hoverFor}
          starsLabel={starsLabel}
          startLabel={startLabel}
          chestLabel={chestLabel}
          divider={unit.title}
          showDivider={unitIndex > 0}
          onOpen={onOpen}
          onClaimChest={onClaimChest}
          onKey={(button, direction) => moveFocus(button, direction)}
        />
      ))}
      {brief ? (
        <SectionOverview
          open
          sections={sections}
          rewards={rewards}
          position={brief.position}
          pathTitle={pathTitle}
          pathBlurb={pathBlurb}
          author={brief.author}
          onClose={() => setBrief(null)}
        />
      ) : null}
    </div>
  )
}

function Unit({
  unit,
  index,
  labelFor,
  kickerFor,
  hoverFor,
  starsLabel,
  startLabel,
  chestLabel,
  divider,
  showDivider,
  onOpen,
  onClaimChest,
  onKey,
}: {
  unit: RoadUnit
  index: number
  labelFor: (node: PathNodeSummary) => string
  kickerFor: (node: PathNodeSummary) => string
  hoverFor: (node: PathNodeSummary) => ReactNode
  starsLabel: (node: PathNodeSummary) => string
  startLabel: string
  chestLabel: (reward: PathReward | null) => string
  divider: string
  showDivider: boolean
  onOpen: (id: string) => void
  onClaimChest: (id: string) => void
  onKey: (button: HTMLButtonElement, direction: 1 | -1) => void
}) {
  const rows = rowsFor(unit.nodes.length)
  const height = rows.length * ROW + 28
  const points: [number, number][] = rows.map((row, rowIndex) => [
    WIDTH / 2 + row.shift,
    68 + rowIndex * ROW,
  ])
  const reward = unit.reward
  const chestReady = Boolean(reward?.reached && !reward.claimed)
  const chestState = reward?.claimed ? 'credited' : reward?.reached ? 'open' : 'locked'

  return (
    <section className={styles.unit} data-unit={index}>
      {showDivider ? (
        <div className={styles.divider}>
          <span>{divider}</span>
        </div>
      ) : null}
      <div className={styles.unitBody} style={{ height }}>
        <svg className={styles.spine} viewBox={`0 0 ${WIDTH} ${height}`} preserveAspectRatio="xMidYMin meet" aria-hidden="true">
          <path className={styles.trail} d={curve(points)} />
        </svg>
        {rows.map((row, rowIndex) => {
          const left = `${((WIDTH / 2 + row.shift) / WIDTH) * 100}%`
          const top = `${((68 + rowIndex * ROW) / height) * 100}%`
          if (row.kind === 'author') {
            return (
              <div key="author" className={styles.stop} style={{ left, top }}>
                <AuthorMedal author={unit.author} sectionTitle={unit.title} />
              </div>
            )
          }
          if (row.kind === 'chest') {
            return (
              <div key="chest" className={styles.stop} style={{ left, top }}>
                <button
                  type="button"
                  className={styles.chest}
                  data-node="true"
                  data-status={chestState}
                  aria-label={chestLabel(reward)}
                  onClick={() => {
                    if (!reward || !chestReady) return
                    onClaimChest(reward.id)
                  }}
                  onKeyDown={(event) => {
                    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
                      event.preventDefault()
                      onKey(event.currentTarget, 1)
                    }
                    if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
                      event.preventDefault()
                      onKey(event.currentTarget, -1)
                    }
                  }}
                >
                  <ChestIcon />
                </button>
                <span className={styles.stopTitle}>{chestLabel(reward)}</span>
              </div>
            )
          }
          const node = unit.nodes[row.index]
          if (!node) return null
          const current = node.status === 'open'
          return (
            <div key={node.id} className={styles.stop} style={{ left, top }}>
              <HoverCard title={node.title} kicker={kickerFor(node)} content={hoverFor(node)} placement="side" size="wide">
                <button
                  type="button"
                  className={styles.stopButton}
                  data-node="true"
                  data-status={node.status}
                  data-kind={node.kind}
                  data-current={current ? 'true' : 'false'}
                  aria-label={labelFor(node)}
                  onClick={() => onOpen(node.id)}
                  onKeyDown={(event) => {
                    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
                      event.preventDefault()
                      onKey(event.currentTarget, 1)
                    }
                    if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
                      event.preventDefault()
                      onKey(event.currentTarget, -1)
                    }
                  }}
                >
                  {current ? <span className={styles.startPill}>{startLabel}</span> : null}
                  <Mark kind={node.kind} />
                </button>
              </HoverCard>
              <span className={styles.stopTitle}>{node.title}</span>
              {node.bestStars > 0 ? <StarRating value={node.bestStars} label={starsLabel(node)} /> : null}
            </div>
          )
        })}
      </div>
    </section>
  )
}
