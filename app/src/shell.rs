//! The window and its webviews: one for our interface and one per tab.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use client_core::{
    Area, Cover, Decision, Frame, Instance, InstanceId, Preferences, RateLimiter, Tab, TabId, Tabs,
    arrange, decide, is_openable_externally,
};
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Webview, WebviewBuilder,
    WebviewUrl, Window, WindowEvent,
    ipc::CapabilityBuilder,
    webview::{
        DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse,
    },
    window::WindowBuilder,
};
use url::Url;

use crate::store;

pub const WINDOW: &str = "main";
pub const UI: &str = "ui";
/// Elsewhere a page is always above our interface, so it makes room instead.
const FLOATING: bool = cfg!(target_os = "macos");
const BRIDGE: &str = include_str!("../../bridge/bridge.js");

pub struct Shell {
    state: Mutex<State>,
    folder: PathBuf,
}

#[derive(Default)]
struct State {
    instances: Vec<Instance>,
    tabs: Tabs,
    /// The instance list covers the page.
    home: bool,
    preferences: Preferences,
    /// Hidden tabs are out because the mouse is on them.
    revealed: bool,
    window_buttons: bool,
    limits: HashMap<TabId, Limits>,
}

struct Limits {
    notify: RateLimiter,
    open: RateLimiter,
}

#[derive(Clone, Copy)]
pub enum Request {
    Notify,
    Open,
}

#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub instances: Vec<Instance>,
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    pub home: bool,
    pub preferences: Preferences,
    pub revealed: bool,
    /// The window buttons of macOS sit on top of our interface.
    pub window_buttons: bool,
}

#[derive(Clone, Serialize)]
struct Downloaded {
    url: Url,
    success: bool,
}

impl Shell {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn snapshot(&self) -> Snapshot {
        let state = self.lock();
        Snapshot {
            instances: state.instances.clone(),
            tabs: state.tabs.list().to_vec(),
            active: state.tabs.active(),
            home: state.home || state.tabs.active().is_none(),
            preferences: state.preferences,
            revealed: state.revealed,
            window_buttons: state.window_buttons,
        }
    }

    fn save_instances(&self, state: &State) -> std::io::Result<()> {
        store::save(&self.folder.join("instances.json"), &state.instances)
    }

    pub fn instance(&self, id: InstanceId) -> Option<Instance> {
        let state = self.lock();
        state.instances.iter().find(|i| i.id == id).cloned()
    }

    pub fn tab_of(&self, label: &str) -> Option<(TabId, Instance)> {
        let state = self.lock();
        let tab = state
            .tabs
            .list()
            .iter()
            .find(|tab| tab_label(tab) == label)?;
        let instance = state.instances.iter().find(|i| i.id == tab.instance)?;
        Some((tab.id, instance.clone()))
    }

    pub fn allows(&self, tab: TabId, request: Request) -> bool {
        let mut state = self.lock();
        let limits = state.limits.entry(tab).or_insert_with(|| Limits {
            notify: RateLimiter::new(5, Duration::from_secs(2)),
            open: RateLimiter::new(5, Duration::from_secs(1)),
        });
        match request {
            Request::Notify => &mut limits.notify,
            Request::Open => &mut limits.open,
        }
        .allow(Instant::now())
    }

    #[cfg(target_os = "macos")] // Used by the menu, which only macOS has so far.
    pub fn active_tab(&self) -> Option<TabId> {
        self.lock().tabs.active()
    }

    #[cfg(target_os = "macos")] // Used by the menu, which only macOS has so far.
    pub fn neighbour_tab(&self, offset: isize) -> Option<TabId> {
        self.lock().tabs.neighbour(offset)
    }
}

fn tab_label(tab: &Tab) -> String {
    format!("tab-{}-{}", tab.instance, tab.id)
}

