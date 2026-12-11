use super::*;

fn fixture() -> Release {
    let tag = "rust-v0.175.0";
    let name = "codex-package-aarch64-apple-darwin.tar.gz";
    Release {
        tag_name: tag.into(),
        draft: false,
        prerelease: false,
        assets: vec![Asset {
            name: name.into(),
            browser_download_url: format!("{RELEASE_WEB}/{tag}/{name}"),
            digest: Some(format!("sha256:{}", "b".repeat(64))),
            size: 120,
            state: "uploaded".into(),
        }],
    }
}

#[test]
fn picks_only_the_official_stable_platform_package() {
    assert_eq!(target("macos", "aarch64").unwrap(), "aarch64-apple-darwin");
    assert_eq!(target("macos", "x86_64").unwrap(), "x86_64-apple-darwin");
    assert_eq!(
        target("windows", "aarch64").unwrap(),
        "aarch64-pc-windows-msvc"
    );
    assert_eq!(
        target("windows", "x86_64").unwrap(),
        "x86_64-pc-windows-msvc"
    );
    let platform = target("macos", "aarch64").unwrap();
    let mut release = fixture();
    let (url, digest, size) = release_asset(&release, platform).unwrap();
    assert_eq!(url, release.assets[0].browser_download_url);
    assert_eq!(digest, "b".repeat(64));
    assert_eq!(size, 120);
    assert!(release_asset(&release, "x86_64-pc-windows-msvc").is_err());
    release.prerelease = true;
    assert!(release_asset(&release, platform).is_err());
    release.prerelease = false;
    release.assets[0].browser_download_url = "https://example.test/untrusted".into();
    assert!(release_asset(&release, platform).is_err());
}

#[test]
fn rejects_bad_metadata_and_redirects() {
    let mut release = fixture();
    let platform = "aarch64-apple-darwin";
    release.assets[0].digest = Some("sha256:1234".into());
    assert!(release_asset(&release, platform).is_err());
    release.tag_name = "rust-v0.175.0-alpha.2".into();
    assert!(release_asset(&release, platform).is_err());
    assert!(!release_redirect(
        "http://release-assets.githubusercontent.com/file"
    ));
    assert!(!release_redirect(
        "https://release-assets.githubusercontent.com@evil.test/file"
    ));
    assert!(!release_redirect(
        "https://release-assets.githubusercontent.com.evil.test/file"
    ));
    assert!(release_redirect(
        "https://release-assets.githubusercontent.com/file"
    ));
}

#[test]
fn verifies_download_and_reports_real_byte_counts() {
    let payload = b"Codex release fixture";
    let length = payload.len() as u64;
    let hash = format!("{:x}", Sha256::digest(payload));
    let mut saved = Vec::new();
    let mut stages = Vec::new();
    save_download(&payload[..], &mut saved, length, &hash, &mut |stage| {
        stages.push(stage)
    })
    .unwrap();
    assert_eq!(saved, payload);
    assert_eq!(
        stages,
        vec![
            Progress::Downloading {
                received: 0,
                total: length
            },
            Progress::Downloading {
                received: length,
                total: length
            },
            Progress::Verifying,
        ]
    );
    assert!(save_download(
        &payload[..],
        io::sink(),
        length,
        &"a".repeat(64),
        &mut |_| {}
    )
    .is_err());
    assert!(save_download(&payload[..], io::sink(), length + 1, &hash, &mut |_| {}).is_err());
    assert!(save_download(&payload[..], io::sink(), length - 1, &hash, &mut |_| {}).is_err());
}

#[test]
fn active_install_requires_all_components_and_rejects_path_escape() {
    let root = tempfile::tempdir().unwrap();
    let stage = root.path().join("release-valid");
    for entry in required_files() {
        let file = stage.join(entry);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"fixture").unwrap();
    }
    write_fingerprints(&stage).unwrap();
    let marker = root.path().join("active");
    fs::write(&marker, "0.174.0 release-valid\n").unwrap();
    let (cli, installed) = active_install(root.path(), true).unwrap();
    assert_eq!(installed, [0, 174, 0]);
    assert_eq!(cli, stage.join("bin").join(executable_name()));
    fs::write(&marker, "0.175.0 release-invalid/../../escape\n").unwrap();
    assert!(active_install(root.path(), true).is_none());
    fs::write(marker, "0.174.0 release-valid\n").unwrap();
    fs::write(stage.join("codex-package.json"), b"changed component").unwrap();
    assert!(active_install(root.path(), true).is_none());
}

