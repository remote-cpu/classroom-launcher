# Classroom Codex setup

For Classroom 0.1.7, use the [in-app setup and first project](../README.md#one-download-pilot-017) on Windows and Mac.

## Archived 0.1.6 Windows CLI pilot

Use a private Windows account and remember your own enrolled Classroom Google sign-in. Classroom checks your own staging project for read, edit and inference permission each time you launch. A missing grant or unavailable model stops the launch. OpenCode remains available for the projects you are already allowed to use.

- **Student** uses TTA Student Local (Qwen on the private TTA VPS). Prompts and selected tool output reach that VPS. Student Codex does not use Claude or any hosted model.
- **Staff** uses the existing Classroom Claude route if the project and funding are eligible. Classroom asks before sending coding context to Claude.

Codex reads and edits your selected local folder. Sending files to the staging workspace is a separate, explicit Classroom action.

## Install the verified stock package

1. In **Windows Settings → System → About**, check **System type**. Download the matching complete `codex-package-…-pc-windows-msvc.tar.gz` from [OpenAI Codex 0.174.0](https://github.com/openai/codex/releases/tag/rust-v0.174.0).
2. In PowerShell, use `Get-FileHash -Algorithm SHA256 -LiteralPath 'C:\path\to\the\downloaded\package.tar.gz'`. Compare the result with [OpenAI's published release asset digests](https://github.com/openai/codex/releases/expanded_assets/rust-v0.174.0).

   | Windows | Filename | SHA-256 |
   | --- | --- | --- |
   | x64 | `codex-package-x86_64-pc-windows-msvc.tar.gz` | `046e192bf216ee99937a2fbfec376446a1aa3fc4983099e5f7b2f037c76b7bee` |
   | ARM64 | `codex-package-aarch64-pc-windows-msvc.tar.gz` | `14be25935b91298592df93b5396a534f4881abf9afea99fde44280fcd4ae909a` |

3. Extract the checked archive to `%LOCALAPPDATA%\TTA Stock Codex CLI\0.174.0` so `bin\codex.exe` and the accompanying `codex-resources` and `codex-path` directories are directly inside that folder. Use Windows' built-in archive extraction or `tar.exe -xf`. Keep Windows security settings in place. Classroom also checks the architecture-specific digest of the Codex EXE, the code-mode host, the command runner and sandbox setup EXE at launch.
4. Reopen Classroom. Sign in with your own enrolled Google account, select a granted staging project and its local folder, then choose **Open Codex CLI**. The terminal opens in that folder, with separate Codex storage for your Classroom seat and project. Your normal Codex account and chats stay in their existing profile. Closing the CLI closes its private gateway. Sign out of Classroom to end its device approval. Use a private device and sign out of Classroom before switching accounts.

This runs the stock Codex terminal interface. The upstream Windows `codex app <folder>` command prints the requested workspace path rather than opening that folder in Desktop, and this pilot has not verified a separate stock Desktop profile on Windows. [Codex CLI reference](https://developers.openai.com/codex/cli/reference#codex-app)
