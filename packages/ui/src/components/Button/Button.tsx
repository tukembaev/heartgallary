import type { ButtonHTMLAttributes, ReactNode } from 'react'
import control from '../../styles/control.module.css'
import styles from './Button.module.css'

export type ButtonVariant = 'primary' | 'quiet' | 'oxide' | 'gold'

export type ButtonProps = {
  variant?: ButtonVariant
  children: ReactNode
} & Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children' | 'className'>

export function Button({
  variant = 'primary',
  children,
  type = 'button',
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      className={`${control.button} ${styles.root} ${styles[variant]}`}
      {...rest}
    >
      {children}
    </button>
  )
}
