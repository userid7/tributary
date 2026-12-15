import { configure } from '@testing-library/dom'

// Screens load lazily, and the first import of each is transformed on demand. 10 s because a
// machine busy with parallel cargo builds made 5 s waits time out (2026-12-15).
configure({ asyncUtilTimeout: 10000 })
