import { configure } from '@testing-library/dom'

// Screens load lazily, and the first import of each is transformed on demand.
configure({ asyncUtilTimeout: 5000 })
