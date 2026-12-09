# TTA Classroom native preview

TTA Classroom opens approved installed apps and enrolled coding workspaces in a native Windows or macOS app. An enrolled Google account is required for classroom access.

Download a ZIP for your device from the [official releases page](https://github.com/shamstta/classroom-launcher/releases). Check it against that release's `SHA256SUMS.txt`, extract the archive and follow the included setup notes. Choose Windows x64 for Intel or AMD, Windows ARM64 for Windows on Arm, or universal macOS for Apple silicon and Intel. Install the coding app authorized for your device. The pilot supports a separately enrolled stock Codex profile on Mac and the existing [OpenCode Desktop](https://opencode.ai/download) workspace. See [preview setup and testing](PRIVATE-TEST.md) for device sign-in, local projects, explicit staging and feedback.

These GitHub preview packages use unsigned Windows executables and an ad-hoc-signed macOS app without Apple notarization. Keep OS protections enabled and use an existing working launcher if your OS blocks the preview.

### First launch on Windows

Extract the ZIP to a folder on your computer. Open **TTA Classroom.exe**. Keep any included Microsoft WebView2Loader.dll beside the executable. The notices file contains third-party licences. The launcher does not require a PowerShell script. Windows may display **Unknown publisher** because the executable has no Authenticode signature. The TTA icon identifies the app visually. The release checksum lets you check that the download matches the published archive. If Windows blocks the executable, keep its protections on and report the version and warning to the pilot coordinator.

Choose **Continue with Google** and use your enrolled account. On a shared PC, use a temporary session and sign out before handing it over. The Windows interface uses the Microsoft Edge WebView2 Runtime. Microsoft provides the Evergreen Runtime for machines that need it. [Official WebView2 download](https://developer.microsoft.com/microsoft-edge/webview2/)

Test coordinators can find the optional smoke script and hands-on checks in the source tree. [Windows acceptance guide](ci/Windows-Acceptance.md) · [Windows smoke script](ci/Windows-Smoke.ps1)

## Using the app library

Sign in with your enrolled Google account and open **TTA Store**. Staff and students browse the same catalogue maintained by the school owner. Search by app name or purpose. Install a title or select its existing installation to add it to **My Library**. A new account starts with an empty Library. A remembered private-device account can reopen its saved apps. On a shared computer, sign out to clear the session. The Account panel shows the student’s name and ID when the school has supplied verified values.

**Open** starts an installed app. **Update** appears separately when Classroom can verify that a newer version exists for your operating system. An unknown version leaves the installed app available.

On Windows, **Install** first tries WinGet when the app has a supported package. If that package is unavailable, Classroom can verify a publisher installer for OpenCode, VS Code or Blender on x64 and ARM64, and Arduino IDE on x64. Other titles offer their approved publisher page. Cancelling or a Windows security block stops the attempt.

For a supported Mac app, Classroom can use an existing Homebrew installation. It checks the official cask token, publisher homepage and download metadata against the local package plan before you install. You can also open the publisher page. A new app does not have to be one of the built-in titles.

## Open a coding project

On an enrolled private Mac with a configured TTA Codex Desktop profile, choose **Open Codex…** and select a local project folder. Classroom verifies the scoped profile and the signed app. If that profile already has a window open, switch to it and choose **File → Open Folder**. An integrated Codex launch requires that profile to belong to the signed-in Classroom account.

On Windows, use the **TTA Store** and **My Library** tabs. Choose **Details** beside an app to see its installed version and available actions. The left sidebar shows your signed-in account and granted project controls.

For an existing OpenCode chat, or a device without a configured Classroom Codex profile, select **OpenCode → Coding workspace…** and choose its granted workspace and local folder. Opening the Store or switching coding apps leaves existing project files and chats in place.

On Windows, the stock Codex pilot opens the **Codex CLI in a terminal** for an eligible staff account on a remembered private PC. It uses that account’s existing staging project and requires explicit consent before contacting the Classroom Claude gateway. Students can open their granted OpenCode workspace. [Windows Codex pilot setup](docs/windows-codex-pilot.md)

## Managing the school Store

Sign in as the catalogue owner. Paste one official HTTPS app page under **Add an app by link** and choose **Preview app**. Review the suggested name, publisher and available installation methods. Recognized publisher links have curated profiles. For other apps, an exact official Homebrew homepage match can supply the title, description and a supported Mac installer. If no verified package matches, review the proposed display name and publisher page for manual setup. Choose **Publish to TTA Store** to make it visible to both roles. An existing match takes you to its current entry. Use **Manage** to edit a published title and **Disable** to hide it. A publisher without a verified package can still be listed for manual setup. [Manage classroom apps](https://pilot.thetechacademy.net/ct183/access/owner/classroom/)

## Build and test from source

Use the locked Cargo dependencies and Rust 1.95. On macOS, install the Apple command-line build tools. On Windows, install the Visual Studio C++ Build Tools with the Windows SDK and matching target architecture.

```sh
cargo test --locked
cargo build --release --locked
```

The release workflow compiles the x64 and ARM64 Windows MSVC targets with a static C runtime and combines the macOS arm64 and x86_64 slices into one app. Standard tests use synthetic records. The ignored browser, OpenCode and HTTPS tests require separately installed clients or live network access.

## Publish a preview

On the default branch, update the version in `Cargo.toml` and `Cargo.lock` and add the matching notes under `.github/release-notes/`. Select **Actions**, open the release workflow, and choose **Run workflow** from `main`. The workflow derives the `vX.Y.Z` tag from Cargo and tags the exact tested commit. Alternatively, push the matching version tag on a reviewed commit. The workflow builds and checks all platform archives, uploads them with checksums to a draft, and publishes the completed prerelease. If a draft is left behind, review it before retrying. Published versions are immutable in this workflow.

The source includes production code, synthetic fixtures and dependency notices. Dependencies retain their respective licenses.