pub fn start(app: &AppHandle) -> tauri::Result<()> {
    let folder = app.path().app_config_dir()?;
    let instances: Vec<Instance> = store::load(&folder.join("instances.json"))?;
    // Damaged preferences are not worth refusing to start.
    let preferences = store::load(&folder.join("preferences.json")).unwrap_or_default();
    for instance in &instances {
        grant_bridge(app, instance)?;
    }
    app.manage(Shell {
        state: Mutex::new(State {
            instances,
            preferences,
            ..State::default()
        }),
        folder,
    });

    tauri::async_runtime::spawn(forget_orphans(app.clone()));

    // On macOS the content reaches the top edge and the tabs share the title bar.
    let configs = &app.config().app.windows;
    let config = configs.first().ok_or(tauri::Error::WindowNotFound)?;
    let window = WindowBuilder::from_config(app, config)?.build()?;
    let ui = window.add_child(
        WebviewBuilder::new(UI, WebviewUrl::App("index.html".into()))
            .accept_first_mouse(true)
            .on_navigation(|url| {
                url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
            }),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(1280.0, 800.0),
    )?;
    #[cfg(target_os = "macos")]
    ui.with_webview(|platform| crate::macos::install(&platform))?;
    let _ = &ui;

    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
        ) {
            let _ = layout(&handle);
        }
    });
    layout(app)
}

/// Lets the pages of one instance, in their own tabs, call the bridge commands.
fn grant_bridge(app: &AppHandle, instance: &Instance) -> tauri::Result<()> {
    app.add_capability(
        CapabilityBuilder::new(format!("bridge-{}", instance.id))
            .local(false)
            .remote(format!("{}*", instance.address))
            .webview(format!("tab-{}-*", instance.id))
            .permission("allow-bridge-notify")
            .permission("allow-bridge-open")
            .permission("allow-bridge-print"),
    )
}

pub fn add_instance(app: &AppHandle, instance: Instance) -> tauri::Result<()> {
    grant_bridge(app, &instance)?;
    let shell = app.state::<Shell>();
    let mut state = shell.lock();
    state.instances.push(instance);
    shell.save_instances(&state)?;
    drop(state);
    changed(app);
    Ok(())
}

