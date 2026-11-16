export function studyPlate(color: string, mark: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="800" height="1000" viewBox="0 0 800 1000">
    <rect width="800" height="1000" fill="${color}"/>
    <rect x="48" y="48" width="704" height="904" fill="none" stroke="#1c1915" stroke-width="8"/>
    <rect x="72" y="72" width="656" height="856" fill="none" stroke="#1c1915" stroke-width="2"/>
    <text x="400" y="540" text-anchor="middle" font-family="Georgia, serif" font-size="84" fill="#1c1915">${mark}</text>
  </svg>`
  return `data:image/svg+xml;charset=UTF-8,${encodeURIComponent(svg)}`
}
