# Helping with Autumn

Thank you for being here! You do not have to write code to help:

- **Tell us what went wrong.** What did you say, what did she do, what did you expect?
- **Listen to your language.** Hindi, Punjabi, Spanish and French still need people who grew up with them. A sentence that sounds odd is a good issue.
- **Tell us an idea.** Short is fine.

## Who decides

Everybody may read, copy and change this code: that is what the [MIT License](LICENSE) says. **This** project, though, only changes when Rahul Sehjal approves. You propose something with a pull request, and nothing happens to Autumn until he merges it. A fork is a copy of your own. What you do there changes nothing here.

For anything larger than a small repair, please open an issue first, so that you do not work for nothing. What you contribute comes under the same MIT License.

## Building

You need Windows 11 (64 bits; Windows 10 may work, too), [Rust](https://rustup.rs) 1.99 or newer, and the C++ build tools of Visual Studio, which the Rust installer offers.

```powershell
git clone https://github.com/rahulsehjal/autumn
cd autumn
cargo build --release
.\target\release\autumn.exe
```

- The first build downloads the crates, and the speech engine (9 MB) from the [releases of sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4). To build without the internet, put `sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-lib.tar.bz2` from there into a folder, and set `SHERPA_ONNX_ARCHIVE_DIR` to the full path of that folder.
- Four `.dll` files are put next to `autumn.exe`. She needs them.
- `python tools/pack.py --build` makes the zip of a release. Before that, save [the licences inside ONNX Runtime](https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/ThirdPartyNotices.txt) as `licences/onnxruntime-ThirdPartyNotices.txt`.
- An Autumn that you have built uses the same folder, `%USERPROFILE%\.wingman`, as one that you have downloaded.

## Testing

```powershell
cargo test --release --lib --bins      # no window, no sound, no internet
cargo check --release --examples
```

A few tests are marked `ignored`, because they open windows for some seconds. So that they cannot touch your own files, they only run with an empty home that has the file `.wingman\for-tests` in it:

```powershell
cargo test --release --bin autumn --no-run      # says where autumn-....exe is
$env:PATH = "$PWD\target\release;$env:PATH"
$env:USERPROFILE = "$env:TEMP\autumn-home"      # cargo does not work in this window of PowerShell from here on
New-Item -Force $env:USERPROFILE\.wingman\for-tests
.\target\release\deps\autumn-....exe --ignored --test-threads 1
```

[How it works](docs/HOW-IT-WORKS.md) says which file does what, and how to try out single parts.

## Style

- Look at the code around yours and write like that: plain, dense, early returns, no layers that nobody needs. We do not use `rustfmt`.
- Comments are short sentences in simple English, and say **why**.
- A new crate needs a very good reason. The same goes for everything that makes Autumn slower.
- What the user sees has very few words, only dark and light tones, and no underlines. Icons are from Reicon.
- New sentences that she says also belong into `src/tongue/english.txt` and into the lists of the other languages. A test tells you if one is missing.
- If the crates change, run `python tools/licences.py`.
- No keys, no names, no paths of your own PC and no recordings of anybody in what you send.
