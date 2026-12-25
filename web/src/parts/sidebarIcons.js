// Sidebar-only icons, registered with Icon when the sidebar chunk loads (16 px grid, 1.5 px stroke, square caps).
import { extraIcons } from '../ui/Icon.svelte'

Object.assign(extraIcons, {
  // the ticket views (DESIGN 4.5, 7.1 D3)
  board: ['M2.5 3 H4.5 V13 H2.5 Z', 'M7 3 H9 V9 H7 Z', 'M11.5 3 H13.5 V11 H11.5 Z'],
  backlog: ['M2.5 3.5 H13.5', 'M2.5 8 H13.5', 'M2.5 12.5 H13.5'],
  table: ['M2.5 3 H13.5 V13 H2.5 Z', 'M2.5 6.5 H13.5', 'M2.5 10 H13.5', 'M7 6.5 V13'],
  epics: ['M8 2 L14 5 L8 8 L2 5 Z', 'M2 8 L8 11 L14 8', 'M2 11 L8 14 L14 11'],
  chart: ['M3.5 13.5 V10', 'M8 13.5 V7', 'M12.5 13.5 V3'],
  // the space bar's button (DESIGN 7.1 P1)
  sidebar: ['M2.5 3 H13.5 V13 H2.5 Z', 'M6.5 3 V13'],
  sliders: ['M2.5 4.5 H13.5', 'M2.5 11.5 H13.5', 'M6 3 V6', 'M10 10 V13'],
})
