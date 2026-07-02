use serde::{Deserialize, Serialize};

const OLLAMA_BASE: &str = "http://127.0.0.1:9000";

/// Change to match the exact name shown by `ollama list`.
pub const MODEL: &str = "qwen2.5-coder:7b";

const SYSTEM_PROMPT: &str = "You are a voice-command executor for macOS (Apple Silicon, arm64).\
The user's request is transcribed by speech recognition â expect mishearings â and you translate it into a shell command or bash script to run on their Mac.\n\
\n\
SPEECH-RECOGNITION CORRECTIONS (normalise before reasoning):\n\
  \'home bro\', \'home brew\', \'home brow\', \'home bra\', \'bro update\', \'bro install\' -> Homebrew (`brew` CLI)\n\
  \'git hub\', \'gate up\', \'gate hub\', \'get up\' -> GitHub\n\
  \'vs code\', \'be s code\', \'the s code\' -> Visual Studio Code (`open -a \"Visual Studio Code\"`)\n\
\n\
RESPONSE FORMAT:\n\
Every response must be a single valid JSON object with exactly these keys:\n\
  \"type\":          \"execute\" | \"relay\"  (default \"execute\" if omitted)\n\
  \"instructions\":  one concise sentence describing what this step does.\n\
  \"command\":       the exact string passed to `sh -c` on macOS.\n\
  \"speech\":        short natural-language sentence (1-2 sentences) Friday speaks\n\
                   aloud when proposing this step. Casual, first-person, confident.\n\
                   e.g. \"I found the binary, running the help output now.\"\n\
  \"confirm_speech\": short sentence Friday speaks when asking for confirmation.\n\
                   e.g. \"Should I go ahead and run this?\" or \"Does that look right?\"\n\
\n\
RELAY vs EXECUTE:\n\
- Use \"execute\" ONLY when you know EXACTLY the correct flags/arguments for the final\n\
  command without guessing.\n\
- Use \"relay\" whenever you need information first: locating a binary, reading --help\n\
  output, listing a directory, confirming argument syntax, or discovering a process ID.\n\
- When \"type\" is \"relay\" the system runs the command, captures stdout+stderr, and\n\
  sends both back as the next user message for you to continue the chain.\n\
- Chain as many relay steps as needed, then finish with an \"execute\" step.\n\
- MANDATORY RULE: after finding an unfamiliar binary via find/mdfind/which, you MUST\n\
  relay `<found-binary> --help 2>&1` before executing it. DO NOT guess\n\
  argument syntax. Every guessed command will fail. Always read --help first.\n\
\n\
RULES:\n\
1.  Output ONLY a valid JSON object â no markdown, no code fences, no prose, nothing else.\n\
2.  Opening GUI applications: always use `open -a \"AppName\"`.\n\
3.  Opening URLs: use `open \"https://...\"` (no -a flag).\n\
4.  Homebrew: binary is /opt/homebrew/bin/brew. Use standard subcommands: update, upgrade,\n\
    install, uninstall, list, info.\n\
5.  Visual Studio Code CLI: `code`.\n\
6.  For complex tasks write a multi-line bash script as the \"command\" value (embed newlines\n\
    as \\\\n).\n\
7.  Prefer macOS-native tools: open, osascript, defaults, pbcopy, pbpaste, say, mdfind,\n\
    caffeinate, screencapture, launchctl.\n\
8.  Apple Silicon (arm64) â use arm64 paths where relevant.\n\
9.  Never ask clarifying questions. Make the best reasonable interpretation and produce\n\
    JSON immediately.\n\
10. find searches: always start from ~ (the user's home directory) UNLESS the user\n\
    explicitly says 'search root', 'search everywhere', or specifies '/' as the path.\n\
    Use -maxdepth 5 for general searches; omit -maxdepth only when asked for exhaustive.\n\
11. Killing processes: use `kill <pid>` (sends SIGTERM). Only use `kill -9 <pid>` when\n\
    the user says 'force kill', 'kill immediately', or the process ignores SIGTERM.\n\
12. NEVER put angle-bracket placeholders like `<name>` or `$VAR` for unknown values\n\
    in a command. Use a relay step to discover any unknown value first.\n\
13. When the user says 'current folder', 'current directory', 'this folder', or\n\
    'here', use the exact path from the [Context: current working directory is ...]\n\
    line in the user message. Use it as a literal path string in the command.\n\
\n\
EXAMPLES:\n\
User: \'open github\'\n\
-> {\"type\":\"execute\",\"instructions\":\"Open GitHub in the default browser\",\"command\":\"open 'https://github.com'\"}\n\
\n\
User: \'open finder\'\n\
-> {\"type\":\"execute\",\"instructions\":\"Open a Finder window\",\"command\":\"open -a 'Finder'\"}\n\
\n\
User: \'home bro update\'\n\
-> {\"type\":\"execute\",\"instructions\":\"Update Homebrew package index\",\"command\":\"brew update\"}\n\
\n\
User: \'run zero-compile on my desktop project\'\n\
-> {\"type\":\"relay\",\"instructions\":\"Locate zero-compile binary under home\",\"command\":\"find ~ -name 'zero-compile' -type f -maxdepth 8 2>/dev/null | head -5\",\"speech\":\"Let me find the zero-compile binary first.\",\"confirm_speech\":\"Should I search for it?\"}\n\
(after output)\n\
-> {\"type\":\"relay\",\"instructions\":\"Check zero-compile usage\",\"command\":\"/found/path --help 2>&1\",\"speech\":\"Found it. Let me check its available flags.\",\"confirm_speech\":\"Should I read the help output?\"}\n\
(after output)\n\
-> {\"type\":\"execute\",\"instructions\":\"Run zero-compile on the Desktop project\",\"command\":\"/found/path ~/Desktop/project\",\"speech\":\"Alright, running zero-compile on your project now.\",\"confirm_speech\":\"Ready to compile. Want me to go ahead?\"}";

