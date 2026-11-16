import { useRef, type KeyboardEvent } from 'react'
import control from '../../styles/control.module.css'
import styles from './TabBar.module.css'

export type TabItem = {
  id: string
  label: string
}

export type TabBarProps = {
  tabs: readonly [TabItem, TabItem, TabItem, TabItem, TabItem]
  value: string
  onChange: (id: string) => void
  label: string
}

export function TabBar({ tabs, value, onChange, label }: TabBarProps) {
  const buttons = useRef<Array<HTMLButtonElement | null>>([])
  const selectedIndex = tabs.findIndex((tab) => tab.id === value)
  const current = selectedIndex >= 0 ? selectedIndex : 0

  function move(next: number) {
    const tab = tabs[next]
    if (!tab) return
    onChange(tab.id)
    buttons.current[next]?.focus()
  }

  function onKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    if (event.key === 'ArrowRight') {
      event.preventDefault()
      move((index + 1) % tabs.length)
    } else if (event.key === 'ArrowLeft') {
      event.preventDefault()
      move((index - 1 + tabs.length) % tabs.length)
    } else if (event.key === 'Home') {
      event.preventDefault()
      move(0)
    } else if (event.key === 'End') {
      event.preventDefault()
      move(tabs.length - 1)
    }
  }

  return (
    <nav className={styles.root} aria-label={label} data-component="tab-bar">
      {tabs.map((tab, index) => {
        const selected = tab.id === value
        return (
          <button
            key={tab.id}
            ref={(node) => {
              buttons.current[index] = node
            }}
            type="button"
            className={`${control.button} ${styles.tab}`}
            aria-current={selected ? 'page' : undefined}
            tabIndex={index === current ? 0 : -1}
            onClick={() => onChange(tab.id)}
            onKeyDown={(event) => onKeyDown(event, index)}
          >
            {tab.label}
          </button>
        )
      })}
    </nav>
  )
}
