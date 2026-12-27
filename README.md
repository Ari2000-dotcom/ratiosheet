# Ratio

The RATIO workbook as a Windows desktop app. Rust and GPUI, the same as Quantdesk. It logs in to Shoonya
by itself and shows live prices from your own data feed. There are no orders.

## Use
The RATIO tab holds three fixed containers. Click any underlined box, then type or pick from its list. Enter takes the marked line, Tab goes to the next box,
Esc cancels. Clicking elsewhere keeps the typed value only if it is complete.

- Rows cover exactly Start to End, both legs inside. Puts list upwards from the lower, calls downwards from the
  higher. Excel ignores the far end and always lists 80 rows.
- Strikes that appear when a script is picked are only a starting point.
- Expiry lists follow the weekly or monthly weekday and the fixed national holidays. Replace them with the
  broker's contract list when it is connected.

## Cells and formulas
Works as in Excel: click a cell to see its formula, F2 or double click to change it, Enter to keep it, Esc to cancel.
While a formula is typed, clicking or dragging over cells puts them in. `fx` lists the functions. Also: arrows, Shift
and Ctrl with arrows, Ctrl+C X V Z Y D R, F4 for $ signs, the small square to fill on, the name box to go to a cell.

- Container 1 stands at DV:EB with its helper columns DE:FG, as in the Excel file. Containers 2 and 3 are the same
  block, 64 columns further on each (GH:GN, IT:IZ).
- Different from the Excel file: a missing price stays #N/A (shown as a dash) instead of 0, so it can never be the
  best; the best of a column therefore uses AGGREGATE, which skips errors. Rows end at the chosen range.
- The three containers scroll together, so a row number stands at the same height in each; a shorter one is empty below its
  last pair.
- "Best avg" is the largest average of BP and SP less 0.02, "Best rise" the largest rise of it from row to row less
  0.02. Pink, red and cream lights follow the file's own rules.
- The charge in EXP is 0.0010225 for every script, as in the block of the Excel file (columns DY and EB).
- Clearing a changed cell in RATIO or SYNTHETIC brings its own formula back.
- Formulas that give several values fill the cells beside and below (SORT, FILTER, UNIQUE, SEQUENCE, LET, LAMBDA...).
  `A1#` stands for all of them; #SPILL! means something is in the way. Formulas of the old file keep giving one value.

## Sheets, links and formats
The tools stand in the title bar; the right button opens a menu on cells, column letters, row numbers and sheet tabs.

- Links: type `=`, click another tab, click the cell. Or copy cells and use Paste as link. Names: type one in the name
  box to give it to the chosen cells. HYPERLINK opens web pages, or goes to a place such as `#Sheet1!A1`.
- Sheets can be added, renamed (double click the tab), copied, moved and deleted; rows and columns inserted and
  deleted. Formulas follow as in Excel, and Ctrl+Z undoes it. RATIO, SYNTHETIC and MarketWatch keep their names, rows
  and columns, because the containers stand on them. The containers keep their colours; number formats can change.
- Filters: Ctrl+Shift+L or Data, Filter puts a button on each heading. Its list sorts, ticks values, searches, and takes
  conditions such as >100. The right button has "only this value"; Ctrl+Alt+L applies the filter again, as prices do not
  re-filter by themselves. Hidden rows are left alone by delete, fill, formats, copy, paste, replace and deleting rows,
  and SUBTOTAL leaves them out. In Sheet3 one filter covers all blocks.
- Rows and columns glide to their new places after a filter, a sort, inserting, deleting, hiding, and undo. Nothing moves
  when animations are off in Windows.
