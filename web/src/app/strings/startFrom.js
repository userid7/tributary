// New page: the "Start from" choice (DESIGN 5.24a). Loaded with StartFrom.
export const startFrom = {
  label: 'Start from',
  blank: 'Blank',
  builtIn: (name) => `${name} (built in)`,
  hint: 'Picking one fills the editor. Nothing is saved until you press Create page. {{date}}, {{title}} and {{author}} are filled in when the page is created.',
  loading: 'Loading templates…',
  failed: "Couldn't load templates. You can still start from a blank page.",
  retry: 'Try again',
  replace: 'Replace what you typed with this template?',
  replaceLabel: 'Replace',
  keepLabel: 'Keep my text',
}
