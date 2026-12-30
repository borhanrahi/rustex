# Release notes

## v0.1.25 (unreleased)

### New

- **In-app terminal page** - run CMD or PowerShell inside RustEx, in the folder you are
  browsing. Coloured output, a 2,000-line scrollback and a shell picker; full-screen
  programs are not supported yet.
- **Typed filters in the search box** - narrow a folder with conditions instead of plain
  names: `ext:png,jpg`, `kind:video`, `size>10M`, `modified<7d`, `*.log`,
  `"annual report"`. Combine them with `-` (not), `|` (or) and parentheses; anything the
  parser does not recognise stays a plain name filter.
- **Delete permanently** - `Shift+Del`, or right-click -> **Delete permanently**, removes
  the selection without the Recycle Bin after a confirmation prompt.
- **Copy as** - right-click -> **Copy as**: path, quoted path, path with `/`, or just the
  file name. `Ctrl+Shift+C` copies the quoted path of the selected item.
- **Copy path button** - a one-click copy-path control on the Explorer toolbar. It copies
  the selected item's path, or the current folder when nothing is selected.
- **Reopen closed tab** - `Ctrl+Shift+R`, also in the command palette. The last 10 closed
  tabs are remembered with their folder and page.
- **Folder actions** - right-click a folder to **Open in new window** (`Ctrl+Shift+O`) or
  **Open terminal here**.

### Improved

- **Command palette ranking** - the best match comes first: exact and prefix hits, then
  word-start hits, then fuzzy subsequences. Matches in the shortcut hint count below
  matches in the name.

### Fixed

- The terminal reports the cursor position it actually has.
- Removed an unused language-label helper (build warning).

### Upgrade notes

- No settings or file-format changes; existing settings and sessions carry over.
