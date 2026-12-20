// Sidebar-only icons, registered with Icon when the sidebar chunk loads (16 px grid, 1.5 px stroke, square caps).
import { extraIcons } from '../ui/Icon.svelte'

Object.assign(extraIcons, {
  list: ['M2.5 3.5 H13.5', 'M2.5 8 H13.5', 'M2.5 12.5 H13.5'],
  sliders: ['M2.5 4.5 H13.5', 'M2.5 11.5 H13.5', 'M6 3 V6', 'M10 10 V13'],
})
