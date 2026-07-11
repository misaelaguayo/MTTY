import './style.css'
import init, { Grid } from './wasm/mtty_grid.js'

interface RgbColor {
  r: number
  g: number
  b: number
}

interface CellStyle {
  bold: boolean
  italic: boolean
  faint: boolean
  blink: boolean
  inverse: boolean
  invisible: boolean
  strikethrough: boolean
  overline: boolean
  underline: string
}

interface RenderedCell {
  text: string
  fg: RgbColor
  bg: RgbColor
  style: CellStyle
}

interface RenderedGrid {
  width: number
  height: number
  cells: RenderedCell[]
  cursor: [number, number] | null
}

function toCss({ r, g, b }: RgbColor): string {
  return `rgb(${r}, ${g}, ${b})`
}

function render(grid: RenderedGrid, container: HTMLElement) {
  container.style.setProperty('--cols', String(grid.width))
  container.replaceChildren()

  grid.cells.forEach((cell, i) => {
    const span = document.createElement('span')
    span.className = 'cell'
    span.textContent = cell.text || ' '
    span.style.color = toCss(cell.fg)
    span.style.backgroundColor = toCss(cell.bg)
    if (cell.style.bold) span.style.fontWeight = 'bold'
    if (cell.style.italic) span.style.fontStyle = 'italic'
    if (cell.style.strikethrough) span.style.textDecoration = 'line-through'
    if (cell.style.underline !== 'None') span.style.textDecoration = 'underline'
    if (cell.style.invisible) span.style.visibility = 'hidden'

    const x = i % grid.width
    const y = Math.floor(i / grid.width)
    if (grid.cursor && grid.cursor[0] === x && grid.cursor[1] === y) {
      span.classList.add('cursor')
    }

    container.appendChild(span)
  })
}

async function main() {
  await init()

  const response = await fetch('/initial_render.json')
  const json = await response.text()

  const grid = Grid.fromJson(json)
  const rendered = grid.getGrid() as RenderedGrid

  const container = document.querySelector<HTMLElement>('#terminal')!
  render(rendered, container)
}

main().catch((err) => {
  console.error(err)
  document.querySelector<HTMLElement>('#terminal')!.textContent =
    `Failed to render snapshot: ${err}`
})
