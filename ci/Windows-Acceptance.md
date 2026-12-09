# Native Windows Classroom acceptance

Use an approved Windows 10 or 11 test PC and record its architecture, OS build, package hash and signature status. The release smoke check starts the native window without signing in. These hands-on checks cover the enrolled account, installed apps and coding workflow. Keep normal Windows protections enabled. If the preview is blocked, use the existing pilot launcher and report the exact warning.

## Startup and catalogue

1. Extract the entire ZIP. From the source checkout, run `./ci/Windows-Smoke.ps1 -Launcher 'C:\path to extracted folder\TTA Classroom.exe'` for a read-only, shared-mode native window check. It opens and closes only the test process. Confirm that **Continue with Google** appears before the library and that the private-device checkbox is absent in shared mode.
2. Open Classroom normally, click **What’s new**, and compare the displayed version to the package receipt. After sign-in, search **TTA Store**, select an app, switch to **My Library** and return. Find **Sign out / switch account** in the left Account rail. When a model check is slow, record whether those controls remain responsive. Compare a view with no granted coding workspace to one with an eligible workspace. A missing coding grant should not disable catalogue navigation. Reconnect after a brief offline check and choose **Refresh apps**.
3. Sign in using an authorized disposable enrolled staff or student account. Confirm the correct role and granted project list. In the private-PC test, choose Remember, close, then reopen and check restoration without another Google prompt. In a separate window launched with `--shared`, verify that the saved approval isn’t used and the Remember control stays hidden. Use the launcher’s Sign out control before switching accounts.
4. On a supervised catalogue fixture, hide a test entry while the library is open. Refresh or attempt to open it. Verify it is unavailable. With an approved disposable account, revoke its device approval and confirm an app action requests new access. Use existing test authority for these changes.

Using an isolated catalogue, have its owner add a seventh title. Confirm that both a student and a staff account see it in TTA Store. Start with a fresh personal Library, add an installed app, then switch accounts and confirm the second seat has its own Library. Only the catalogue owner should be able to rename, hide or remove the seventh title.

For the one-link check, paste `https://www.freecad.org/` in **Add an app by link**. The preview should show FreeCAD, its registry description, the supported Mac package and the publisher-page option on Windows. Publish in the disposable catalogue and refresh the Store for both roles. Verify the same app appears for each. Disable and remove the fixture after the check. Also try an unrecognized product page and confirm the owner can review it for manual setup.

## Installed apps and setup

Use an authorized installed copy of each app. Verify the path shown on the **Open** confirmation. Try a trusted default install and a machine where the app appears only via App Paths or an absolute PATH directory. Cancel the selection dialog once. Test a harmless wrong executable posing as OpenCode and confirm it can’t launch. Use disposable folders and keep existing application settings intact.

**Install** uses a supported exact WinGet package first. On an availability failure, test the verified publisher installer for OpenCode, Visual Studio Code or Blender on x64 or ARM64, or Arduino IDE on x64. Check that cancelling or a Windows security rejection ends the attempt. For titles with no verified installer for the device, including Processing, Godot and custom entries, use the official publisher page. Confirm the app is detected before adding it to the personal Library.

## Codex in Classroom 0.1.7

Test from an extracted archive as a standard Windows user. Record the archive hash, Windows architecture, and whether Windows permits the app to open. A test blocked by Windows policy is a blocked test. Keep the normal protections enabled.

1. On a private device, sign in with the enrolled tester's own Google account. Check the displayed role and setup checklist. Use an authorized test account of each role for coverage; a staff sign-in alone verifies staff only.
2. Choose **Install / update Codex CLI**. Watch the download percentage and verification state. Once ready, repeat the action and confirm that the installed version can be reused. On a separate offline attempt, check that a specific failed step and a retry are visible.
3. Select the granted staging project and an empty local folder. Choose **Open Codex with TTA AI**. Check the folder and account. An eligible staff seat must consent before sending material to Claude. The student route requires an assigned project and the private school model.
4. In the Classroom coding window ask “Create hello.txt containing Hello Classroom.” Check the file in Explorer. In the same chat ask “Read hello.txt and tell me exactly what it contains.” Verify the answer matches the file. Record any first-run Windows sandbox or OS prompt.
5. Sign out and make sure the next user cannot see the previous conversation or use the previous seat's project. Keep the folder in place for its owner. If a step fails, report its name and visible error without sharing tokens, raw logs, or private project content.

## Coding and staged files

1. For each enrolled role choose a disposable *local folder* and its approved project. Select **OpenCode → Coding workspace…**. Verify stock Desktop 2.4.5 or 2.4.6 opens the normal project and reads or changes only this checkout. Use a small original app. Request an edit and see the actual file change. Confirm the model and runner recorded by OpenCode.
2. Reopen the same private profile, role, and project. Confirm the previous local chat appears and any saved folder can be recalled. Use only approved test profiles for continuity.
3. Check the project without staging. Choose **Stage selected folder**, inspect the paths, and cancel once. Confirm no revision changes. Stage only the disposable project when authorized. Verify the resulting revision in the approved pilot workspace.
4. Confirm the model picker offers only private Qwen or server-authorized hosted routes for that project. Cancel hosted consent once. Any hosted smoke request needs an eligible tester and spend authorization. A supplied result should record whether its check was a static source/JSON check or a real project test. Use **Open pilot workspace** and sign in normally for authorized private preview or publication controls. The first native preview does not provide a general language test runner or an embedded publication preview. Keep those results separate from native window and coding-bridge acceptance.
