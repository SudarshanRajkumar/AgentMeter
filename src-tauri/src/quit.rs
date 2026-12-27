use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication};

#[derive(serde::Serialize)]
pub struct App {
    name: String,
    identity: String,
}

// Resolve only a regular desktop app, never send a signal to an arbitrary socket owner.
#[tauri::command]
pub fn desktop_app(pid: u32, identity: Option<String>) -> Result<Option<App>, String> {
    if pid <= 1 || pid == std::process::id() || pid > i32::MAX as u32 {
        return Ok(None);
    }
    let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
    else {
        return Ok(None);
    };
    if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
        return Ok(None);
    }
    let (Some(name), Some(bundle), Some(start)) = (
        app.localizedName(),
        app.bundleIdentifier(),
        app.launchDate(),
    ) else {
        return Ok(None);
    };
    if bundle.to_string() == "com.apple.finder" {
        return Ok(None);
    }
    let current = App {
        name: name.to_string(),
        identity: format!("{pid}-{bundle}-{}", start.timeIntervalSince1970()),
    };
    if let Some(expected) = identity {
        if current.identity != expected {
            return Err("The app changed. Inspect it again.".into());
        }
        if !app.terminate() {
            return Err("The app declined the quit request.".into());
        }
    }
    Ok(Some(current))
}
