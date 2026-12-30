# File-manager reference research — feature gaps and add checklist

Research pass on a reference file manager kept locally under `_ref/`,
checked 2026-12-23 against the RustEx tree at `0705617`.

> **License rule — read first.** The reference app is **GPL-3.0-or-later**; RustEx is MIT. We do **not** copy
> code, comments, strings, icons, fonts or theme tables from it. Everything below is a feature
> description and an idea written in our own words; any implementation must be designed and
> written from scratch in RustEx's own style and modules. Keep the clone inside `_ref/` (already
> git-ignored) and never link against it.

---

## 1. What the reference app is (context, numbers)

| Fact | Value |
| --- | --- |
| Language / UI | Rust 2024, custom GPU UI toolkit, ~27 MB single binary |
| Workspace | 14 crates, ~108k lines in the window crate + ~130k in engines (≈1,200 files with tests) |
| Commands | 258 first-class commands with stable ids, categories, default keys, per-OS availability |
| Themes | 126 built-in themes, WCAG-checked (`READABLE 4.5`, `VISIBLE 3.0`), accent colours |
| Platforms | Linux (primary), Windows, macOS — same window/keys/jobs; OS differences isolated in `sys/` |
| Data files | JSON settings + userdata, session, undo, crash log; atomic write (new file, then rename) |
| Tests | 173 test modules, `testkit` temp dirs, capability probes, `xtask tidy` repo rules |
| Performance claim | ~0.1 s first frame, paints nothing while idle, virtual lists |

### How it is structured (pattern worth copying conceptually)

- **One crate draws, many crates do the work.** Engines (fs, ops, find, git, text, media, term,
  desktop, config, base) never know about the window; the UI crate + ui crate own all drawing.
- **A frame:** keys/clicks → a `Command`; engines push a `Wake`; `App::poll` collects what changed;
  views read state only (never touch disk).
- **Pure list view function:** a `Listing` + an `Ask` (filter/sort/group/expanded) → ordered ids.
  Short lists inline, long ones on a worker, last request wins.
- **Every engine has** a cancel handle, a bound on what it keeps, and stops on drop.
- **OS work only in `sys/` folders** with identical module/function names per OS; a `can::*`
  capability table lets the UI hide what a system cannot do.

---

## 2. Feature inventory — reference vs RustEx

Legend: ✅ have (comparable) · 🟡 partial · ❌ missing · — not planned / skip

### 2.1 Git & GitHub (the reference's biggest unique area) — ❌ mostly missing

The reference ships a full project/git experience: repo detection, per-file status marks in the list and a
"only changed" filter, a changes page (stage / unstage / discard, commit with message), history
browser with graph lanes and history search, a commit/compare reader, blame, branch list/switch,
fetch/pull/push with confirmation, undo of the last git action, recent-git-projects jump list,
a code search inside the project, a GitHub page (profile, repo, badges, PR/activity view), plus a
**safety guard**: repo-supplied hooks/filters/helpers are detected and never run until the person
opts in, and git is never allowed to reach another computer silently.

RustEx: nothing beyond a `git` string in a few components. This is the largest hole.

- [ ] Repo detection + `.git` root resolver (pure, cacheable per folder)
- [ ] Per-file status marks in all list views (modified / added / deleted / untracked / conflicted)
- [ ] "Only changed" filter toggle in the list
- [ ] Changes page: stage/unstage/discard single + batch, word diff, commit box
- [ ] History page beside the list or in a tab: commits, graph, search, commit reader
- [ ] Branch list, switch/create, and behind/ahead counts
- [ ] Fetch / pull / push with a confirm dialog and clear outcome
- [ ] Blame view for a file (lazy, virtualized)
- [ ] Compare two refs / working tree (diff summary + tree)
- [ ] GitHub page (profile, repo, activity) behind explicit opt-in; never auto-called
- [ ] Repo guard: detect hooks, filters, `core.fsmonitor`, submodule helpers; warn before use
- [ ] "Recent git projects" jump list
- [ ] Undo the last git action where it is safe (unstage, checkout restore, abort)
- [ ] `git` as an optional tool: full path, no shell, timeout, clear "git missing" message
- [ ] In-project code search (see 2.3)

