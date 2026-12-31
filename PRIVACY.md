# Privacy policy

For Autumn, the voice assistant for Windows by Rahul Sehjal. Last changed on 31 December 2026, for version 1.5.

**In short:** Autumn has no server and no account of her own, shows no advertisements and counts nothing. We, the makers of Autumn, get nothing from you. Your voice is turned into words on your PC. What you ask goes to the AI that **you** choose, or stays on your PC if that AI runs there. Only what is searched or opened on the web goes to that website.

## The microphone

- It stays open while Autumn runs, because she waits for you to speak. It is closed until you click on start the first time, while the PC is locked, and after "stop listening" or a click on the microphone.
- The sound is turned into words on your PC. It is never saved and never sent.
- What she takes for a request is then treated like something typed: it goes to your AI and into the history on your PC. She tries to ignore what people say to each other, but she can be wrong. Say "go to sleep" or "stop listening" when it matters, and tell others in the room that she listens.

## What goes to the AI that you choose

Autumn sends it straight from your PC to that company, over an encrypted connection. Which one it is stands in the settings.

| What | When |
|---|---|
| Your request, the date and time, the last requests in short, running timers | With what you ask. If **Think ahead** is on (Settings, **General**; it is on at first), already at a short pause in your sentence, even if you then say something else |
| The names of open windows, and the names, texts and field contents that are visible in the window in front | The same |
| That you have spoken, if you did not type. For a name that she may have misheard, up to two names of your programs, windows or well-known websites that sound like it. If the AI wants to open a program that is not there, up to eight installed ones with a similar name | With your request, or while she works on it |
| What she has noted about you | At the start of a conversation |
| A picture of the window in front | If the AI needs one, or if the window says nothing about itself. A picture on the page in Paint always goes along |
| A picture of all screens | Only if you ask about your screens |
| The text of a whole page or document | If you ask her to read it, or if your request needs it |
| Your key, or the proof that you are signed in | With every request, and only to the company that it belongs to |

- What is in a password box is never read. Most keys of AI companies and of websites for programmers are recognised, and taken out of the text of a window or page before it is sent. Other secrets are not recognised, and in a picture nothing can be taken out. So close such a window before you ask something.
- The names of your programs and open windows also help her to hear better in English. That happens on your PC. The list of your programs is never sent as a whole.
- **Clear orders** such as "open Chrome" or "scroll down" are done without any AI, and send nothing to one.
- **With a model on your PC** (This computer, Ollama, LM Studio) nothing of this leaves it. The exceptions are models of Ollama whose name ends in "cloud", and what is looked up on the web.
- What a company does with it, and how long it keeps it, is in its own privacy policy: [OpenAI](https://openai.com/policies/privacy-policy/), [Anthropic](https://www.anthropic.com/legal/privacy), [Google](https://policies.google.com/privacy), [xAI](https://x.ai/legal/privacy-policy), [OpenRouter](https://openrouter.ai/privacy), [DeepSeek](https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy.html), [Mistral](https://legal.mistral.ai/terms/privacy-policy), [Groq](https://groq.com/privacy-policy). Google may use what it gets with a free key to improve its products. Autumn asks OpenAI and Google not to store her requests for later use. Whether they follow that is up to them.

## Signing in with ChatGPT

If you choose **Continue with ChatGPT**, your browser opens a page of OpenAI. You sign in there, and Autumn never sees your password. OpenAI then gives her a pass with which your ChatGPT plan pays for her requests. It also tells her the name and the email address of your account, so that she can show who is signed in. Autumn cannot see your chats in ChatGPT.

The pass, the address and a random number for this PC lie in the file `chatgpt.bin` (see below), encrypted by Windows for your login. **Sign out** in the settings deletes the pass and the address, and tells OpenAI that the pass is no longer valid. A random number for this PC, and the numbers that OpenAI has given to your account and to this Autumn, stay in the file until you delete it.

## What else goes to the internet

- **Searching.** Some models search the web themselves, at their company. For the others, Autumn opens your question as a Google search in your browser and reads the results. If you say "search for ..." or "play ... on YouTube", she opens that search in your browser without any AI. If **Think ahead** is on, she does it as soon as it is clear what you mean, even before your sentence is over. Google, YouTube and the pages that are opened then see what they see whenever you use your browser.
- **Pages and apps** that you ask her to open.
- **Speech files and voices**, once, from [Hugging Face](https://huggingface.co/privacy), after you have clicked on a download. Hugging Face sees your internet address, as every website does.
- **The lists of models**, from the company that you look at in the settings.

There is nothing else: no statistics, no reports of crashes, no search for updates.

## What stays on your PC

In the folder `%USERPROFILE%\.wingman`:

| | |
|---|---|
| `history.txt` | Your requests and every step, **including text that she has typed for you**. When it gets longer than about a million letters, the older half is deleted |
| `memory.txt` | What you asked her to remember |
| `settings.json`, `timers.json` | Your settings and running timers |
| `chatgpt.bin` | The sign-in with ChatGPT, encrypted |
| `errors.txt` | What went wrong. Names of files or windows can be in it. Nobody gets it unless you send it |
| `voice`, `speech`, `speech-many`, `punjabi` | The voices and speech files, and ready recordings of what **she** often says |

Except for `chatgpt.bin`, these are plain files that other programs of your Windows user can read. Your keys are not among them: Windows keeps them encrypted in its Credential Manager, under "Autumn: key for ...". If Autumn runs a model herself, a log of it lies in the folder for temporary files (`autumn-model….log`). Her pictures of the screen are never saved.

## How to delete it

- Notes and history: Settings, **Memory**.
- Keys and the sign-in: Settings, **Model**, **Remove** or **Sign out**.
- Everything: quit Autumn, then delete the folder `%USERPROFILE%\.wingman`, the entries "Autumn: key for ..." in the Credential Manager, and the program. If she starts with Windows, switch that off in the settings first.
- What a company has got from you: ask that company. We do not have it and cannot delete it.

## Children

Autumn is not made for children, and most AI companies ask for a certain age. We know nothing about who uses Autumn.

## Changes and questions

If this page changes, the new one is here, and the [history of this file](../../commits/main/PRIVACY.md) shows what is different. Questions: open an issue in this repository (it is public, so please write nothing private there), or write to [contact@autumnbot.site](mailto:contact@autumnbot.site).
