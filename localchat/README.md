# LocalChat — chat with local AI models

A desktop chat app (like ChatGPT/Muse UI) that talks to AI models running **on your own PC**. Nothing leaves your computer, no account, no internet needed after models download.

## Use it
1. Install [Ollama](https://ollama.com) (easiest) or LM Studio.
2. Download a model: `ollama pull llama3.2`
3. Open LocalChat, tap **↻ Models**, pick your model, chat. Replies stream in live.

- Ollama address: `http://localhost:11434` (default)
- LM Studio address: `http://localhost:1234` (start its local server first)
- Starter models for modest PCs: `llama3.2`, `phi3`, `qwen2.5:3b`, `mistral`

## Build
`dotnet build -c Release` → single `LocalChat.exe` (.NET Framework 4.8, Windows).
