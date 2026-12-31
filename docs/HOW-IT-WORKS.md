# How it works

For everybody who wants to look inside. Autumn is one program in Rust, for Windows. It has a window of its own only for the settings; everything else is painted onto the screen.

The first name of Autumn was Wingman. The package, the folder `.wingman` and the small program for the command line still have it.

## From a sentence to a click

1. `mic.rs` and `ear.rs` hear when somebody speaks, and `speech.rs` turns speech into words. In English it expects the names of your programs and open windows (`hot.rs`), and `mend.rs` puts a name right that was misheard. `attention.rs` decides whether they are meant for Autumn. `chat.rs`, `wish.rs` and `steer.rs` answer the simplest things, wishes about herself, and "stop", "wait" and "go on" at once.
2. `local.rs` is the reflex: it understands clear orders without any AI, also several in one sentence ("open YouTube and search for cats"), and knows what a name probably was when it was misheard (`names.rs`, `sites.rs`). Clear steps that harm nothing, such as opening, searching or scrolling, can be done before you have finished the sentence. `early.rs` remembers them, so that nothing is done twice.
3. `ground.rs` finds what you mean on the screen, such as "the third video" or "the title that says ...", in the controls that Windows reports (`uia.rs`) and, if there are none, in the letters on the screen (`ocr.rs`, the text recognition of Windows).
4. For everything else, `agent.rs` asks the AI at the first short pause, with the controls of the current window. If you go on speaking, that answer is dropped. The AI answers with one step per line, from the fixed list in `action.rs`. It has no tools of its own. Each step is carried out as soon as its line is complete, while the AI is still writing the next one.
5. A small model gets a short text with only the rules and examples that fit your request, and can write nothing but valid steps (`small.rs`).
6. `proof.rs` and `agent.rs` do not believe the AI. If it says that something is done without having done it, it has to try again. If its last step was a click on a link, a tab or an entry of a list, she looks whether anything has changed, clicks once more if not, and tells the AI. The same useless click is refused the third time.
7. `safety.rs` checks every step first. A second AI conversation (`helper.rs`) looks things up on the web or reads long pages, and cannot touch the PC.
8. `brain.rs` is whoever thinks. `company.rs` knows the companies and their models, `wire.rs` writes and reads what each of them understands, `api.rs` keeps the conversation, `runner.rs` starts a model on this PC, `chatgpt.rs` signs in with ChatGPT, `trouble.rs` turns errors into plain words, `net.rs` is the connection (the HTTPS of Windows), and `keys.rs` keeps the keys.
9. `hand.rs` and `glow.rs` are her pointer, `ink.rs` writes on the screen, `stencils.rs` has the drawings, and `input.rs` moves the mouse and the keys. `voice.rs` speaks.
10. `show.rs`, `orb.rs`, `pill.rs` and `words.rs` paint the capsule; `mark.rs`, `theme.rs`, `glyph.rs` and `paint.rs` hold the logo, the two tones, the signs and the letters. `board.rs` is what is in the settings, and `bin/autumn/settings.rs` their window.
11. The program that you start (`guard.rs`) only watches over a second copy of itself, which does everything.

Two more folders: `src/tongue` has the rules, words and sounds of the other languages, and `vendor/loqui-g2p` turns English words into sounds (see its `CHANGES.md`). `src/primers` has a few spoken words that the recogniser hears before a short sentence, because it then understands it better.

## The look

Everything is ink on paper: one dark and one light tone, and nothing else. It follows the light or dark mode of Windows, or what you choose in the settings. The letters are [Plus Jakarta Sans](https://github.com/tokotype/PlusJakartaSans) (SIL Open Font License, `assets/PlusJakartaSans-OFL.txt`), and they are part of the program. The small signs are from [Reicon](https://reicon.dev) (MIT License, `assets/Reicon-LICENSE.txt`); `assets/reicon.txt` has those that are used. The logo is in `assets/logo` as SVG, PNG and ICO, and `cargo run --release --example icons logo assets/logo` makes them all from the sign itself.

## For trying things out

```powershell
cargo build --release
.\target\release\wingman.exe "open calculator and work out 57 * 8"   # one request, without the window of Autumn
.\target\release\wingman.exe --dry-run "..."         # show the first plan, do nothing
.\target\release\wingman.exe inspect "Notepad"       # list the controls that she can see
.\target\release\autumn.exe --listen-to file.wav     # a recording instead of the microphone
```

The examples are small tools. The first lines of each one say how it is used.

| `cargo run --release --example ...` | |
|---|---|
| `runner` | the models on this PC |
| `transcribe -- file.wav`, `listen -- en file.wav` | speech recognition on its own |
| `getpack -- english` | download a speech model without the settings |
| `studio`, `british` | what the voices say, and with which sounds |
| `board`, `signs`, `states`, `film`, `stencils` | paint the settings, the icons, the capsule and the drawings into files. `python tools/raw2png.py` turns those of `states` and `film` into PNG |
| `icons` | makes the logo files |
| `exam` | how well a model drives, on pretended screens |
| `ground` | what she finds on pages in a browser, on a desktop that nobody sees |
