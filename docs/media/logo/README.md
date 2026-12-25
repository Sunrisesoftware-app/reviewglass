# The ReviewGlass mark

A page of small text, and the glass over it reading two lines large: the amber frame
(`#ffc800`), the tab outside its bottom-right corner, on the dock's dark ground. It is
the product drawn, not a search magnifier. Original work, Apache-2.0 like the rest.

| File | What |
|---|---|
| `reviewglass-mark.svg` | the mark, in use from 48 px up |
| `reviewglass-mark-small.svg` | the glass alone, in use at 16-32 px (tray, title bars) |
| `variant-round-lens.svg`, `variant-monogram.svg` | alternatives that were drawn and not chosen |
| `make-icons.py` | renders the two marks into `src-tauri/icons/`, `static/favicon.png` and the installer's pictures |

To change the mark, edit the SVGs (or copy a variant over `reviewglass-mark.svg`) and run
`python docs/media/logo/make-icons.py` from the repository root.
