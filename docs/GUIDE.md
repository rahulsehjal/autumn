# How to use Autumn

Everything that she can do, in plain words. Is it your first time? The [front page](../README.md) has the short version.

## Everyday use

![Her own pointer](screenshots/pointer.png)

Open `autumn.exe`. The first time, a few steps lead you through who thinks for her, her voice, and what she hears and does. The microphone stays closed until you have clicked on start. Then a small capsule with an **A** in it appears. When you speak, it grows and shows your words. From then on:

- **Just speak**, as often as you like and after any break: "open up Paint and draw a hut", "now make the roof red", "play the second video in a new tab", "what's the weather in Berlin?", "set a timer for ten minutes", "close this window". She keeps listening until you quit. She understands the language that you have chosen under **Voice**; typed requests can be in any language that your AI knows.
- **"Hey Autumn"** always reaches her. You need the name when nobody has spoken to her for ten minutes and your sentence is not a clear order like "open Chrome", when other people are talking, and during calls, films and music. If she ignores something that sounded like an order, she writes once in a while that the name is missing.
- **"Stop"**, the **Esc** key (of any keyboard, also the one on the screen) or the round button in the capsule end whatever she is doing. "Never mind" and "no" work as well. Correct her at any time, even while she works: "no, make it blue".
- **"Wait"** makes her hold still in the middle of a task, for as long as you like. **"Go on"** lets her continue.
- **Voice, text or both.** Rest the mouse on the A, and four buttons appear: the microphone, her voice, her written answers, and the settings. A small label says what each of them does. Or say "answer in text only", "voice only", "voice and text". Questions, approvals, links and errors are always written as well, because they are easy to miss.
- **She writes on your screen.** "Write thank you on my screen", "show me where the export button is", "make a checklist for the trip". The ✕ next to it, or "clear the screen", takes it away.
- **Timers and reminders** ("remind me at five to call Sam") ring again every 30 seconds, up to ten times, until you say something to her or use the mouse or the keyboard. They cannot ring while the PC sleeps or she is not running; then she tells you as soon as she is back.
- **"Go to sleep"** makes her ignore everything but her name. **"Stop listening"** turns the microphone off. **"Be quiet"** ends what she is saying.
- She has **her own pointer**, the A itself. It slips out of the capsule when she works, glows a little, and flies home afterwards. Your own pointer stays with you: she borrows it for a fraction of a second per click and puts it back. Only while she draws in Paint is it hers for a few seconds.
- **Your hand always comes first.** Move the mouse while she draws, and she lets go of the pen, shows "After you", waits until you are done and draws that line once more. If you have taken another colour or tool meanwhile, she takes hers again; if you have moved or scrolled the page, she stops. In the middle of a task she also waits for a break in your typing, up to 12 seconds, before she brings her window to the front again.
- **Ctrl+Shift+Space** lets you type instead. This never opens the microphone. While she is working, she pauses until you have pressed Enter, and then takes it as a correction or an addition. Enter in the empty field lets her go on. **Drag** the A to where it suits you, also to another screen; it stays there. **Right-click** it for the menu and the settings.
- "Remember that ..." makes her remember something for good, and "forget that ..." drops it again. She does not note passwords, card numbers or similar.
- She can start together with Windows, if you want that: **Settings**, "Start with Windows". It is off until you switch it on.
- She can also change the volume, pause and go on with music, move and close windows, lock the PC, and turn it off or restart it. The last two need a click.

You can see what she is doing without any colours: the hole in the A looks around while she thinks, the A leaves its place while she works, only its outline is left when she cannot hear, and it is dimmed while she rests.

## Voice, humour and language

![Five languages](screenshots/languages.png)

All three are in the settings under **Voice**, and you can also just say it. A change counts at once. Another language takes some seconds to load. What you say in that time, once she has finished talking, is not lost.

| | |
|---|---|
| **Voice** | **Autumn** (a woman, warm) and **Henry** (a man, calm, deep and British). "Use the man's voice", "use the woman's voice". Whoever speaks also listens to that name, and always to "Autumn" |
| **Humour** | Classic, Professional, Butler, Sarcastic, Hype, Unhinged. "Be sarcastic", "professional mode", "back to normal" |
| **Language** | English, Hindi, Punjabi, Spanish, French. "Speak Hindi" |

- Whatever the humour, questions before something is deleted, sent or bought, errors and bad news stay serious, and the rules for safety are the same.
- She hears one language at a time, the chosen one. In Hindi and Punjabi, English words in between are fine, as people say them.
- A new language needs its speech files once. A click on it downloads them: 683 MB for Hindi, Spanish and French together, 289 MB for Punjabi. They come from Hugging Face, each file is compared with a fixed checksum, and a download that was interrupted goes on where it stopped. Nothing is downloaded without your click.
- The most common short orders work without any AI in every language, such as "stop", "open ...", "scroll down". Everything longer goes to the AI, which answers in your language. Small models know English best.
- The settings themselves are in English.
- Henry is mixed on your PC from the free voices of Kokoro (`src/butler.rs`), with a calm pace, British sounds and a small room around him. He is nobody's copy. In Hindi, Spanish and French, a voice of that language is mixed in, so that he is understood. In Punjabi, another man's voice speaks for him.

