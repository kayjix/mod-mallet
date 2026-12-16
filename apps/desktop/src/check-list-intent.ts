// What the overview asks of the patch page: open the check list for the game
// the next time the page shows. Read once, like the wish for Automatic.

const intent = { open: false };

/** The next time the patch page shows its check list, it is open. */
export function askForCheckList(): void {
  intent.open = true;
}

/** Whether the list was asked for; only once. */
export function takeCheckListIntent(): boolean {
  const wanted = intent.open;
  intent.open = false;
  return wanted;
}
