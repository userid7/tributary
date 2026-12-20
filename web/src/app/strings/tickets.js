// Words shared by the ticket parts (DESIGN 5.25). Loaded with the parts that use them, never first.
export const types = { task: 'Task', story: 'Story', bug: 'Bug', epic: 'Epic', subtask: 'Sub-task' }
export const typeOrder = ['task', 'story', 'bug', 'epic', 'subtask']
export const priorities = { lowest: 'Lowest', low: 'Low', medium: 'Medium', high: 'High', highest: 'Highest' }
export const priorityOrder = ['highest', 'high', 'medium', 'low', 'lowest']
export const categories = { todo: 'To do', in_progress: 'In progress', done: 'Done' }

export const key = {
  missing: "Not found, or you don't have access.",
  resolved: 'done',
  copy: 'Copy key',
  copied: 'Copied',
}

export const typeName = (t) => types[t] ?? t
export const priorityName = (p) => priorities[p] ?? p
export const priorityLabel = (p) => `${priorityName(p)} priority`
