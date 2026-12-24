// Toasts for the Watch button on the page view (DESIGN 5.24). Loaded when the button is first pressed.
export const watch = {
  on: "Watching. You'll get a notification when someone else edits or comments.",
  off: (what) => `Stopped watching. You won't get notifications for this ${what}.`,
  fail: "Couldn't change watching. Check your connection and try again.",
}
