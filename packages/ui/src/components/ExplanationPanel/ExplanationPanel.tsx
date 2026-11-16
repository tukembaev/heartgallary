import { Button } from '../Button/Button'
import styles from './ExplanationPanel.module.css'

export type ExplanationPanelProps = {
  title: string
  body: string
  linkLabel: string
  onLink: () => void
}

export function ExplanationPanel({ title, body, linkLabel, onLink }: ExplanationPanelProps) {
  return (
    <section className={styles.panel} data-component="explanation-panel">
      <h2 className={styles.title}>{title}</h2>
      <p className={styles.body}>{body}</p>
      <Button variant="quiet" onClick={onLink}>
        {linkLabel}
      </Button>
    </section>
  )
}
