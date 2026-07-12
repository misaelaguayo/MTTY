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

function applyCellStyle(span: HTMLSpanElement, cell: RenderedCell, isCursor: boolean) {
  span.textContent = cell.text || ' '
  span.style.color = toCss(cell.fg)
  span.style.backgroundColor = toCss(cell.bg)
  span.style.fontWeight = cell.style.bold ? 'bold' : ''
  span.style.fontStyle = cell.style.italic ? 'italic' : ''
  span.style.textDecoration = cell.style.strikethrough
    ? 'line-through'
    : cell.style.underline !== 'None'
      ? 'underline'
      : ''
  span.style.visibility = cell.style.invisible ? 'hidden' : ''
  span.classList.toggle('cursor', isCursor)
}

/// Keeps the live DOM in sync with a `Grid` without rebuilding it from
/// scratch on every update — only cells in changed rows get touched.
class TerminalView {
  private container: HTMLElement
  private cellEls: HTMLSpanElement[] = []

  constructor(container: HTMLElement) {
    this.container = container
  }

  fullRender(grid: RenderedGrid) {
    this.container.style.setProperty('--cols', String(grid.width))
    this.container.replaceChildren()
    this.cellEls = grid.cells.map((cell, i) => {
      const span = document.createElement('span')
      span.className = 'cell'
      const x = i % grid.width
      const y = Math.floor(i / grid.width)
      applyCellStyle(span, cell, isSameCell(grid.cursor, x, y))
      this.container.appendChild(span)
      return span
    })
  }

  patchRows(grid: RenderedGrid, dirtyRows: Uint16Array) {
    for (const y of dirtyRows) {
      for (let x = 0; x < grid.width; x++) {
        const i = y * grid.width + x
        const span = this.cellEls[i]
        const cell = grid.cells[i]
        if (span && cell) {
          applyCellStyle(span, cell, isSameCell(grid.cursor, x, y))
        }
      }
    }
  }

  needsFullRender(grid: RenderedGrid): boolean {
    return this.cellEls.length !== grid.width * grid.height
  }
}

function isSameCell(cursor: [number, number] | null, x: number, y: number): boolean {
  return cursor !== null && cursor[0] === x && cursor[1] === y
}

/// Measures one character cell's pixel size using a hidden probe, then
/// derives how many columns/rows fit in the viewport.
function measureTerminalSize(container: HTMLElement): { cols: number; rows: number } {
  const probe = document.createElement('span')
  probe.className = 'cell'
  probe.textContent = 'M'
  probe.style.visibility = 'hidden'
  probe.style.position = 'absolute'
  container.appendChild(probe)
  const rect = probe.getBoundingClientRect()
  container.removeChild(probe)

  const cellWidth = rect.width || 9
  const cellHeight = rect.height || 17

  const bodyStyle = getComputedStyle(document.body)
  const paddingX = parseFloat(bodyStyle.paddingLeft) + parseFloat(bodyStyle.paddingRight)
  const paddingY = parseFloat(bodyStyle.paddingTop) + parseFloat(bodyStyle.paddingBottom)

  const cols = Math.max(1, Math.floor((window.innerWidth - paddingX) / cellWidth))
  const rows = Math.max(1, Math.floor((window.innerHeight - paddingY) / cellHeight))

  return { cols, rows }
}

/// Translates a keydown event into the raw bytes a real terminal would send
/// to the PTY. Arrow keys always use normal-mode sequences (DECCKM/
/// application-cursor mode isn't tracked client-side yet).
function keyEventToBytes(event: KeyboardEvent): Uint8Array | null {
  if (event.metaKey) return null // let browser shortcuts (Cmd+...) through

  if (event.ctrlKey && event.key.length === 1) {
    const code = event.key.toUpperCase().charCodeAt(0)
    if (code >= 65 && code <= 90) {
      return new Uint8Array([code - 64])
    }
  }

  switch (event.key) {
    case 'Enter':
      return new Uint8Array([13])
    case 'Backspace':
      return new Uint8Array([127])
    case 'Tab':
      return new Uint8Array([9])
    case 'Escape':
      return new Uint8Array([27])
    case 'ArrowUp':
      return new Uint8Array([27, 91, 65])
    case 'ArrowDown':
      return new Uint8Array([27, 91, 66])
    case 'ArrowRight':
      return new Uint8Array([27, 91, 67])
    case 'ArrowLeft':
      return new Uint8Array([27, 91, 68])
  }

  if (event.key.length === 1) {
    return new TextEncoder().encode(event.key)
  }

  return null
}

async function main() {
  await init()

  const container = document.querySelector<HTMLElement>('#terminal')!
  const view = new TerminalView(container)
  const grid = new Grid()

  const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:'
  const ws = new WebSocket(`${protocol}//${location.host}/ws`)
  ws.binaryType = 'arraybuffer'

  function sendResize() {
    if (ws.readyState !== WebSocket.OPEN) return
    const { cols, rows } = measureTerminalSize(container)
    ws.send(JSON.stringify({ cols, rows }))
  }

  let resizeTimer: number | undefined
  window.addEventListener('resize', () => {
    window.clearTimeout(resizeTimer)
    resizeTimer = window.setTimeout(sendResize, 150)
  })

  ws.addEventListener('open', sendResize)

  ws.addEventListener('message', (event) => {
    if (typeof event.data !== 'string') return

    const wasFull = grid.applyJson(event.data)
    const dirtyRows = grid.takeDirtyRows()
    const rendered = grid.getGrid() as RenderedGrid

    if (wasFull || view.needsFullRender(rendered)) {
      view.fullRender(rendered)
    } else {
      view.patchRows(rendered, dirtyRows)
    }
  })

  ws.addEventListener('error', (event) => {
    console.error('WebSocket error', event)
  })

  window.addEventListener('keydown', (event) => {
    const bytes = keyEventToBytes(event)
    if (!bytes) return
    event.preventDefault()
    if (ws.readyState === WebSocket.OPEN) {
      ws.send(bytes.buffer as ArrayBuffer)
    }
  })
}

main().catch((err) => {
  console.error(err)
  document.querySelector<HTMLElement>('#terminal')!.textContent = `Failed to connect: ${err}`
})
