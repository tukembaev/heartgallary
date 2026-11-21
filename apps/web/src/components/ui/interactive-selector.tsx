import { useEffect, useState, type ReactNode } from 'react'

import styles from './interactive-selector.module.css'

export type SelectorOption = {
  key: string
  title: string
  description: string
  detail: string
  image: string | null
  wash: string
  icon: ReactNode
}

type InteractiveSelectorProps = {
  options: SelectorOption[]
  activeIndex: number
  onChange: (index: number) => void
  emptyTitle: string
  emptyLead: string
  groupLabel: string
  children?: ReactNode
}

export function InteractiveSelector({
  options,
  activeIndex,
  onChange,
  emptyTitle,
  emptyLead,
  groupLabel,
  children,
}: InteractiveSelectorProps) {
  const [shown, setShown] = useState<number[]>([])
  const signature = options.map((option) => option.key).join('|')
  const active = options[activeIndex] ?? null

  useEffect(() => {
    setShown([])
    const timers = options.map((_, index) =>
      window.setTimeout(() => {
        setShown((current) => (current.includes(index) ? current : [...current, index]))
      }, 180 * index),
    )
    return () => {
      timers.forEach((timer) => window.clearTimeout(timer))
    }
    // signature already tracks the option list; options is current in this render
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signature])

  function move(step: number) {
    if (options.length === 0) return
    const next = (activeIndex + step + options.length) % options.length
    onChange(next)
  }

  return (
    <div className={styles.root}>
      <header className={styles.header} key={active?.key ?? 'empty'}>
        <h1>{active?.title ?? emptyTitle}</h1>
        <p>{active?.description ?? emptyLead}</p>
      </header>

      <div
        className={styles.options}
        role="radiogroup"
        aria-label={groupLabel}
        onKeyDown={(event) => {
          if (event.key === 'ArrowRight') {
            event.preventDefault()
            move(1)
          }
          if (event.key === 'ArrowLeft') {
            event.preventDefault()
            move(-1)
          }
        }}
      >
        {options.map((option, index) => {
          const selected = index === activeIndex
          return (
            <button
              key={option.key}
              type="button"
              role="radio"
              aria-checked={selected}
              className={[
                styles.option,
                selected ? styles.optionActive : '',
                shown.includes(index) ? styles.optionShown : '',
              ]
                .filter(Boolean)
                .join(' ')}
              style={{
                backgroundColor: option.wash,
                backgroundImage: option.image ? `url('${option.image.replace(/'/g, '')}')` : undefined,
              }}
              onClick={() => onChange(index)}
            >
              <span className={styles.scrim} aria-hidden />
              <span className={styles.label}>
                <span className={styles.icon}>{option.icon}</span>
                <span className={styles.copy}>
                  <span className={styles.main}>{option.title}</span>
                  <span className={styles.sub}>{option.detail}</span>
                </span>
              </span>
            </button>
          )
        })}
      </div>

      {children}
    </div>
  )
}
