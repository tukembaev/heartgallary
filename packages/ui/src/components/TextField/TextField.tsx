import { useId } from 'react'
import styles from './TextField.module.css'

export type TextFieldProps = {
  label: string
  value: string
  onChange: (value: string) => void
  name?: string
  hint?: string
  error?: string
  placeholder?: string
  type?: 'text' | 'search'
  autoComplete?: string
  disabled?: boolean
  required?: boolean
}

export function TextField({
  label,
  value,
  onChange,
  name,
  hint,
  error,
  placeholder,
  type = 'text',
  autoComplete,
  disabled,
  required,
}: TextFieldProps) {
  const id = useId()
  const hintId = hint ? `${id}-hint` : undefined
  const errorId = error ? `${id}-error` : undefined
  const describedBy = [hintId, errorId].filter((item): item is string => Boolean(item))

  return (
    <div className={styles.root} data-component="text-field">
      <label className={styles.label} htmlFor={id}>
        {label}
      </label>
      <input
        id={id}
        className={error ? `${styles.input} ${styles.invalid}` : styles.input}
        name={name}
        type={type}
        value={value}
        placeholder={placeholder}
        autoComplete={autoComplete}
        disabled={disabled}
        required={required}
        aria-invalid={error ? true : undefined}
        aria-describedby={describedBy.length > 0 ? describedBy.join(' ') : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
      {hint ? (
        <p id={hintId} className={styles.hint}>
          {hint}
        </p>
      ) : null}
      {error ? (
        <p id={errorId} className={styles.error} role="alert">
          {error}
        </p>
      ) : null}
    </div>
  )
}
