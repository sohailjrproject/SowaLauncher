# Agent Studio — build your own AI agent

Standalone Windows app: create your own agents and chat with them, powered by a local model (Ollama). Not part of any other app.

- Create unlimited agents: name, emoji, model, personality/instructions (system prompt), creativity (temperature)
- Starter agents included: Helper 🤖, Coder 💻, Storyteller 📖
- Streaming chat, agents saved automatically
- Export/import agents as `.agent` files to share them

## Use
1. Install [Ollama](https://ollama.com), download a model: `ollama pull llama3.2`
2. Open Agent Studio, tap ↻ Models, build your agent, chat.

Build: `dotnet build -c Release` → `AgentStudio.exe`

## OpenCode alternative
Agent Studio 1.1: your custom agents get coding tools — list/read/search/write files and run commands in a project folder you pick, with permission prompts before writes/commands. Your agent, your model, your PC.
