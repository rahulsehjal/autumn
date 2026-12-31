# What Autumn is made with

Autumn herself is under the [MIT License](LICENSE). She stands on the work of many others. Thank you!

## In the program

| What | Licence | Its words |
|---|---|---|
| [Rust crates](licences/RUST-CRATES.md), 30 of them | MIT, or Apache 2.0 | [licences/RUST-CRATES.md](licences/RUST-CRATES.md) |
| The [Rust](https://www.rust-lang.org) standard library | MIT or Apache 2.0, with small parts under others | [Rust's own list](https://github.com/rust-lang/rust/blob/main/COPYRIGHT) |
| [loqui-g2p](https://github.com/Awakened-Labs/loqui) 0.4.0, shortened: turns English words into sounds | MIT, © 2026 Awakened Labs Inc. | [LICENSE](vendor/loqui-g2p/LICENSE), [NOTICE](vendor/loqui-g2p/NOTICE), [CHANGES](vendor/loqui-g2p/CHANGES.md) |
| ↳ the word lists and rules of [misaki](https://github.com/hexgrad/misaki) 0.9.4 | Apache 2.0 | [LICENSE](vendor/loqui-g2p/data/LICENSE-misaki-Apache-2.0) |
| ↳ rules of [spaCy](https://github.com/explosion/spaCy) | MIT, © ExplosionAI GmbH and others | [NOTICE](vendor/loqui-g2p/NOTICE) |
| ↳ a small [model](https://huggingface.co/PeterReid/graphemes_to_phonemes_en_us) by Peter Reid for unknown words | Apache 2.0 | [NOTICE](vendor/loqui-g2p/NOTICE) |
| [Plus Jakarta Sans](https://github.com/tokotype/PlusJakartaSans), the letters | SIL Open Font License 1.1 | [OFL](assets/PlusJakartaSans-OFL.txt) |
| [Reicon](https://reicon.dev), the icons | MIT, © 2025 REICON | [LICENSE](assets/Reicon-LICENSE.txt) |
| The few spoken words in `src/primers`, made with the voices of [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M). Nobody was recorded for them | Apache 2.0 | [licences/Apache-2.0.txt](licences/Apache-2.0.txt) |

## Beside the program

| What | Licence | Its words |
|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 2.0.4, which runs the models that hear and speak | Apache 2.0, with parts under MIT, BSD and MPL 2.0 | [licences/LIBRARIES.txt](licences/LIBRARIES.txt) |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) 1.28.2 | MIT, © Microsoft Corporation, with parts of others | [licences/LIBRARIES.txt](licences/LIBRARIES.txt) |

There is no code under the GPL in it. sherpa-onnx was linked with eSpeak NG (GPL 3.0) before its version 2.0, and is not any more.

## Downloaded when you ask for it

These models are not in this repository and not in the releases. Autumn gets them from Hugging Face, each at one fixed state and with a fixed checksum (see `src/packs.rs`).

| Model | What for | Licence | From |
|---|---|---|---|
| [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) by hexgrad | Voices | Apache 2.0 | [conversion](https://huggingface.co/csukuangfj/kokoro-multi-lang-v1_0) ¹ |
| [Nemotron Speech Streaming](https://huggingface.co/nvidia/nemotron-speech-streaming-en-0.6b) by NVIDIA | Hears English | [NVIDIA Open Model License](https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-open-model-license/) | [conversion](https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-speech-streaming-en-0.6b-560ms-int8-2026-04-25) ¹ |
| [Nemotron 3.5 ASR Streaming](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) by NVIDIA | Hears Hindi, Spanish, French | [OpenMDW 1.1](https://openmdw.ai/license/1-1/) | [conversion](https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11) ¹ |
| [IndicConformer](https://github.com/AI4Bharat/IndicConformerASR) by AI4Bharat | Hears Punjabi | MIT, the conversion Apache 2.0 | [conversion](https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx) |
| [Indic Tiny TTS](https://huggingface.co/sulabhkatiyar/indic-tiny-tts-punjabi) by Sulabh Katiyar | Speaks Punjabi | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | the same |
| [Vocos](https://github.com/gemelo-ai/vocos) | Is in Indic Tiny TTS | MIT | the same |

¹ The page of the conversion does not name a licence. The one of the original model is given here.

Licensed by NVIDIA Corporation under the NVIDIA Open Model License.

Credits that some of them ask for:

- **Kokoro** was trained, among others, with [Koniwa](https://github.com/koniwa/koniwa) (CC BY 3.0) and [SIWIS](https://datashare.ed.ac.uk/handle/10283/2353) (CC BY 4.0). Henry is a mix of its voices that Autumn makes on your PC.
- **Indic Tiny TTS** was trained with Rasa by AI4Bharat (CC BY 4.0). It builds on Matcha-TTS and Vocos.

## What you may add yourself

Autumn can start [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT) and use [Ollama](https://ollama.com) or [LM Studio](https://lmstudio.ai), if they are on your PC. She does not bring them or their models along.

## Names

ChatGPT and OpenAI, Claude and Anthropic, Gemini and Google, Grok, Windows and Microsoft, NVIDIA and all others belong to their owners, and so do their signs. They are named and shown only to say what Autumn works with.