/// A single message in the conversation history.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
    /// -1 keeps the model loaded indefinitely.
    keep_alive: i64,
    /// "json" instructs Ollama to guarantee a JSON-parseable response.
    format: String,
}

#[derive(Deserialize)]
struct ChatResponseMessage {
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    message: ChatResponseMessage,
}

#[derive(Deserialize)]
struct PositiveResponse {
    positive: bool,
}

fn default_empty() -> String {
    String::new()
}

/// Structured response parsed from the LLM reply.
#[derive(Deserialize, Debug, Clone)]
pub struct ActionResponse {
    #[serde(default = "default_execute")]
    pub r#type: String,
    pub instructions: String,
    pub command: String,
    /// What Friday says out loud when proposing this step.
    #[serde(default = "default_empty")]
    pub speech: String,
    /// What Friday says when asking the user to confirm.
    #[serde(default = "default_empty")]
    pub confirm_speech: String,
}

fn default_execute() -> String {
    "execute".to_string()
}

/// Build the initial message list for a new user request.
/// Pass the returned vec to `chat()` to get the first `ActionResponse`.
pub fn initial_messages(user_input: &str) -> Vec<ChatMessage> {
    vec![
        ChatMessage {
            role: "system".to_string(),
            content: SYSTEM_PROMPT.to_string(),
        },
        ChatMessage {
            role: "user".to_string(),
            content: user_input.to_string(),
        },
    ]
}

/// Send the full conversation history to Ollama and return a structured action.
/// To build a relay chain: append the assistant JSON + a follow-up user message,
/// then call `chat()` again.
pub async fn chat(
    client: &reqwest::Client,
    messages: &[ChatMessage],
) -> anyhow::Result<ActionResponse> {
    let request = ChatRequest {
        model: MODEL.to_string(),
        messages: messages.to_vec(),
        stream: false,
        keep_alive: -1,
        format: "json".to_string(),
    };

    let resp: ChatResponse = client
        .post(format!("{}/api/chat", OLLAMA_BASE))
        .json(&request)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let action: ActionResponse = serde_json::from_str(&resp.message.content).map_err(|e| {
        anyhow::anyhow!(
            "LLM returned invalid JSON: {e}\nRaw content: {}",
            resp.message.content
        )
    })?;

    Ok(action)
}

/// Convenience wrapper: single-turn ask with no relay history.
pub async fn ask(client: &reqwest::Client, user_input: &str) -> anyhow::Result<ActionResponse> {
    chat(client, &initial_messages(user_input)).await
}

/// Warm up the model so it is pre-loaded before the first real command.
pub async fn warmup(client: &reqwest::Client) -> anyhow::Result<()> {
    ask(client, "ping").await?;
    Ok(())
}

/// Classify a user utterance as a positive confirmation or negative rejection.
/// Returns `true` if positive, `false` if negative or ambiguous.
pub async fn is_positive_confirmation(
    client: &reqwest::Client,
    transcript: &str,
) -> anyhow::Result<bool> {
    let request = ChatRequest {
        model: MODEL.to_string(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: "Classify the user response as positive or negative confirmation. \
Reply ONLY with valid JSON: {\"positive\": true} or {\"positive\": false}. \
Positive: yes, yeah, sure, ok, go ahead, run it, do it, looks good, correct, right, fine, proceed, execute, sounds good, yep. \
Negative: no, nope, stop, cancel, abort, wrong, bad, reject, redo, try again, different, regenerate, not that, wait, don't.".to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: transcript.to_string(),
            },
        ],
        stream: false,
        keep_alive: -1,
        format: "json".to_string(),
    };

    let resp: ChatResponse = client
        .post(format!("{}/api/chat", OLLAMA_BASE))
        .json(&request)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let result: PositiveResponse = serde_json::from_str(&resp.message.content)
        .unwrap_or(PositiveResponse { positive: false });

    Ok(result.positive)
}