### 2.2 Search & find — 🟡 name search only

The reference search engine has: **content search** (literals + regex with line matches, ignore rules),
**code search** inside projects, **duplicate finder** (hash stages), **semantic search** through a
local Ollama model with a persistent index (only new/changed files re-read), **free-up-space**
detection (build outputs, package caches, tool caches, thumbnails, trash — each re-checked before
delete), **growth tracking** (folder size snapshots over days → "what grew since"), **holders**
(which process holds a file/folder/port, with stop/kill), **previous versions** from OS snapshots,
**build artifact detection** (`target`, `node_modules`, venvs, `dist` beside manifests), **project
detection** and **project tasks** read from manifests (cargo, npm package.json, Makefile, toml
scripts), **frecency jump** (also merges zoxide), **quick search** across apps/settings/arithmetic,
name index per disk.

RustEx has: per-drive name index ($MFT), quick search panel (apps, settings, arithmetic, recency
+ learned picks), duplicate finder (basic), name filter. Missing:

- [ ] Content search: grep-like over a folder/tree with filters (ext, size, skip binary, ignore
      patterns from `.gitignore`), streaming results with cancel, line preview + open at line
- [ ] Regex + literal modes, case toggle, whole-word, glob patterns (shared with filter language)
- [ ] Code search view (project-scoped, code-aware, hit counts per file)
- [ ] Semantic search (opt-in): local-only embedding service (Ollama), persistent index,
      incremental re-index, lowest-priority workers, clear "model missing" state
- [ ] Free-up-space panel: build outputs + dev caches + system caches + thumbnails + trash, size
      each, "re-check identity/type/mount before delete"
- [ ] Growth tracking: snapshot folder sizes on demand or on a schedule → show top gainers and losers since
      a previous reading; own small store file
- [ ] Holders: list processes holding a path or a listening port; expose stop (and force) for
      own-user processes; restart-manager equivalent on Windows
- [ ] Previous versions: read Volume Shadow Copies / snapshot locations for a file, list and
      restore-as-copy
- [ ] Project detection: markers (`Cargo.toml`, `package.json`, `.git`, `pyproject.toml`, …) with
      a project list and per-project quick views
- [ ] Project tasks: parse manifest scripts without running them; run chosen task via safe tool
- [ ] Frecency jump: `Ctrl+G`-style folder jump by a few letters from visit counts (+ zoxide)
- [ ] "Every file below this folder" flat search from a folder (recursive, virtualized)
- [ ] "Find anywhere in home/project" global entry points
- [ ] Search filters skip build outputs by default

### 2.3 Filter / query language & smart folders — ❌ missing

The reference's filter box accepts a small query language: `size>100M`, `modified<7d`, `created`,
`accessed`, `tag:red`, `type:pictures`, `ext:jpg,png`, `owner:root`, globs (`*.rs`),
`/^IMG_\d+/`, `"quoted phrase"`, `a | b` / `OR`, `-draft` / `NOT`, and parentheses. The whole
expression can be saved as a **smart folder** in the sidebar.

- [x] Parser module (pure, unit-tested) for the query language; shared by the filter, search and
      smart folders
- [x] Value types: size with units, relative dates (`<7d`), extensions, kind buckets, tags, globs,
      regex, quoted phrases, boolean operators, parentheses
- [ ] Query error hints (inline, never a silent empty list)
- [ ] Save current filter as smart folder; sidebar section; edit/delete
- [x] Fuzzy matcher for type-to-filter (case-insensitive, subsequence scoring)

### 2.4 File operations, undo, archives, conversion — 🟡 good base

