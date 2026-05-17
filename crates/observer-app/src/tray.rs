//! macOS menu-bar tray icon: shows a status popover on click, plus a
//! right-click menu with Open Dashboard / Quit.

use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Position, Size,
    WebviewWindow,
};

fn pos_to_phys(p: Position) -> PhysicalPosition<i32> {
    match p {
        Position::Physical(p) => p,
        Position::Logical(LogicalPosition { x, y }) => PhysicalPosition::new(x as i32, y as i32),
    }
}

fn size_to_phys(s: Size) -> (i32, i32) {
    match s {
        Size::Physical(s) => (s.width as i32, s.height as i32),
        Size::Logical(LogicalSize { width, height }) => (width as i32, height as i32),
    }
}

const TRAY_ICON_BYTES: &[u8] = include_bytes!("../icons/tray.png");
const POPOVER_LABEL: &str = "popover";
const MAIN_LABEL: &str = "main";
const POPOVER_W: i32 = 360;
const POPOVER_H: i32 = 480;

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    // Menu items: distinct IDs so we can route events.
    let open_dashboard =
        MenuItem::with_id(app, "open_dashboard", "Open Dashboard", true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(
        app,
        "toggle_popover",
        "Show / hide status popover",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit Vibe Observer", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open_dashboard, &toggle_item, &quit])?;

    // Decode the template PNG we baked in.
    let icon = Image::from_bytes(TRAY_ICON_BYTES)?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        // macOS: tell the system this is a monochrome template image so it
        // tints in light/dark modes correctly.
        .icon_as_template(true)
        .tooltip("Vibe Observer — click for stats")
        .menu(&menu)
        // On left-click in macOS, Tauri normally opens the menu; we override
        // so left-click toggles the popover instead. Right-click still opens
        // the menu (Tauri's default).
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open_dashboard" => {
                show_main(app);
            }
            "toggle_popover" => {
                toggle_popover(app, None);
            }
            "quit" => {
                // Full exit. The user explicitly chose this in the menu.
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                // `rect` is the tray icon's screen rect — anchor the popover
                // directly under it.
                let app = tray.app_handle().clone();
                let p = pos_to_phys(rect.position);
                let (w, h) = size_to_phys(rect.size);
                let anchor = PhysicalPosition::new(p.x + (w / 2) - (POPOVER_W / 2), p.y + h + 4);
                toggle_popover(&app, Some(anchor));
            }
        })
        .build(app)?;

    // Hide the popover the moment it loses focus (i.e. user clicked
    // anywhere outside it). Standard macOS menu-bar-app behaviour.
    if let Some(p) = app.get_webview_window(POPOVER_LABEL) {
        let p2 = p.clone();
        p.on_window_event(move |event| {
            if let tauri::WindowEvent::Focused(false) = event {
                let _ = p2.hide();
            }
        });
    }

    Ok(())
}

/// Called from the top-level RunEvent loop. macOS sends `Reopen` whenever
/// the user clicks the dock icon while the app has no visible window,
/// which is the moment to bring the dashboard back.
pub fn handle_reopen(app: &AppHandle) {
    show_main(app);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn toggle_popover(app: &AppHandle, anchor: Option<PhysicalPosition<i32>>) {
    let Some(w) = app.get_webview_window(POPOVER_LABEL) else {
        return;
    };
    let visible = w.is_visible().unwrap_or(false);
    if visible {
        let _ = w.hide();
    } else {
        if let Some(p) = anchor {
            // Clamp so the popover doesn't fall off the right edge of the
            // primary monitor.
            let p = clamp_to_monitor(&w, p);
            let _ = w.set_position(p);
        }
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn clamp_to_monitor(w: &WebviewWindow, p: PhysicalPosition<i32>) -> PhysicalPosition<i32> {
    if let Ok(Some(monitor)) = w.current_monitor() {
        let m_size = monitor.size();
        let m_pos = monitor.position();
        let right_limit = m_pos.x + m_size.width as i32 - POPOVER_W - 8;
        let bottom_limit = m_pos.y + m_size.height as i32 - POPOVER_H - 8;
        let x = p.x.min(right_limit).max(m_pos.x + 8);
        let y = p.y.min(bottom_limit).max(m_pos.y + 8);
        PhysicalPosition::new(x, y)
    } else {
        p
    }
}

/// Wire the main window's close button to HIDE the window instead of
/// quitting the app, so Observer keeps running in the menu bar.
pub fn intercept_main_close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        let w_for_handler = w.clone();
        w.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = w_for_handler.hide();
            }
        });
    }
}