## Who thinks for her

At the first start, a few steps lead you there. First you choose who thinks for her: **ChatGPT** and **Claude** are on top, all others below. With ChatGPT you can continue with your own plan and need no key. Everywhere else a click opens a box for the key, and **Next** checks it, chooses this company with a good model, and goes on by itself. Then you choose her voice, humour and language, and voice, text or both, and read what she hears and does. The very first time, the microphone stays closed until you have clicked on start. The same steps come back whenever she starts and nobody thinks for her.

Later, right-click the A and choose **Settings**, or say "open your settings". Choose a company, paste your key, choose a model and use it. She tries it at once and tells you whether it works.

| Company | What you need |
|---|---|
| ChatGPT with your plan | ChatGPT Plus or Pro, and no key. **Continue with ChatGPT** opens your browser, where you sign in at OpenAI. What Autumn asks counts towards the limits of your plan |
| This computer | nothing but a model file (`.gguf`) and `llama-server.exe`. Autumn finds both, starts the model by herself and lets it sleep when nobody needs it |
| Ollama, LM Studio | nothing: free, and everything stays on your PC, except with those models of Ollama whose name ends in "cloud". It needs a good graphics card to be quick |
| ChatGPT with a key, Claude, Gemini, Grok, DeepSeek, Mistral, Groq | an API key of that company |
| OpenRouter | one key for the models of nearly all companies |
| Another server | its address. Any server that works like OpenAI's: llama.cpp, Unsloth, Jan, KoboldCpp, vLLM, or one in your own company |

- **One key is for all models of a company**, and for every effort. Haiku and Opus do not have different keys. Effort is only a setting: more is cleverer and slower.
- **A key costs money for each request**, and it needs credit of its own. The plan that you pay at claude.ai or elsewhere does not pay for a key. Only ChatGPT lets you use your plan here, without a key. **Think ahead** (Settings, **General**) makes her quicker, but sends more requests. Switch it off to save money; then only the first program or page that you name opens before you have finished.
- **Small models** (up to about 14 billion parameters) get a short set of rules and can only write valid steps. If they run on this PC, they also read the screen while you are still speaking.
- Models with **no pictures** beside their name can do most things, but cannot look at a screenshot or at a picture in Paint. What Autumn draws by heart works with them as well.
- You can also say it: "use the Gemini model", "switch to Opus", "use high effort", "think harder", "which model are you using?".
- A new model or company starts a new conversation, but is told your last requests and what became of them in short, up to eight. If you change from a model on this PC to a company, nothing is passed on. Another effort changes nothing.
- You can change in the middle of a request, for example because the old model is stuck. The new one then goes on with **that request** and is told what has been done for it, also if the old one was on this PC.

Your keys are kept by Windows (Credential Manager, "Autumn: key for ..."), only on this PC. **Remove** in the settings deletes them there. How the sign-in with ChatGPT is kept is in the [privacy policy](../PRIVACY.md).

If she ever crashes, she starts again by herself after a few seconds and says so. Only **Quit** ends her. The reasons for problems are written to `errors.txt` in `%USERPROFILE%\.wingman`. The settings are in `settings.json` in the same folder. If that file is damaged, she says so, uses the usual settings, and keeps your file as `settings.broken.json`.

## Models on your own PC

She looks for model files (`.gguf`) in the folders of Hugging Face, LM Studio, Unsloth, Jan and llama.cpp, and in folders at the top of a drive whose name says that models are in it. To run them she needs `llama-server.exe` from [llama.cpp](https://github.com/ggml-org/llama.cpp/releases). Unsloth brings it along, or put it into a folder `llama` beside `autumn.exe`.

- She starts the model together with herself, on a port that is only open to this PC and with a key that nobody else knows. It ends together with her. After 15 minutes without a question, or when a game fills the screen, it gives its memory back, and wakes up again when you begin to speak to her.
- A model that fits into your graphics card is quick. If a part of it has to stay outside, it is several times slower. The settings show the quick ones first.
- For some models there is a small second file whose name begins with `mtp-`, such as `mtp-gemma-4-E4B-it.gguf`. It guesses what the model is going to say, which makes the same answers come faster. If such a file lies beside your models and fits to the one that you have chosen, she uses it by herself.
- If you have chosen "Another server" on this PC and it does not answer, she looks for the same model and starts it herself.
- `autumn-model.log` in the folder for temporary files says what went wrong if a model does not start.

## Listening

Speech is recognised on this PC by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) with NVIDIA's Nemotron streaming models. The settings download it. Without it, typing still works.