The reference ops engine adds: one **job engine** (progress, questions, pause, cancel, outcome + undo
record), **undo/redo history persisted across restarts** with ids, temp-file-then-rename
replacement ("nothing is written over"), move-to-trash whenever replacing, cross-disk move
verified before original removal, archive create/extract/edit with **password** support,
**checksum**, **file/folder compare + side-by-side**, **photo crop/rotate**, **music tags**
(ID3/OGG read+write), **metadata scrub** (remove EXIF etc.), **permissions** editor,
**tidy/organizer** with preview+undo, **measure** folder sizes, **convert** via helper programs,
**administrator retry** helper.

RustEx already has: copy engine (restartable, verified, journal), conflict prompt, bulk rename,
archive VFS (browse create edit extract), organizer + undo journal, convert panel, recycle bin
reader, folder size on demand, checksum missing, diff missing, undo history limited to organizer
batch.

- [ ] Unified job engine: one `Task → Job` with pause/cancel/questions/outcome for copy, move,
      delete, archive, convert, checksum
- [ ] Undo/redo history for **all** mutations (copy, move, trash, rename, archive edit, organizer,
      bulk rename), persisted to disk, ids so multiple windows don't replay the same undo
- [ ] Undo history drawer (`Ctrl+Alt+Z`-style) showing what can be undone/redone
- [ ] Checksum panel + tool (MD5/SHA-1/SHA-256/BLAKE3) with progress/cancel and compare-to
- [ ] Text/word diff between two files; hex diff for binary
- [ ] Folder compare (by name/size/hash) with copy-one-way actions
- [ ] Password-protected zip/7z/rar (read + create) with a secret prompt that never echoes
- [ ] Archive drop-to-add and a create-options dialog
- [ ] Music tag editor (ID3/OGG) read + write
- [ ] Metadata scrub (strip EXIF/doc metadata) with format awareness
- [ ] Photo crop/rotate inside the preview
- [ ] Permissions / ACL editor (per-OS, read + write)
- [ ] Tool runner module: full path, no shell, argument escaping, time limit, optional sandbox,
      friendly "program missing" message — route all ffmpeg/7z/rclone/gh calls through it
- [ ] Atomic write helper for every config/cache/journal file (temp → fsync → rename)

### 2.5 Media, previews & thumbnails — 🟡 solid, gaps in formats

The reference media engine covers: picture codecs (PNG/JPEG/WebP/GIF/BMP/ICO/SVG/PNM) with scale/rotate/crop
and a memory budget, **EXIF**, **font preview** (unpack + draw glyphs), **office docs** via
LibreOffice, **EPUB books** (chapters, TOC), **calendar view** by photo date, **camera/import**
photos from a device, **colour palette extraction**, **GIF frame animation**, **thumbnail cache**
on disk (freedesktop-compatible path), cover art for audio/video, **peek** (hover a folder shows
its first pictures like cards), **icon themes** (freedesktop) + icon extraction from exe/lnk.

RustEx has: quick look (text, md, images, PDF, fonts, audio/video), media engine with mpv,
thumbnail cache in memory, side preview, extended viewers (archive, CSV, email, hex, info,
RTL markdown, zoom/compare, documents).

- [ ] On-disk thumbnail cache (bounded, LRU, cancelled on navigate, per-size keys)
- [ ] Font preview: render sample text with the actual font, fallback clear state
- [ ] EXIF panel for photos (camera, lens, exposure, GPS with privacy warning, rotated preview)
- [ ] Image colour palette extraction (5-8 swatches) in the info viewer
- [ ] EPUB/ebook reader preview (TOC + chapters, no scripts)
- [ ] SQLite database preview (schema, table pager, read-only query with limits)
- [ ] JSON / TOML / YAML tree viewer (collapsible, searchable)
- [ ] CSV/TSV table preview with sticky header + row count (partially there)
- [ ] `.env` viewer that masks values until revealed
- [ ] Log tail/follow viewer (auto-scroll, pause, filter)
- [ ] Large-file text viewer: block index, jump to %, search inside, never load everything
- [ ] Markdown preview with local images + safe HTML export
- [ ] Calendar/gallery view for photos grouped by taken date
- [ ] Peek on hover for folder rows (first few thumbnails as a small hand of cards)
- [ ] Accordion of "what this file says about itself" info card (type, size, times, hashes,
      signature where available)
