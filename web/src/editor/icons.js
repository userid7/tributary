// Toolbar icons, registered with Icon when the editor chunk loads (same 16 px grid and stroke).
import { extraIcons } from '../ui/Icon.svelte'

Object.assign(extraIcons, {
  bold: [
    'M4.5 2.5 H8.5 A2.5 2.5 0 0 1 8.5 7.5 H4.5 Z',
    'M4.5 7.5 H9.5 A2.75 2.75 0 0 1 9.5 13 H4.5 Z',
  ],
  italic: [
    'M6.5 2.5 H11.5',
    'M4.5 13.5 H9.5',
    'M9.5 2.5 L6.5 13.5',
  ],
  strike: [
    'M3 8 H13',
    'M10.5 5 C10.5 3.5 9.5 3 8 3 C6.5 3 5.5 3.7 5.5 5 C5.5 6 6 6.6 7 7',
    'M9 9 C10 9.4 10.5 10 10.5 10.8 C10.5 12.3 9.5 13 8 13 C6.5 13 5.5 12.3 5.5 11',
  ],
  code: [
    'M6 4.5 L2.5 8 L6 11.5',
    'M10 4.5 L13.5 8 L10 11.5',
  ],
  'code-block': [
    'M2.5 2.5 H13.5 V13.5 H2.5 Z',
    'M6.5 6 L4.5 8 L6.5 10',
    'M9.5 6 L11.5 8 L9.5 10',
  ],
  link: [
    'M6.5 9.5 L9.5 6.5',
    'M7.5 4.5 L8.5 3.5 A2.5 2.5 0 0 1 12.5 7.5 L11.5 8.5',
    'M8.5 11.5 L7.5 12.5 A2.5 2.5 0 0 1 3.5 8.5 L4.5 7.5',
  ],
  'list-bullet': [
    'M6.5 4 H13.5',
    'M6.5 8 H13.5',
    'M6.5 12 H13.5',
    'M2.5 4 H4',
    'M2.5 8 H4',
    'M2.5 12 H4',
  ],
  'list-ordered': [
    'M6.5 4 H13.5',
    'M6.5 8 H13.5',
    'M6.5 12 H13.5',
    'M2.5 3 L3.5 2.5 V5.5',
    'M2.5 7 H4.5 L2.5 10 H4.5',
  ],
  'list-task': [
    'M2.5 2.5 H6 V6 H2.5 Z',
    'M8 4.5 H13.5',
    'M2.5 9.5 H6 V13 H2.5 Z',
    'M8 11.5 H13.5',
  ],
  table: [
    'M2.5 3 H13.5 V13 H2.5 Z',
    'M2.5 7 H13.5',
    'M8 3 V13',
  ],
  callout: [
    'M2.5 3 H13.5 V13 H2.5 Z',
    'M8 7.25 V10.5',
    'M8 5.25 V5.5',
  ],
  diagram: [
    'M2.5 2.5 H7 V6 H2.5 Z',
    'M9 10 H13.5 V13.5 H9 Z',
    'M4.75 6 V8 H11.25 V10',
  ],
})