- Cut and paste moves cells, and formulas that use them follow.
- Keys beyond the usual: Ctrl+F, Ctrl+H, Ctrl+B, Alt+=, Ctrl+Shift+V (values), Ctrl+Shift+1 to 7 (formats), Ctrl+K
  (link), Ctrl+F3 (names), Ctrl+[ and Ctrl+] (cells used, cells using), Ctrl+` (show formulas), Ctrl+; (today).
- Not there: opening or saving .xlsx files, links to other Excel files, charts, rows hidden by hand, merged
  cells, conditional colours outside RATIO, macros. Functions left out: CUBE, FORECAST.ETS, ODDF/ODDL, GETPIVOTDATA,
  GROUPBY, PIVOTBY, WEBSERVICE, FILTERXML, STOCKHISTORY, IMAGE and a few of the like.

## Synthetic future
Every number is a cell of the SYNTHETIC tab: ATM strike + CE mid - PE mid, as in Sheet1; Buy is strike + CE ask - PE
bid, Sell is strike + CE bid - PE ask, at ATM and two strikes either side.

## Live prices from the data feed
- Click the price item in the title bar, then "Address of your data feed", and type the website of the hub (project
  `datafeed`), such as `myfeed.duckdns.org`. It is kept in `Ratio-feed.txt`. A key, if the hub asks for one, goes to
  `.env` as `DATAFEED_KEY=`.
- Ratio asks for the index, the strikes of the containers and the five strikes of the synthetic future, up to 120 over
  each connection, as the hub allows a visitor. Prices stand in MarketWatch from row 3820, where the lookups of the Excel
  file still reach. The expiry lists are those of the exchange.
- Monday to Friday from 9:15 to 15:30 the cells use bid and ask. Outside those hours the last traded price (LTP) stands
  in for both, and each container says "Market closed, showing LTP". Holidays are not known: on one, dashes stay until 15:30.
- Sheet3: bid, ask, LTP, average price, volume and open interest come from the feed too. A click on an expiry (or Alt+Down)
  lists the real ones; a choice goes to all rows that belong together. Days not chosen by hand move on to the next two weeks.
- With a feed no sample price is ever shown. 4 seconds after the feed is lost its prices become dashes, and Ratio
  connects again by itself.
- With a feed Ratio logs in to Shoonya only when told to, as the hub is logged in already.
- Test with the real hub: start it with `loadtest/config.toml` changed to give real contracts made-up prices, then run
  the ignored test `real_hub`.

## Login to Shoonya
Click Shoonya in the title bar, then Login details: Notepad opens `.env`, which stands next to `Ratio.exe`. Fill in the five
values and save. From then on the app logs in by itself, at every start and again after 24 hours.

- Needed at Shoonya: API access, and the fixed IP address of the internet line registered under API Key Generation.
  Client ID and Secret Code stand there too. The TOTP key is shown once at Profile, Security, TOTP Setup.
- `.env` stays on this PC and only this Windows user can open it, but it is plain text: do not send or copy it.
  `Ratio-login.dat` holds the login of the day, locked by Windows. Git leaves these and the VPS key out.
- How: Shoonya's own page opens in a window that is not shown, is filled in, and gives a one-time code, which is
  changed for a token (their pages "Python Authentication" and "Manual Authentication"). That window can reach no address
  but Shoonya's. If they change the page, "Log in by hand" shows it; `cargo test real_page -- --ignored` tells whether it changed.
- Through a VPS, when Shoonya knows the VPS's IP address and not that of this PC: click Shoonya, then Set up the VPS, and
  follow `VPS-setup.txt`. Windows' own ssh then holds an encrypted line (`src/tunnel.rs`), and the login page and all calls
  go through it, never the straight way. The key `Ratio-vps-key` can only lead to api.shoonya.com; it opens nothing on
  the VPS. The VPS cannot read what passes. Measured here: the line itself adds about 0.3 ms.
- Details that Shoonya refused are not sent again until `.env` is changed or Log in now is chosen, as too many wrong
  logins can lock an account.

## Prices
Sample prices (NIFTY 29-12-26, saved by Quantdesk on 24 Dec 2026) stand in MarketWatch from row 4738; the title bar
turns them on and off. RTD gives #N/A until a feed is connected.

## Speed and movement
- A change works out again only the cells that hang on it (`src/track.rs`). Circles and formulas that fill several
  cells make it work out everything, as before. A test compares both ways after hundreds of random changes.
- **Colours** in the title bar opens nine sets of colours: dark ones for the evening, light ones for a bright room. All keep
  the same colour for the same column, and the choice is kept. Tests measure that every set can be read (`src/theme.rs`).
- Small movements (`src/motion.rs`): the frame glides to the next cell, lists fade in, the wheel scrolls smoothly, a new
  number lights up for a moment. Clicks and keys never wait for them, and at rest nothing is drawn. They are off when
  animation effects are off in Windows, or with `--still`.

## Saving
Changes are kept in `Ratio-saved.txt` next to the app. The Excel file itself is never touched.

## Files
| File | Job |
|---|---|
| `src/calc.rs` | Reads formulas and works them out |
| `src/funcs.rs`, `arrays.rs`, `stats.rs`, `money.rs`, `tech.rs` | The functions and their list |
| `src/shape.rs` | Sheets, rows and columns: adding, deleting, renaming; formulas that follow; formats |
| `src/change.rs` | Moving, sorting, replacing, names, links |
| `src/tools.rs` | Toolbar, menus, question box and their commands |
| `src/fmt.rs` | Typed values and number formats |
| `src/book.rs` | Sheets, RATIO and SYNTHETIC formulas, undo, saving |
| `src/state.rs` | Selection, typing, mouse and keys |
| `src/grid.rs` | Formula bar, sheet grid, tabs, function list |
| `src/sheet.rs`, `src/view.rs` | Containers: boxes and lists, drawing |
| `src/track.rs`, `src/motion.rs` | Which cells hang on which; movements |
| `src/feed.rs` | Live prices from the data feed |
| `src/sieve.rs`, `src/flow.rs` | Filters; rows and columns gliding to new places |
| `src/chain.rs` | Sheet3: its prices and the list of expiries |
| `src/env.rs`, `src/login.rs`, `src/page.rs`, `src/tunnel.rs` | Login details, login to Shoonya, their page in a hidden window, the line through the VPS |
| `src/main.rs`, `src/draw.rs`, `src/theme.rs` | Window, drawing calls, colours |
| `assets/icon.py`, `build.rs` | Draws the icon; puts it into the exe |
| `src/tests.rs` | Checks, among them 918 formulas and 251 inserts, deletes and renames against the real Excel (`assets/*_check*.tsv`) |
| `src/login_tests.rs` | Checks of the login against a pretended Shoonya on this PC |
| `assets/book.txt` | The sheets of RATIO.xls |

Build: `cargo build --release`. Test: `cargo test`. Options: `--size 1600 900`, `--colours Warm-night`, `--behind`, `--fresh`
(neither reads nor keeps changes, no login), `--still` (no movements), `--time` (prints how long each drawing takes).

The font is Hanken Grotesk, SIL Open Font License 1.1, https://github.com/marcologous/hanken-grotesk
