#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clock;
mod desktop;
mod model;
mod settings;
mod ui;

use gpui::{App, AppContext, WindowBackgroundAppearance, WindowOptions};
use settings::Settings;

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let loaded = Settings::load();
        let (bounds, display_id) = loaded
            .as_ref()
            .unwrap_or(&Settings::default())
            .initial_bounds(cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            display_id,
            window_min_size: Some(settings::MIN_HUD_SIZE),
            titlebar: None,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let open = cx.open_window(options, move |window, cx| {
            window.set_window_title("HudClock");
            window.on_window_should_close(cx, |_, cx| {
                cx.quit();
                false
            });
            cx.new(|cx| ui::Hud::new(loaded, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(err) = open.await {
                eprintln!("Could not open HudClock: {err}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