- [ ] GIF/animation playback in the viewer
- [ ] Document (Office) preview via installed LibreOffice with a clear "not installed" state
- [ ] Full-window picture viewer (F3) with pan/zoom/fit/actual-size and next/prev

### 2.6 Terminal — 🟡 we shell out

The reference terminal engine is a real one: PTY per shell, VT emulator (cells, rows, resize,
mouse, palette, links, selection, search, prompt detection, history), line-per-`Arc` for cheap
redraws, per-OS shell discovery, key translation, clipboard safety (programs cannot set the
clipboard).

RustEx just added an in-app terminal for CMD/PowerShell. Upgrade path:

- [ ] Confirm whether our terminal is a PTY-backed VT emulator or a spawned console window
- [ ] If not: PTY + VT emulator module (own crate), 16/256/true colour, resize, selection,
      copy/paste with bracketed paste, scrollback with search
- [ ] Terminal pane that follows the active folder (`cd` on navigate or new shell at folder)
- [ ] Clickable links (paths + URLs) and "open in editor" from a path token
- [ ] No-clipboard-write from program output; bounded scrollback
- [ ] Multiple shell tabs, shell picker (CMD/PowerShell/WSL/Git Bash)

### 2.7 Views, list engine, grouping — 🟡 5 views, no tree/stack/calendar

Reference: details **as a tree** (folders unfold inline), compact names, tiles with per-view zoom,
**columns** (Miller), **stack of cards** (photo-through), **calendar**, plus layout primitives:
flow/row positions, bands, ribbons, "glance" hover card. Grouping keys include computed ones
(total items, usage, deleted date, original path, free space, filesystem, percent full).

- [ ] Tree expansion inside the details list (folders unfold in place)
- [ ] Tile zoom slider per folder, persisted
- [ ] Stack/card view for going through pictures
- [ ] Calendar view (photos by month)
- [ ] Hover "glance" card for an item (quick facts + a thumbnail)
- [ ] Extra grouping keys where they make sense on Windows (usage, free space, filesystem)
- [ ] Column widths: auto-fit, double-click to fit, persisted per folder

### 2.8 Navigation & places — 🟡 good

