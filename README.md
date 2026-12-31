# Ratio

The RATIO workbook as a Windows desktop app. Rust and GPUI, the same as Quantdesk. Its prices come from the
user's own data feed.

## Use
The RATIO tab holds three fixed containers. Click any underlined box, then type or pick from its list. Enter takes the marked line, Tab goes to the next box,
Esc cancels. Clicking elsewhere keeps the typed value only if it is complete.

- Rows cover exactly Start to End, both legs inside. Puts list upwards from the lower, calls downwards from the
  higher. Excel ignores the far end and always lists 80 rows.
- Strikes that appear when a script is picked are only a starting point.
- Marks: the best average is filled and stands out; a dip between two rows is soft, as it is common. A best rise of 0, as
  when the market is closed and bid and ask are the same, is not marked, unlike in the Excel file.
- The containers fill the window, and each column is as wide as its numbers need; in a small window the letters get
  smaller instead of running into each other.
- An expiry that is over is never kept: from 15:30 on its last day, and at every start, the next one takes its place, also
  for days chosen by hand in Sheet3. The strikes stay as they are.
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

## More ratios: the second window
**More ratios** in the title bar opens a second window; with a second monitor it fills that one. Tick the indices to
compare at its top. It looks and works like the containers of the first window: the same boxes for symbol, expiry, type,
start, end, step and diff, which change both windows, the same rows and marks. Beside the spot price one click on 1:2 to
1:10 adds a ratio, one more click or its x takes it away; **Other** takes any ratio, such as 2:5. Up to four for each
index, each with bid, ask and EXP, and their numbers can be changed in row 6. Ctrl+Z brings back what was taken away. The
ratios, and whether the window was open, are kept for the next start.

They stand in RATIO right of each container, columns EC to EN and so on; helpers in EU to FL.

## Product keys
Ratio opens only on a PC that has a key of its own. Without one it shows nothing but the lock: the machine ID of the PC and
a field for the key.
- The machine ID comes from the numbers of the mainboard and of Windows. It changes when Windows is installed anew.
- The owner's key maker (`keymaker/`, a program of its own) signs the ID and a last day (Ed25519). Ratio holds only the
  public half of the secret: it can check keys, not make them.
- An accepted key is kept encrypted by Windows for this user (`%LOCALAPPDATA%\Ratio\key.dat`), not next to the app.
- There is no server: a key given for ever cannot be taken back, so give a number of days where that matters. As with
  every program that runs on somebody else's PC, a skilled person could change the exe itself.
- Never hand on the key maker, its secret or its backup. Exe files from before the keys open everywhere.

## The check at the start
At every start Ratio loads and checks itself step by step: sheets and formulas, your settings, the data feed, expiries,
the prices of all strikes, the closes of the day before, and the numbers against the prices. It opens as soon as all is
done, after 20 seconds at the latest; **Open now**, Esc or Enter opens it at once. What is not in order stands in the list
of glitches. When the app stays open overnight the check runs again at 8:55. After a good start a copy of the settings is
kept in `Ratio-saved-copy.txt`; if the settings file is ever damaged, the copy takes its place.

## Glitches
**Glitches** in the title bar lists what went wrong and when, with the number of new ones: the line to the feed broke and
came back, the feed stood still, the app stood still (or the PC slept), changes could not be saved, the app was not closed
as usual. The whole list is in `Ratio-glitches.txt` next to the app, a crash too.

## Synthetic future
Every number is a cell of the SYNTHETIC tab: ATM strike + CE mid - PE mid, as in Sheet1; Buy is strike + CE ask - PE
bid, Sell is strike + CE bid - PE ask, at ATM and two strikes either side.

## Spot, straddles and India VIX
The strip above the containers shows for each of them the spot price and the straddles at ATM and two strikes either side,
CE mid + PE mid, with the lowest marked. Under each spot price stands how far it is above or below the close of the trading
day before, in points and percent, green or red; the closes come from the feed's history. At the right end stands India VIX from the data feed. The straddles are cells of
the SYNTHETIC tab, India VIX stands under the index prices in MarketWatch (AW9).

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
- In market hours, when no new price came for 90 seconds although the line stands, the containers and the title bar say so.
- After 9:15 bid and ask of the day before are dashes until the first new ones come.
- Expiries are read again every half hour, and a strike the exchange did not list is asked for again every 10 minutes, so
  the app can stay open for days.
- Ratio never logs in to a broker; only the hub does.
- Test with the real hub: start it with `loadtest/config.toml` changed to give real contracts made-up prices, then run
  the ignored test `real_hub`.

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
| `src/board.rs` | The second window with more ratios |
| `src/glitch.rs` | The list of what went wrong |
| `src/start.rs` | The check at the start and in the morning |
| `src/license.rs`, `src/lock.rs` | Product keys; what is shown without one |
| `src/helper.rs` | The thread that does all calculations |
| `src/track.rs`, `src/motion.rs` | Which cells hang on which; movements |
| `src/feed.rs` | Live prices from the data feed |
| `src/sieve.rs`, `src/flow.rs` | Filters; rows and columns gliding to new places |
| `src/chain.rs` | Sheet3: its prices and the list of expiries |
| `src/main.rs`, `src/draw.rs`, `src/theme.rs` | Window, drawing calls, colours |
| `assets/icon.py`, `build.rs` | Draws the icon; puts it into the exe |
| `src/tests.rs` | Checks, among them 918 formulas and 251 inserts, deletes and renames against the real Excel (`assets/*_check*.tsv`) |
| `assets/book.txt` | The sheets of RATIO.xls |

Build: `cargo build --release`; the key maker: the same in `keymaker/`. Test: `cargo test`. Options: `--size 1600 900`, `--colours Warm-night`, `--behind`, `--fresh`
(neither reads nor keeps changes, no feed), `--still` (no movements), `--time` (prints how long each drawing takes).

The font is Hanken Grotesk, SIL Open Font License 1.1, https://github.com/marcologous/hanken-grotesk
