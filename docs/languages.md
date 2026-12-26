# 語言 / Languages

程式碼裡的文字一律寫繁體中文，那段文字同時就是語言檔的 key。網頁、引擎、系統匣和啟動腳本共用 `app/lang/<code>.json`。

The code says everything in Traditional Chinese, and that text is the key in `app/lang/<code>.json`. The console, the engine, the tray and the start scripts share these files. A text that a file does not have is shown in English.

```json
{ "name": "Deutsch", "text": { "取消": "Abbrechen" }, "keys": { "靜音": "Stumm" } }
```

- `text`: sentences. `keys`: names that have to fit on a key, at most 12 letters.
- `{0}` is a value. `{0|step|steps}` is the first word if the value is 1.
- Keep every value and HTML tag. Do not use `"`; use the quotation marks of the language.
- Where the original ends in a volume or brightness such as ` {0}%`, the translation has to end the same way, because the number is read back.

## 在程式裡加一句話 / A new text

| Where | How |
| --- | --- |
| `app/*.js` | `T('已複製 {0}', name)`, or `Tk('靜音')` for a name on a key |
| Rust | `hub_lang::tr("…")`, `hub_lang::fill("… {0}", &[&n])`, `hub_lang::key("…")` |
| `scripts/start-*.ps1` | `(T '… {0}' $value)` |

Then add it to the four files and run `python scripts/check-languages.py`. `--list` prints every text and where it is used. CI runs the same check.

## 加一種語言 / A new language

1. Copy `app/lang/en.json` to `app/lang/<code>.json` and translate it. Correcting an existing translation needs only its file.
2. List the code in `FILES` in `crates/hub-lang/src/lib.rs` (and in `nearest` if Windows names it differently), in `LANGUAGES` in `scripts/check-languages.py`, and in `scripts/language.ps1`.
3. Add the code to `languages` in `scripts/draw-default-faces.mjs`, run it, and list the two pictures in `glyphs` (`gauges.rs`) and `built_in` (`pictures.rs`).
4. Run `cargo test`. It checks that every value fits on the round screen and on a key in every language.
5. Open the console with `?lang=<code>` to look at it without choosing it.
