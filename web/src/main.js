import './styles/fonts.css'
import './styles/tokens.css'
import './styles/base.css'
import './styles/content.css'
import './styles/print.css'
import './app/theme.svelte.js'
import { mount } from 'svelte'
import App from './App.svelte'

mount(App, { target: document.getElementById('app') })
