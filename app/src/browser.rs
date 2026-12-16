//! The other browser of this Mac. When the app is the default one, the system
//! sends it every web link, and it has to know who opens the rest.

use client_core::other_browser;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSString, NSURL};
use tauri::{AppHandle, Manager};

use crate::{shell::Shell, store};

/// Remembers the default browser while it is not us. Call it at every start.
pub fn remember(app: &AppHandle) {
    let Some(browser) = default().filter(|browser| !is_us(app, browser)) else {
        return;
    };
    let file = app.state::<Shell>().folder.join("browser.json");
    if store::load(&file).ok().flatten().as_ref() != Some(&browser) {
        let _ = store::save(&file, &browser);
    }
}

/// The program to open a web link with, or `None` if the default one will do.
pub fn instead_of_us(app: &AppHandle) -> Option<String> {
    if default().is_some_and(|browser| !is_us(app, &browser)) {
        return None;
    }
    let file = app.state::<Shell>().folder.join("browser.json");
    let before: Option<String> = store::load(&file).unwrap_or_default();
    let us = &app.config().identifier;
    let browser = other_browser(us, before.as_deref(), |id| path(id).is_some());
    path(browser)
}

/// Other copies of the app count as us: they would send the link back.
fn is_us(app: &AppHandle, browser: &str) -> bool {
    browser.eq_ignore_ascii_case(&app.config().identifier)
}

fn default() -> Option<String> {
    let page = NSURL::URLWithString(&NSString::from_str("https://example.com/"))?;
    let program = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&page)?;
    let id = NSBundle::bundleWithURL(&program)?.bundleIdentifier()?;
    Some(id.to_string())
}

fn path(id: &str) -> Option<String> {
    let id = NSString::from_str(id);
    let program = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&id)?;
    Some(program.path()?.to_string())
}
