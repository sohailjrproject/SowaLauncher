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

## Agent mode (OpenCode-style)
LocalChat 2.0 is a local coding agent: pick a project folder and a tool-capable model
(`qwen2.5-coder`, `llama3.1`, `mistral-nemo`), then ask it to explain/fix/build code.
Tools: `list_files`, `read_file`, `search_files`, `write_file`, `run_command`.
Writes and commands always ask permission first, and file access is locked to the project folder.
Commands: `/clear`, `/models`, `/help`.
