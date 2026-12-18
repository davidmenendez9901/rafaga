//! Menu bar (tray) icon with an error badge, plus the Dock badge.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager as _, Wry};

use crate::{AppState, Settings};

const TRAY_ID: &str = "main";

fn icon(errors: bool) -> Image<'static> {
    if errors {
        tauri::include_image!("icons/tray-error.png")
    } else {
        tauri::include_image!("icons/tray.png")
    }
}

/// Menu texts in the app language.
struct Labels {
    show: &'static str,
    pause_all: &'static str,
    resume_all: &'static str,
    quit: &'static str,
}

pub fn language(settings: &Settings) -> &'static str {
    match settings.language.as_str() {
        "es" => "es",
        "en" => "en",
        _ => match sys_locale::get_locale() {
            Some(l) if l.to_lowercase().starts_with("es") => "es",
            _ => "en",
        },
    }
}

fn labels(lang: &str) -> Labels {
    if lang == "es" {
        Labels {
            show: "Mostrar Ráfaga",
            pause_all: "Pausar todo",
            resume_all: "Reanudar todo",
            quit: "Salir de Ráfaga",
        }
    } else {
        Labels {
            show: "Show Ráfaga",
            pause_all: "Pause all",
            resume_all: "Resume all",
            quit: "Quit Ráfaga",
        }
    }
}

fn menu(app: &AppHandle, lang: &str) -> tauri::Result<Menu<Wry>> {
    let l = labels(lang);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", l.show, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "pause_all", l.pause_all, true, None::<&str>)?,
            &MenuItem::with_id(app, "resume_all", l.resume_all, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some(l.quit))?,
        ],
    )
}

pub fn create(app: &AppHandle, lang: &str) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon(false))
        .tooltip("Ráfaga")
        .menu(&menu(app, lang)?)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, ev| {
            let manager = app.state::<AppState>().manager.clone();
            match ev.id().as_ref() {
                "show" => show_main(app),
                "pause_all" => {
                    tauri::async_runtime::spawn(async move {
                        let _ = manager.pause_all().await;
                    });
                }
                "resume_all" => {
                    let _ = manager.resume_all();
                }
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

/// Rebuilds the menu after a language change.
pub fn set_language(app: &AppHandle, lang: &str) {
    if let (Some(tray), Ok(m)) = (app.tray_by_id(TRAY_ID), menu(app, lang)) {
        let _ = tray.set_menu(Some(m));
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Shows the number of failed downloads on the menu bar icon and the Dock.
pub fn set_errors(app: &AppHandle, failed: usize) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon_templated(Some(icon(failed > 0)));
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_badge_count((failed > 0).then_some(failed as i64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_choice() {
        let mut s = Settings {
            language: "es".into(),
            ..Default::default()
        };
        assert_eq!(language(&s), "es");
        s.language = "en".into();
        assert_eq!(language(&s), "en");
        assert_eq!(labels("es").quit, "Salir de Ráfaga");
    }

    #[test]
    fn icons_decode() {
        assert_eq!(icon(false).width(), 64);
        assert_eq!(icon(true).height(), 64);
    }
}