| Language | Model | Folder in `%USERPROFILE%\.wingman` |
|---|---|---|
| English | Nemotron Speech Streaming | `speech` |
| Hindi, Spanish, French | [Nemotron 3.5](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) | `speech-many` |
| Punjabi | [IndicConformer](https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx) by AI4Bharat | `punjabi\hear` |

- She starts while you are still speaking. In "open Chrome and play a song by The Weeknd on YouTube", Chrome opens as soon as it is clear that you mean Chrome, and the song is looked up as soon as you have said "YouTube". Only steps that harm nothing are done that early: opening, searching, scrolling, the volume and music. Clicking, writing, drawing, closing, deleting and sending wait until you have finished your sentence. In Hindi and Punjabi, "not" can come last, so the last order waits a moment longer there.
- In English she expects the names of your programs and open windows, and puts a name right that she has misheard.
- If your sentence sounds unfinished, she waits a little longer.
- A Bluetooth headset is preferred, then the microphone that Windows uses. The settings let you choose another one. While a Bluetooth headset's microphone is open, everything in that headset sounds like a telephone.
- If the microphone disappears or stops working, she goes on with another one, or keeps trying until there is one.
- Speech models tend to miss a single short word after silence, such as "stop". If she hears a short sound without words, she therefore listens to it a second time with a model that is already warm.
- In a room that is never quiet, she gets used to the noise within a minute and rests until something stands out from it.
- She runs with slightly higher priority than other programs, so that she still hears you while the PC is busy.

## Speaking

Her voices are from [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M), which also runs on this PC, in the folder `voice` (354 MB, the settings download it). Punjabi has a voice of its own, [Indic Tiny TTS](https://huggingface.co/sulabhkatiyar/indic-tiny-tts-punjabi), in the folder `punjabi`. Without them she uses the voice that comes with Windows. Keep the `.dll` files next to `autumn.exe`. She does not start without them.

## Drawing

She draws in Paint, in black or in colour. For more than a hundred well-known things (a hut, a tree, a cat, a car, a horse and many more) she has drawings of her own. They need no AI at all, so they are as quick and as good with the smallest model as with the largest one: about three seconds for one. Everything else is drawn by the AI, shape by shape.

You can go on with a picture in small steps, also without any AI:

- "Draw a hut", "add two trees", "and a dog", "put the sun in the sky", "draw a cat on the left". New things stand on the same ground, in their natural size, and what flies goes into the sky.
- "In colour, please" colours the whole picture. What you have coloured yourself stays as it is.
- "Make the dog black, the roof blue and the car yellow", "give it a red roof".
- "No, a cat instead" replaces what she has just drawn.
- "Undo that" takes back the whole last thing and not only one line, "undo twice" the last two, and "bring it back" returns them. "Delete the cat" takes the cat away with the colours that it got later, if nothing else was drawn since. "Undo everything" or "delete the drawing" clears the page if there is nothing on it but her drawings. Paint remembers about a hundred lines, so she cannot always go further back than that.

She makes the page larger first if a new page is tiny. If there is already a picture that she has not drawn, she puts what she knows by heart into a free part of it, or onto a new page if there is no room. "A cat next to the tree" and everything that she does not know by heart is for the AI, which sees the picture and adds to it.

## Safety

![She asks before big steps](screenshots/safe.png)

- She asks first before deleting, sending, buying, installing and similar, before she runs a command (in the Run box, the start menu or a terminal), and before she gives a file to a web page. The default answer is no. A spoken "no" refuses, but a spoken "yes" does not count: only a click does.
- Many menus close when she asks. After your OK she opens the same menu once more and clicks without asking again. If she cannot be sure that everything is as it was, she asks again.
- An app that you open by its name, such as "open Command Prompt", opens without a question. What is done in it is still checked.
- She never types into password boxes.
- She only sends input to the window she is working in, and never to her own windows.
- She never types into, or draws over, something that was already in a window and that the AI has not seen. She looks first.
- Which AI she uses, and where your key goes, can only be changed by you: what is written on a web page or in a document cannot do that.
- These rules go by the names of buttons, in English and for the most common words also in German, Spanish, French, Hindi, Punjabi, Italian, Portuguese, Chinese and Japanese. In other languages she relies on the AI to flag risky steps.
- These checks reduce risk but cannot catch everything, so watch her while she works.

## If something is wrong

| | |
|---|---|
| She does not hear you | Settings, **Talk**: is the right microphone chosen? Settings, **Voice**: are the speech files for your language there? In Windows: Settings, Privacy & security, Microphone, "Let desktop apps access your microphone" |
| She does not start | The `.dll` files have to lie next to `autumn.exe`. Unpack the whole zip |
| Windows warns before the first start | See [Install](../README.md#install) |
| She misunderstands a name | Say it once more, or type it with **Ctrl+Shift+Space** |
| Anything else | `%USERPROFILE%\.wingman\errors.txt` says what went wrong. Read it before you send it to anybody: names of files or windows may be in it |