/// Closes its tabs, forgets it and deletes its cookies and cached data.
pub async fn remove_instance(app: &AppHandle, id: InstanceId) -> tauri::Result<()> {
    let shell = app.state::<Shell>();
    let open: Vec<TabId> = {
        let state = shell.lock();
        let tabs = state.tabs.list().iter();
        tabs.filter(|tab| tab.instance == id)
            .map(|tab| tab.id)
            .collect()
    };
    for tab in open {
        close_tab(app, tab)?;
    }
    {
        let mut state = shell.lock();
        state.instances.retain(|instance| instance.id != id);
        shell.save_instances(&state)?;
    }
    changed(app);
    // Odoo's service worker can keep the profile in use long after its tabs are
    // gone, so sign out first. `forget_orphans` removes what is left, an empty
    // profile, the next time the app starts.
    #[cfg(target_os = "macos")]
    crate::macos::empty_profile(app, id).await?;
    for _ in 0..6 {
        if delete_profile(app, id).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Ok(())
}

/// Deletes the cookies and data of instances that are no longer in the list.
async fn forget_orphans(app: AppHandle) {
    let Ok(profiles) = profiles(&app).await else {
        return;
    };
    for id in profiles {
        if app.state::<Shell>().instance(id).is_none() {
            let _ = delete_profile(&app, id).await;
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub async fn profiles(app: &AppHandle) -> tauri::Result<Vec<InstanceId>> {
    let profiles = app.fetch_profile_identifiers().await?;
    Ok(profiles.into_iter().map(InstanceId::from_bytes).collect())
}

#[cfg(not(target_os = "linux"))]
async fn delete_profile(app: &AppHandle, id: InstanceId) -> tauri::Result<()> {
    app.remove_profile(id.as_bytes()).await
}

// WebKitGTK has no named profiles, so each instance gets its own folder.
#[cfg(target_os = "linux")]
fn profiles_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("profiles"))
}

#[cfg(target_os = "linux")]
pub async fn profiles(app: &AppHandle) -> tauri::Result<Vec<InstanceId>> {
    let names = std::fs::read_dir(profiles_folder(app)?)?.flatten();
    let names = names.map(|entry| entry.file_name().to_string_lossy().into_owned());
    Ok(names.filter_map(|name| name.parse().ok()).collect())
}

#[cfg(target_os = "linux")]
async fn delete_profile(app: &AppHandle, id: InstanceId) -> tauri::Result<()> {
    Ok(std::fs::remove_dir_all(
        profiles_folder(app)?.join(id.to_string()),
    )?)
}

/// Must not run on the main thread: creating a webview there deadlocks Windows.
pub fn open_tab(app: &AppHandle, instance: InstanceId, url: Url) -> tauri::Result<Option<TabId>> {
    let shell = app.state::<Shell>();
    let Some(instance) = shell.instance(instance) else {
        return Ok(None);
    };
    let tab = {
        let mut state = shell.lock();
        state.home = false;
        let id = state.tabs.open(instance.id, url.clone());
        state.tabs.get(id).cloned()
    };
    let Some(tab) = tab else { return Ok(None) };

    let window = window(app)?;
    let (_, area) = areas(&window, &shell.snapshot())?;
    let builder = tab_webview(app, &instance, &tab)?;
    let added = window.add_child(
        builder,
        LogicalPosition::new(area.x, area.y),
        LogicalSize::new(area.width, area.height),
    );
    match added {
        #[cfg(target_os = "macos")]
        Ok(webview) => webview.with_webview(|platform| crate::macos::send_to_back(&platform))?,
        #[cfg(not(target_os = "macos"))]
        Ok(_) => {}
        Err(error) => {
            shell.lock().tabs.close(tab.id);
            changed(app);
            return Err(error);
        }
    }
    layout(app)?;
    focus(app)?;
    Ok(Some(tab.id))
}

fn tab_webview(
    app: &AppHandle,
    instance: &Instance,
    tab: &Tab,
) -> tauri::Result<WebviewBuilder<tauri::Wry>> {
    let id = tab.id;
    let origin = instance.address.origin().ascii_serialization();
    let builder = WebviewBuilder::new(tab_label(tab), WebviewUrl::External(tab.url.clone()))
        .initialization_script(BRIDGE.replace("__INSTANCE_ORIGIN__", &origin))
        .disable_drag_drop_handler();

    // WebKit leaves the browser's name out of embedded views, and Odoo looks for
    // it to turn on its fixes for Safari's engine. We add our own name as well.
    #[cfg(target_os = "macos")]
    let builder = builder.user_agent(concat!(
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 ",
        "(KHTML, like Gecko) Version/17.0 Safari/605.1.15 Ohdoo/",
        env!("CARGO_PKG_VERSION"),
    ));

    #[cfg(not(target_os = "linux"))]
    let builder = builder.profile_identifier(instance.id.as_bytes());
    #[cfg(target_os = "linux")]
    let builder = builder.data_directory(profiles_folder(app)?.join(instance.id.to_string()));

    let handle = app.clone();
    let owner = instance.clone();
    let builder = builder.on_navigation(move |url| match decide(&owner, url, navigating_frame()) {
        Decision::Allow => true,
        Decision::OpenExternally => {
            if handle.state::<Shell>().allows(id, Request::Open) {
                open_externally(&handle, url);
            }
            false
        }
        Decision::Block => false,
    });

    let owner = instance.clone();
    let builder = builder.on_page_load(move |webview, payload| {
        if payload.event() == PageLoadEvent::Started {
            arrived(&webview, &owner, id, payload.url());
        }
    });

    // Links with `target="_blank"`. `window.open` goes through the bridge.
    let handle = app.clone();
    let owner = instance.clone();
    let builder = builder.on_new_window(move |url, _| {
        if handle.state::<Shell>().allows(id, Request::Open) {
            if owner.owns(&url) && url.scheme() != "blob" {
                let (handle, instance) = (handle.clone(), owner.id);
                tauri::async_runtime::spawn_blocking(move || open_tab(&handle, instance, url));
            } else {
                open_externally(&handle, &url);
            }
        }
        NewWindowResponse::Deny
    });

    Ok(builder
        .on_document_title_changed(move |webview, title| {
            let url = webview.url().ok();
            update_tab(webview.app_handle(), id, Some(title), url);
        })
        .on_download(|webview, event| {
            match event {
                #[cfg(feature = "selftest")]
                DownloadEvent::Requested { destination, .. } => {
                    crate::selftest::redirect_download(destination);
                }
                DownloadEvent::Finished { url, success, .. } => {
                    let payload = Downloaded { url, success };
                    let _ = webview.emit_to(UI, "downloaded", payload);
                }
                _ => {}
            }
            true
        })
        .on_permission_request(|_, kind| match kind {
            // The system asks the person before it gives access.
            PermissionKind::Microphone
            | PermissionKind::Camera
            | PermissionKind::DisplayCapture
            | PermissionKind::Geolocation
            | PermissionKind::ClipboardRead => PermissionResponse::Default,
            // Odoo builds a report first and saves it later, so to the engine the
            // second one looks automatic. Autoplay is the sound of a message.
            PermissionKind::AutomaticDownloads | PermissionKind::Autoplay => {
                PermissionResponse::Allow
            }
            _ => PermissionResponse::Deny,
        }))
}

/// Engines that do not tell frames apart are treated as embedded; `arrived`
/// then checks the main frame once its address is known.
fn navigating_frame() -> Frame {
    #[cfg(target_os = "macos")]
    return crate::macos::navigating_frame().unwrap_or(Frame::Embedded);
    // WebView2 reports main frame navigations only.
    #[cfg(windows)]
    return Frame::Main;
    #[cfg(not(any(target_os = "macos", windows)))]
    return Frame::Embedded;
}

/// A document replaced the page of a tab.
fn arrived(webview: &Webview, instance: &Instance, id: TabId, url: &Url) {
    let app = webview.app_handle();
    if decide(instance, url, Frame::Main) == Decision::Allow {
        update_tab(app, id, None, Some(url.clone()));
        return;
    }
    let back = app
        .state::<Shell>()
        .lock()
        .tabs
        .get(id)
        .map(|tab| tab.url.clone());
    let _ = webview.navigate(back.unwrap_or_else(|| instance.address.clone()));
    if app.state::<Shell>().allows(id, Request::Open) {
        open_externally(app, url);
    }
}

fn update_tab(app: &AppHandle, id: TabId, title: Option<String>, url: Option<Url>) {
    let shell = app.state::<Shell>();
    let mut state = shell.lock();
    let Some(tab) = state.tabs.get_mut(id) else {
        return;
    };
    if let Some(title) = title {
        tab.title = title;
    }
    if let Some(url) = url.filter(|url| matches!(url.scheme(), "http" | "https")) {
        tab.url = url;
    }
    drop(state);
    changed(app);
}

pub fn open_externally(app: &AppHandle, url: &Url) {
    if !is_openable_externally(url) {
        return;
    }
    #[cfg(feature = "selftest")]
    let _ = app.emit("opened-externally", url);
    #[cfg(not(feature = "selftest"))]
    {
        use tauri_plugin_opener::OpenerExt;
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

pub fn activate_tab(app: &AppHandle, id: TabId) -> tauri::Result<()> {
    {
        let shell = app.state::<Shell>();
        let mut state = shell.lock();
        if !state.tabs.activate(id) {
            return Ok(());
        }
        state.home = false;
    }
    layout(app)?;
    focus(app)
}

pub fn close_tab(app: &AppHandle, id: TabId) -> tauri::Result<()> {
    let closed = {
        let shell = app.state::<Shell>();
        let mut state = shell.lock();
        state.limits.remove(&id);
        state.tabs.close(id)
    };
    if let Some(webview) = closed.and_then(|tab| app.get_webview(&tab_label(&tab))) {
        webview.close()?;
    }
    layout(app)?;
    focus(app)
}

#[cfg(target_os = "macos")] // Used by the menu, which only macOS has so far.
pub fn reopen_tab(app: &AppHandle) -> tauri::Result<()> {
    let closed = app.state::<Shell>().lock().tabs.pop_closed();
    if let Some((instance, url)) = closed {
        open_tab(app, instance, url)?;
    }
    Ok(())
}

pub fn show_home(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    app.state::<Shell>().lock().home = visible;
    layout(app)?;
    focus(app)
}

/// `revealed` says whether the mouse is on the tabs, which keeps them out.
pub fn set_preferences(
    app: &AppHandle,
    preferences: Preferences,
    revealed: bool,
) -> tauri::Result<()> {
    let shell = app.state::<Shell>();
    {
        let mut state = shell.lock();
        state.preferences = preferences;
        state.revealed = revealed && preferences.tabs_hidden;
    }
    store::save(&shell.folder.join("preferences.json"), &preferences)?;
    layout(app)
}

pub fn reveal_tabs(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    {
        let shell = app.state::<Shell>();
        let mut state = shell.lock();
        let revealed = visible && state.preferences.tabs_hidden;
        if state.revealed == revealed {
            return Ok(());
        }
        state.revealed = revealed;
    }
    layout(app)
}

pub fn active_webview(app: &AppHandle) -> Option<Webview> {
    let shell = app.state::<Shell>();
    let state = shell.lock();
    let tab = state.tabs.get(state.tabs.active()?)?;
    app.get_webview(&tab_label(tab))
}

fn window(app: &AppHandle) -> tauri::Result<Window> {
    app.get_window(WINDOW).ok_or(tauri::Error::WindowNotFound)
}

/// Our interface and the page, in that order.
pub fn areas(window: &Window, snapshot: &Snapshot) -> tauri::Result<(Area, Area)> {
    let size: LogicalSize<f64> = window.inner_size()?.to_logical(window.scale_factor()?);
    let cover = if snapshot.home {
        Cover::Home
    } else {
        Cover::Page {
            revealed: snapshot.revealed,
        }
    };
    Ok(arrange(
        (size.width, size.height),
        snapshot.preferences,
        cover,
        FLOATING,
    ))
}

fn place(webview: &Webview, area: Area) -> tauri::Result<()> {
    webview.set_bounds(Rect {
        position: LogicalPosition::new(area.x, area.y).into(),
        size: LogicalSize::new(area.width, area.height).into(),
    })?;
    #[cfg(target_os = "macos")]
    webview.with_webview(|platform| crate::macos::fill_title_bar(&platform))?;
    Ok(())
}

/// Puts our interface and the active tab in place and hides the other tabs.
fn layout(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app)?;
    let shell = app.state::<Shell>();
    let snapshot = shell.snapshot();
    let (interface, page) = areas(&window, &snapshot)?;

    #[cfg(target_os = "macos")]
    {
        let visible = snapshot.home || snapshot.revealed || !snapshot.preferences.tabs_hidden;
        crate::macos::show_window_buttons(&window, visible)?;
        shell.lock().window_buttons = visible && !window.is_fullscreen()?;
    }
    if let Some(ui) = app.get_webview(UI) {
        place(&ui, interface)?;
    }
    for tab in &snapshot.tabs {
        let Some(webview) = app.get_webview(&tab_label(tab)) else {
            continue;
        };
        if Some(tab.id) == snapshot.active && !snapshot.home {
            place(&webview, page)?;
            webview.show()?;
        } else {
            webview.hide()?;
        }
    }
    changed(app);
    Ok(())
}

/// Gives the keyboard to whatever is in front.
fn focus(app: &AppHandle) -> tauri::Result<()> {
    let front = if app.state::<Shell>().snapshot().home {
        app.get_webview(UI)
    } else {
        active_webview(app)
    };
    front.map_or(Ok(()), |webview| webview.set_focus())
}

fn changed(app: &AppHandle) {
    let _ = app.emit_to(UI, "state", app.state::<Shell>().snapshot());
}
