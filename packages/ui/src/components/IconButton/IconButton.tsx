import type { ButtonHTMLAttributes, ReactNode } from 'react'
import control from '../../styles/control.module.css'
import styles from './IconButton.module.css'

export type IconButtonProps = {
  label: string
  children: ReactNode
} & Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  'children' | 'className' | 'aria-label'
>

export function IconButton({
  label,
  children,
  type = 'button',
  ...rest
}: IconButtonProps) {
  return (
    <button
      type={type}
      className={`${control.button} ${styles.root}`}
      aria-label={label}
      {...rest}
    >
      <span className={styles.glyph} aria-hidden="true">
        {children}
      </span>
    </button>
  )
}
