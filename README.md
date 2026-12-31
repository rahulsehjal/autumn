<p align="center">
  <a href="../../releases/latest"><img src="docs/screenshots/hero.png" alt="Autumn, an AI voice assistant, plays a video on a Windows desktop after being asked by voice" width="880"></a>
</p>

<h1 align="center">Autumn: AI voice assistant for Windows</h1>

<p align="center">
  <b>Say it, and she does it on your PC.</b> She opens, clicks, types, scrolls and draws, in the programs that you already have.<br>
  Free, open source, and a <a href="#looking-for-a-skydive-alternative">Skydive alternative</a> that works with any AI, even one on your own PC.
</p>

<p align="center">
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/rahulsehjal/autumn?label=download&color=111110" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-111110" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/Windows-11-111110" alt="Windows 11">
  <img src="https://img.shields.io/badge/made%20with-Rust-111110" alt="Made with Rust">
</p>

<p align="center">
  <a href="../../releases/latest"><b>Download</b></a> ·
  <a href="docs/GUIDE.md">How to use her</a> ·
  <a href="docs/HOW-IT-WORKS.md">How it works</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="https://autumnbot.site">autumnbot.site</a> ·
  <a href="https://buymeacoffee.com/rahulsehjal">Buy Rahul a coffee</a>
</p>

---

Autumn is voice control for Windows with an AI behind it, a computer use agent that you talk to. A small **A** sits on your screen and listens. Just speak:

> "Open Chrome and play lofi music on YouTube."
>
> "Open Paint and draw a hut." … "Now make the roof red."
>
> "What's the weather in Berlin?"
>
> "Set a timer for ten minutes."
>
> "Show me where the export button is."

**She starts before you finish.** Chrome opens as soon as you have said "open Chrome", while you go on with your sentence. Searches, scrolling and the volume need not wait either. Clicking, writing, closing and sending always wait until you have finished. The most common orders need no AI at all.

**She has a pointer of her own**, so yours stays with you. "Stop" always stops her, and "no, make it blue" corrects her while she works.

| | |
|---|---|
| ![She starts while you are still talking](docs/screenshots/early.png) | ![She has a pointer of her own](docs/screenshots/pointer.png) |
| ![You choose the AI: a ChatGPT plan, a key, or a model on your PC](docs/screenshots/any-ai.png) | ![Her voices, humours and languages](docs/screenshots/voices.png) |
| ![She draws in Paint](docs/screenshots/drawing.png) | ![She finds buttons and writes checklists on your screen](docs/screenshots/screen.png) |

## What she can do

- **Use your PC for you**: open programs and websites, click, type, scroll, fill in forms, arrange windows, change the volume.
- **Search and answer**: she looks things up on the web, reads long pages, and tells you what matters.
- **Draw**: over a hundred things by heart, line by line in Paint, in black or in colour. The AI draws the rest.
- **Write on your screen**: she circles the button that you are looking for, and keeps checklists beside your work.
- **Remember**: notes about you, timers and reminders, all kept on your PC.
- **Speak your language**: English, Hindi, Punjabi, Spanish and French, with two voices and six kinds of humour.

## Install

**You need** Windows 11 (64 bits), a microphone, and about 1.5 GB of free space for English (about 1 GB of it is downloaded). Windows 10 may work, but nobody has tried it yet.

1. Get the zip from [Releases](../../releases/latest) and unpack all of it.
2. Open `autumn.exe`. A few steps lead you through the rest, and she asks before she downloads her voice and her ears.

Autumn is not signed yet, so Windows may say that it protected your PC. **More info**, **Run anyway** starts her. Every release names the SHA-256 of its zip, so that you can check first that it is the right one.

**Or build her yourself.** With [Rust](https://rustup.rs) 1.99 or newer and the C++ build tools of Visual Studio:

```powershell
git clone https://github.com/rahulsehjal/autumn
cd autumn
cargo build --release
.\target\release\autumn.exe
```

The first build also downloads the speech engine, 9 MB from the releases of sherpa-onnx.

## Who thinks for her

You choose, and you can change it at any time, even in the middle of a request.

| | You need | It costs |
|---|---|---|
| **Continue with ChatGPT** | ChatGPT Plus or Pro, and no key | nothing more. The limits of your plan count |
| **ChatGPT, Claude, Gemini, Grok, DeepSeek, Mistral, Groq, OpenRouter** | a key of that company | what the company takes for each request |
| **A model on your PC** (llama.cpp, Ollama, LM Studio) | a good graphics card to be quick | nothing, and what you say stays with you, except for what is looked up on the web |
| **Another server** that speaks like OpenAI's | its address | |

Autumn finds what you mean on the screen, checks every step and does not believe an AI that only says it is done. So small models get far with her as well.

## Voice, language, humour

- **Two voices**: a warm woman and a calm British man.
- **Five languages**: English, Hindi, Punjabi, Spanish, French.
- **Six humours**: Classic, Professional, Butler, Sarcastic, Hype, Unhinged.

Or no voice at all: she can answer in text only, and **Ctrl+Shift+Space** lets you type.

## Looking for a Skydive alternative?

Skydive is OpenAI's way to control a computer by voice, in the ChatGPT desktop app for Mac and Windows, for people with one of its larger plans. Autumn is an independent take on the same idea, for Windows 11. This is what you get with her:

- **Any AI.** ChatGPT Plus or Pro, a key of eight companies, or a model on your own PC with Ollama, LM Studio or llama.cpp.
- **Free.** The app costs nothing. You only pay your AI company, if you use one.
- **Open.** Every line of the code is here, under the MIT License.
- **She talks back**, in five languages, or only writes, as you like.
- **Your voice stays on your PC.** It is turned into words there, and the sound is never sent.

## Safe and private

- She asks before she deletes, sends, buys, installs or runs a command. Only a click says yes, never a voice in the room.
- She never types into password boxes.
- Your voice is turned into words on your PC. The sound is never saved and never sent.
- What you ask, and what is in the window in front, goes only to the AI that you chose. With a model on your PC it stays there. What she searches or opens on the web goes to that website.
- No account with us, no server, no statistics. Your keys are kept by Windows.

The microphone is open while she runs. "Stop listening" closes it. All of it is in the [privacy policy](PRIVACY.md).

## What she cannot do

- She makes mistakes, and her checks cannot catch everything. Watch her while she works.
- Some programs tell Windows nothing about their buttons. There she has to read the picture of the window, which is slower and less exact.
- She hears one language at a time. Small models know English best.
- She runs only on Windows, on processors with x64.

## Help

Tell us [what went wrong or what is missing](../../issues). If you grew up with Hindi, Punjabi, Spanish or French, tell us what sounds odd. If you write code, begin with [CONTRIBUTING.md](CONTRIBUTING.md). Holes in the security: please [in private](SECURITY.md). For everything else: [contact@autumnbot.site](mailto:contact@autumnbot.site).

Do you like her? [Buy Rahul a coffee](https://buymeacoffee.com/rahulsehjal).

## Thanks and licence

Made by **Rahul Sehjal**, [rahulsehjal.com](https://rahulsehjal.com). [MIT License](LICENSE).

She hears and speaks with [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M), Nemotron by NVIDIA, and IndicConformer and Rasa by AI4Bharat. Everything that she is made with, and its licences: [THIRD-PARTY.md](THIRD-PARTY.md).

Autumn is an independent project. It does not belong to OpenAI, Anthropic, Google, Microsoft or any other company named here, and none of them has checked or approved it. (In the code she is still called by her first name, Wingman.)
