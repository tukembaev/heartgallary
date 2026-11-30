import type { ReactNode } from 'react'

import { cn } from '@/lib/utils'

import styles from './3d-folder.module.css'

interface AnimatedFolderProps {
  title: string
  className?: string
  countLabel?: string
  mark: ReactNode
  onOpen?: () => void
  still?: boolean
}

export function AnimatedFolder({ title, className, countLabel, mark, onOpen, still = false }: AnimatedFolderProps) {
  const label = [title, countLabel].filter(Boolean).join(', ')
  const body = (
    <>
      <span className={styles.deck} aria-hidden="true" />
      <span className={styles.wrap}>
        <span className={styles.cover}>{mark}</span>
        <span className={styles.face}>
          <span className={styles.title}>{title}</span>
          {countLabel ? <span className={styles.count}>{countLabel}</span> : null}
        </span>
        <span className={styles.sheen} aria-hidden="true" />
      </span>
    </>
  )

  if (still) {
    return (
      <div className={cn(styles.pack, styles.still, className)} aria-hidden="true">
        {body}
      </div>
    )
  }

  return (
    <button type="button" className={cn(styles.pack, className)} aria-label={label} onClick={onOpen}>
      {body}
    </button>
  )
}
