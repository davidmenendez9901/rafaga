//! Menu bar / notification area (tray) icon with an error badge, plus the
//! Dock badge on macOS (Windows has no app badge: the tray icon gets a red
//! dot and the tooltip the count).

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager as _, Wry};

use crate::{AppState, Settings};

const TRAY_ID: &str = "main";

/// macOS: black template glyphs the system tints for the menu bar.
#[cfg(target_os = "macos")]
fn icon(errors: bool) -> Image<'static> {
    if errors {
        tauri::include_image!("icons/tray-error.png")
    } else {
        tauri::include_image!("icons/tray.png")
    }
}

/// Windows/Linux: templates do not exist there and a black glyph vanishes
/// on a dark taskbar, so the colour app icon is used, with a red dot when
/// downloads failed.
#[cfg(not(target_os = "macos"))]
fn icon(errors: bool) -> Image<'static> {
    if errors {
        badged(&tauri::include_image!("icons/32x32.png"))
    } else {
        tauri::include_image!("icons/32x32.png")
    }
}

/// A copy of `base` with the error dot.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn badged(base: &Image<'_>) -> Image<'static> {
    let (w, h) = (base.width(), base.height());
    let mut rgba = base.rgba().to_vec();
    paint_badge(&mut rgba, w, h);
    Image::new_owned(rgba, w, h)
}

/// Paints a red dot with a white ring in the bottom-right corner of an
/// RGBA image (about 45% of its width).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn paint_badge(rgba: &mut [u8], width: u32, height: u32) {
    let size = width.min(height) as f32;
    let r = size * 0.225;
    let (cx, cy) = (width as f32 - r - 0.5, height as f32 - r - 0.5);
    for y in 0..height {
        for x in 0..width {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let color = if d <= r - size * 0.06 {
                [0xE5, 0x39, 0x35, 0xFF]
            } else if d <= r {
                [0xFF, 0xFF, 0xFF, 0xFF]
            } else {
                continue;
            };
            let i = ((y * width + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&color);
        }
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

/// Shows failed downloads on the tray icon (and the Dock on macOS).
pub fn set_errors(app: &AppHandle, failed: usize) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon_templated(Some(icon(failed > 0)));
        let _ = tray.set_tooltip(Some(if failed > 0 {
            format!("Ráfaga ({failed} ✕)")
        } else {
            "Ráfaga".to_owned()
        }));
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_badge_count((failed > 0).then_some(failed as i64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_icon_gets_a_badge() {
        let base = tauri::include_image!("icons/32x32.png");
        let out = badged(&base);
        assert_eq!((out.width(), out.height()), (base.width(), base.height()));
        assert_ne!(out.rgba(), base.rgba());
    }

    #[test]
    fn badge_fills_the_corner_only() {
        let (w, h) = (32u32, 32u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        paint_badge(&mut rgba, w, h);
        let px = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        assert_eq!(px(0, 0), [0, 0, 0, 0]);
        assert_eq!(px(w - 8, h - 8), [0xE5, 0x39, 0x35, 0xFF]);
        assert_eq!(px(8, h - 8), [0, 0, 0, 0]);
    }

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
        // macOS: the @2x template glyphs; elsewhere the colour app icon.
        let size = if cfg!(target_os = "macos") { 64 } else { 32 };
        assert_eq!(icon(false).width(), size);
        assert_eq!(icon(true).height(), size);
    }
}
