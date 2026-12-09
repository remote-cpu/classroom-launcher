#[cfg(any(target_os = "macos", windows))]
pub fn png(id: &str) -> Option<&'static [u8]> {
    match id {
        "arduino" => Some(include_bytes!("../assets/apps/arduino.png")),
        "blender" => Some(include_bytes!("../assets/apps/blender.png")),
        "godot" => Some(include_bytes!("../assets/apps/godot.png")),
        "codex" => Some(include_bytes!("../assets/apps/codex.png")),
        "gimp" => Some(include_bytes!("../assets/apps/gimp.png")),
        "inkscape" => Some(include_bytes!("../assets/apps/inkscape.png")),
        "krita" => Some(include_bytes!("../assets/apps/krita.png")),
        "opencode" => Some(include_bytes!("../assets/apps/opencode.png")),
        "processing" => Some(include_bytes!("../assets/apps/processing.png")),
        "vscode" => Some(include_bytes!("../assets/apps/vscode.png")),
        _ => None,
    }
}

#[cfg(windows)]
pub fn bmp(id: &str) -> Option<&'static [u8]> {
    match id {
        "arduino" => Some(include_bytes!("../assets/apps/arduino.bmp")),
        "blender" => Some(include_bytes!("../assets/apps/blender.bmp")),
        "godot" => Some(include_bytes!("../assets/apps/godot.bmp")),
        "codex" => Some(include_bytes!("../assets/apps/codex.bmp")),
        "gimp" => Some(include_bytes!("../assets/apps/gimp.bmp")),
        "inkscape" => Some(include_bytes!("../assets/apps/inkscape.bmp")),
        "krita" => Some(include_bytes!("../assets/apps/krita.bmp")),
        "opencode" => Some(include_bytes!("../assets/apps/opencode.bmp")),
        "processing" => Some(include_bytes!("../assets/apps/processing.bmp")),
        "vscode" => Some(include_bytes!("../assets/apps/vscode.bmp")),
        _ => None,
    }
}