Reference: frecency jump (see 2.2), bookmarks, tags, marks, layouts, smart folders, sidebar
sections, `Ctrl+P` path/go-to, `Ctrl+L`, `Ctrl+T`/`Ctrl+W`/`Ctrl+Shift+T` reopen closed tab,
`Ctrl+Shift+S` split right, `Ctrl+S` split below, `Tab` switch panel, `Ctrl+`` terminal,
`Ctrl+E` everything below folder, `Ctrl+J` click by letters, `Menu`/`Shift+F10` context menu,
`F2` multi-rename, `Ctrl+Shift+C` copy quoted path, `Ctrl+,` options, `Ctrl+Alt+P` recent
projects, `Ctrl+K`/`Ctrl+O` find.

RustEx has tabs/panes/sessions/shelf/tags. Gaps:

- [x] Reopen closed tab
- [ ] Split right / split below as explicit commands (if not already bound)
- [x] Copy path as quoted / as posix / as name variants in the copy submenu
- [ ] "Click an item by its letters" (type the first letters, a small overlay chooses)
- [ ] Layouts: save/apply named window arrangements (panels, tabs, sizes) — distinct from sessions
- [ ] Marks (a separate temporary marker set from tags) — optional
- [ ] Sidebar folder tree (lazy, folder-only)
- [ ] Bookmarks bar / quick-access row

### 2.9 Text editing and text tools — ❌ mostly missing

Reference: read/edit/save with "did the file change since read" guard, unsaved-text recovery across
crashes, encoding detection, line count, wrap, selection model, diff, `.env` masking, tables,
trees, database, large files, follow/tail, Markdown, README rendering, line-number "select".

- [ ] Text editor view in the preview pane (edit + save in place, external-change guard)
- [ ] Unsaved edit recovery at next start (quarantine folder + restore prompt)
- [ ] Encoding detection + re-open with encoding choice; line-ending toggle (CRLF/LF)
- [ ] Find in preview (`Ctrl+F`), next/prev, count
- [ ] Line numbers, wrap toggle, whitespace-visible toggle
- [ ] Large-file safe path (see 2.5)

### 2.10 Desktop integration — ❌ several gaps

The reference desktop layer covers: mime detection (extension + magic), device hot-plug events (drives, shares,
phones, cameras), Windows default-manager handover (`Directory\shell\open`, `Drive\shell\open`,
Win+E CLSID, `IShellWindows` registration, full restore on uninstall), Linux portal file picker
(`--pick`), single instance that **adds a tab to the running window** when another app opens a
folder, "open at line in the person's editor" (per-editor args), send by e-mail (attachments),
print, set wallpaper, phone import (MTP/gphoto), secrets wrapper (zeroize on drop, never argv),
update fetch (curl, checksum, per-platform install), appearance (follow system light/dark),
custom actions with `%f %F %d %n` (never interpolated into a shell), glob, join (register as
opener), needs/capability probes.

RustEx has: shell context menu opt-in, Send to, drag/drop both ways, update check + installer
handoff, single-instance mutex (focuses existing window), tray, low-disk balloon.

- [ ] Open-a-folder-from-another-app while running → new tab in the existing window (instead of
      only focusing)
- [ ] Default-manager handover on Windows with complete restore (Win+E, This PC, `/select,`,
      `shell:`), plus `IShellWindows` registration
- [ ] Follow system light/dark automatically (plus manual override)
- [ ] Custom actions / quick commands editor with `%f %F %d %n`-style placeholders, run through
      the safe tool runner
- [ ] "Open with editor at line" for known editors (VS Code, Notepad++, Sublime, JetBrains…)
- [ ] Send selection by e-mail (attachments) and print
- [ ] Secrets wrapper for password prompts (zeroize on drop, never in argv or logs)
- [ ] Device hot-plug refresh (drives/shares/phones) instead of polling
- [ ] Phone import (MTP) on Windows; Linux portal picker mode if we target Linux
- [ ] Set as wallpaper from an image (small, nice-to-have)
- [ ] mime magic sniffing for files with no/wrong extension

### 2.11 Settings, config, concurrency — 🟡 present, hardening gaps

Reference: atomic writes; multi-window safe read-modify-write with a folder lock + per-field merge;
unknown keys preserved; one bad value costs only that value; corrupt file backed up to `.bak`
with a start notice; session written every few seconds while dirty; undo file shared similarly;
explicit list of every file we keep (documented); the "windows style" switch is a single toggle
that saves and restores the individual settings it changes.

- [ ] Settings store: atomic write + `.bak` on corrupt + keep unknown keys + per-value fallback
- [ ] Multi-window safe writes (lock + merge by changed key)
- [ ] Session autosave while dirty (crash costs at most a few seconds)
- [ ] A documented `docs/files.md`-equivalent for every file RustEx writes
- [ ] "Reset one setting" and "open settings file" actions

### 2.12 Theming, styling & UI system — 🟡 2 palettes × 6 accents

Reference: 126 theme table entries, computed contrast checks on every theme, accent handling, two
shape styles (own + Windows 11 "Manner"), menus you can type in, a widget library with
consistent sizes, icons (Lucide), drag-to-resize rails, segmented controls, switch, secret
field, slider, finder, cards, dialogs, toast/notice, button kinds.

- [ ] Theme expansion: named theme files (light/dark pairs) with a contrast self-check test
- [ ] Follow-system theme
- [ ] Windows-style "manner" toggle (theme + window ground + font + icons), reversible
- [ ] Type-to-filter inside menus (long context menus)
- [ ] Component sizes/tokens consolidated (one place decides padding/corners/type scale)
- [ ] Icon theme folder support (user-supplied overrides)
- [ ] Keymap editor screen (rebind any command, conflicts flagged, reset)
- [ ] Command catalog: every command an id, title, category, description, default keys, and an
      availability predicate (`can`), so palette + menus + keys editor all read one table
- [ ] Accessibility: expose role/name/state for our controls (GPUI a11y support where possible)

### 2.13 Onboarding, help, safety nets — ❌ missing

- [ ] First-run tour (a few cards, skippable, replayable from palette)
- [ ] "What's new" dialog after an update (from changelog data)
- [ ] Crash log file + a start notice when the previous run crashed
- [ ] Clear per-capability "not possible on this system" instead of a dead control
- [ ] About page with versions, licenses, credits

### 2.14 Keyboard-first polish — 🟡 partial

- [ ] Every action reachable from the palette with its shortcut shown
- [x] Palette ranking (exact, prefix, word start, subsequence) + recent boost
- [ ] Menus/filter boxes accept type-to-filter
- [ ] `Menu`/`Shift+F10` opens the item context menu
- [ ] `Shift+click` multi-column sort (secondary key)
- [x] `Ctrl+Shift+C` copy quoted path

### 2.15 Platforms — ❌ Windows-only today (per README it builds elsewhere)

The reference isolates OS differences per `sys/` folder with the same module API, plus capability
constants and per-OS words ("Recycle Bin"/"Trash", "Explorer"/"Finder"). It is a large but
valuable architectural step if Linux/macOS are ever a goal.

- [ ] Audit our direct `windows` crate usage; note what is Windows-only
- [ ] If cross-platform is a goal: introduce `sys/` split + `can` capability table (big, later)
- [ ] Even on Windows-only: a `can` table keeps dead controls off the screen

### 2.16 Engineering practices worth adopting now — no code copying

- [ ] Lints at workspace level: deny `unwrap_used`, `expect_used`, `panic`, `todo`,
      `unimplemented`, `dbg_macro`, `print_stdout/stderr`; warn long functions/files; keep
      `unsafe` denied outside a single approved module (our VFS uses Win32 — carve out explicitly)
- [ ] Repository rules task (`xtask tidy`-style): no OS names outside `sys`, no colours outside
      the theme module, no programs launched outside the tool runner, file length caps,
      forbidden private strings, hidden-character check
- [ ] Testkit: temp folder helper + capability probes + "skip with a reason" macro
- [ ] Window snapshot harness: a `--scene name --snap out.png --size WxH` path that builds the
      whole app headlessly, presses real keys, and checks both drawn output and disk
- [ ] nextest profile with a per-test slow timeout
- [ ] Benchmarks for listing/filtering (`cargo bench`)
- [ ] Dependency policy: one place for version + features, minimal features, document why
- [ ] Docs: ARCHITECTURE + data-files + development guide per repo

---

## 3. What RustEx already does that the reference does **not** — keep, don't regress

- NTFS `$MFT` disk analyzer with treemap, sunburst, snapshots, diff, per-folder MFT via admin read
- Junk Cleaner with a large data-driven rule catalog, safe/advanced ranking, deep clean, wipe
  free space, BleachBit import, custom locations
- Deep uninstaller: registry + Store/AppX + Chocolatey inventory, startup manager (every
  mechanism + StartupApproved toggle), leftover scanner with confidence, **Quarantine + restore**,
  install monitor with trace files, games libraries
- Drive health (NVMe SMART + Windows fallback) and low-disk warning with tray balloon
- **Nearby Send** (mDNS + encrypted QUIC + pairing), remote FTP/SFTP/SMB browsing
- **52-language i18n** via Fluent (the reference is English-only)
- Archive VFS that browses **inside** rar/7z/tar/iso/zip and edits them
- Organizer + Convert as first-class panels; saved sessions; shelf; tags; dual-pane compare
- Shell integration: drag & drop both ways, Send to, native Explorer context menu
- Dashboard with a system health score; games page; location chip provider

---

## 4. Suggested order of work (slices)

Each slice should be independently shippable, with `cargo check --workspace` + tests + a build
and a quick launch check, then a small commit. No behavior changes mixed with refactors.

**P0 — foundation + biggest visible gaps**
1. Command catalog + keymap editor + palette ranking (unblocks everything else)
2. Filter query language + smart folders
3. Content search (literal/regex, ignore rules, streaming, open at line)
4. Unified job engine + persisted undo/redo history for every mutation
5. Settings hardening (atomic write, `.bak`, unknown keys, multi-window merge) + crash log
6. Theme named files + contrast self-test + follow-system theme
7. Git core: repo detection, status marks, only-changed filter, changes page, commit
8. Terminal audit + upgrade to a real PTY/VT emulator (if not already)

**P1 — depth that makes it feel finished**
9. Git depth: history + graph + search, blame, branches, sync, guard, recent projects
10. Previews: on-disk thumbnail cache, EXIF, fonts, JSON/TOML/YAML trees, `.env` masking,
    log tail, large-file viewer, SQLite read-only
11. Text editor in preview + find-in-preview + unsaved recovery
12. Free-up-space panel + growth tracking
13. Holders (file/port processes) with stop/force
14. Archive passwords + drop-to-add + create options; checksum; diff; folder compare
15. Views: tree-in-list, tile zoom, stack, calendar, hover glance
16. Media: palette extraction, EPUB, office, GIF, full-window viewer
17. Custom actions (safe tool runner) + open-at-line editor + mail/print
18. Navigation: reopen tab, layouts, click-by-letters, quoted copy paths

**P2 — long tail / platform**
19. Semantic search (opt-in Ollama index)
20. Project detection + project tasks
21. Previous versions (VSS), phone/MTP import, wallpaper, portal picker
22. Default-manager handover on Windows with full restore + folder-opened-as-tab
23. Accessibility pass; first-run tour + what's new; about page
24. Cross-platform `sys/` split + `can` table (only if Linux/macOS becomes a goal)

**P3 — engineering hardening (do alongside P0/P1)**
25. Workspace lints + xtask tidy rules + testkit + scene snapshot harness + benches

---

## 5. Anti-goals / cautions

- **No GPL contamination:** no copying functions, struct layouts, comments, string tables,
  theme colour tables, icons or fonts from the reference. Reimplement from the behaviour list.
- **Not all of the reference fits Windows-first:** its `sys/` structure, pkexec/GVFS/xdg-portal paths and
  freedesktop thumbnail path are Linux-centric. Take the *ideas*, keep our Windows strengths.
- **Don't add a second UI toolkit.** Its toolkit is its own; we stay on GPUI-CE.
- **Don't regress our unique features** (see section 3) while chasing parity.
- **Don't over-build process:** adopt lints/xtask gradually; a rule that blocks daily work gets
  relaxed or removed.
- **Don't chase binary size or a sub-100 ms claim blindly** — measure first, keep our dev builds
  usable.

---

## 6. Open questions to settle before coding

1. Is the in-app terminal already a PTY + VT emulator, or a spawned shell? (Decides slice 8.)
2. Is cross-platform (Linux/macOS) a real goal this year? (Decides how much `sys/` work.)
3. Do we want an actual git surface (big), or only status marks + a "commit" helper first?
4. Semantic search: do we ship an Ollama integration (optional, local) at all?
5. Do we keep the current 5 views and add tree/stack/calendar, or rework the list engine to
   the reference's pure `Listing + Ask` model first (recommended as groundwork)?