#[test]
#[ignore = "downloads and executes the official Codex CLI under an isolated OS user-data root"]
fn clean_install_official_codex() {
    let temporary = tempfile::tempdir().unwrap();
    let isolated = std::env::var_os("TTA_CI_CODEX_INSTALL_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| temporary.path().to_owned());
    assert!(
        isolated.is_absolute(),
        "the CI user-data root must be absolute"
    );
    fs::create_dir_all(&isolated).unwrap();
    assert!(
        fs::read_dir(&isolated).unwrap().next().is_none(),
        "the CI user-data root must start empty"
    );
    let env_var = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    };
    let home = std::env::var_os(env_var);
    std::env::set_var(env_var, &isolated);
    let run = || -> Result<(), String> {
        assert!(codex_cli().is_err(), "this must be a clean install");
        let installed = install_codex_cli(|state| {
            if !matches!(state, Progress::Downloading { .. }) {
                eprintln!("{}", state.label());
            }
        })?;
        assert_eq!(installed, codex_cli()?);
        let mut repeated = Vec::new();
        assert_eq!(installed, install_codex_cli(|state| repeated.push(state))?);
        assert_eq!(repeated, vec![Progress::Checking, Progress::Ready]);
        let install_root = installed.parent().unwrap().parent().unwrap();
        eprintln!(
            "Official Codex clean install and update verified: {}",
            probe(&installed, install_root, &["--version"])?.trim()
        );
        Ok(())
    };
    let result = run();
    if let Some(home) = home {
        std::env::set_var(env_var, home);
    } else {
        std::env::remove_var(env_var);
    }
    result.unwrap();
}

#[test]
fn successful_update_selects_new_version_and_failure_preserves_previous_activation() {
    let root = tempfile::tempdir().unwrap();
    let prepared = |release: &str| {
        let stage = new_stage(root.path()).unwrap();
        for entry in required_files() {
            let path = stage.path().join(entry);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, release).unwrap();
        }
        write_fingerprints(stage.path()).unwrap();
        stage
    };

    let previous = activate(root.path(), prepared("0.174.0"), "0.174.0").unwrap();
    assert_eq!(
        active_install(root.path(), true),
        Some((previous.clone(), [0, 174, 0]))
    );

    let failed = new_stage(root.path()).unwrap();
    assert!(unpack(&root.path().join("missing-archive.tar.gz"), failed.path()).is_err());
    assert_eq!(
        active_install(root.path(), true),
        Some((previous.clone(), [0, 174, 0]))
    );

    let current = activate(root.path(), prepared("0.175.0"), "0.175.0").unwrap();
    assert_eq!(
        active_install(root.path(), true),
        Some((current, [0, 175, 0]))
    );
    assert!(
        previous.is_file(),
        "a running process may still use the previous version"
    );
}

#[test]
fn rate_limited_install_requires_the_exact_official_current_release() {
    for target in ["aarch64-apple-darwin", "x86_64-apple-darwin", "aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc"] {
        let location = Some("https://github.com/openai/codex/releases/tag/rust-v0.175.0");
        let release = pinned_stable(location, target).unwrap();
        let (url, hash, size) = release_asset(&release, target).unwrap();
        assert!(url.ends_with(&format!("codex-package-{target}.tar.gz")));
        assert_eq!(hash.len(), 64);
        assert!(size > 0);
        assert!(pinned_stable(Some("https://github.com/openai/codex/releases/tag/rust-v0.176.0"), target).is_err());
        assert!(pinned_stable(Some("https://example.org/rust-v0.175.0"), target).is_err());
        assert!(pinned_stable(None, target).is_err());
    }
}
