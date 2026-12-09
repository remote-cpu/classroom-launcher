# Stock Codex CLI on Windows

Use this pilot option on a private Windows account with remembered Classroom staff sign-in. Classroom checks your own VPS staging project and its read, write and inference permissions each time. The approved model is Claude Haiku 4.5. You must agree to send coding context to Claude and the project's model and funding must be available. OpenCode remains the classroom coding entry for students and when the CLI route is unavailable.

## Install the verified stock package

1. In **Windows Settings → System → About**, check **System type**. Download the matching complete `codex-package-…-pc-windows-msvc.tar.gz` from [OpenAI Codex 0.174.0](https://github.com/openai/codex/releases/tag/rust-v0.174.0).
2. In PowerShell, use `Get-FileHash -Algorithm SHA256 -LiteralPath 'C:\path\to\the\downloaded\package.tar.gz'`. Compare the result with [OpenAI's published release asset digests](https://github.com/openai/codex/releases/expanded_assets/rust-v0.174.0).

   | Windows | Filename | SHA-256 |
   | --- | --- | --- |
   | x64 | `codex-package-x86_64-pc-windows-msvc.tar.gz` | `046e192bf216ee99937a2fbfec376446a1aa3fc4983099e5f7b2f037c76b7bee` |
   | ARM64 | `codex-package-aarch64-pc-windows-msvc.tar.gz` | `14be25935b91298592df93b5396a534f4881abf9afea99fde44280fcd4ae909a` |

3. Extract the checked archive to `%LOCALAPPDATA%\TTA Stock Codex CLI\0.174.0` so `bin\codex.exe` and the accompanying `codex-resources` and `codex-path` directories are directly inside that folder. Use Windows' built-in archive extraction or `tar.exe -xf`. Keep Windows security settings in place. Classroom also checks the architecture-specific digest of the Codex EXE, the code-mode host, the command runner and sandbox setup EXE at launch.
4. Reopen Classroom. Sign in with your own enrolled Google account, select a granted staging project and its local folder, then choose **Open Codex CLI**. The terminal opens in that folder, with separate Codex storage for your Classroom seat and project. Your normal Codex account and chats stay in their existing profile. Closing the CLI ends the short-lived gateway session. Use a private device and sign out of Classroom before switching accounts.

This runs the stock Codex terminal interface. The upstream Windows `codex app <folder>` command prints the requested workspace path rather than opening that folder in Desktop, and this pilot has not verified a separate stock Desktop profile on Windows. [Codex CLI reference](https://developers.openai.com/codex/cli/reference#codex-app)
