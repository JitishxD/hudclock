use std::{
    io,
    time::{Duration, Instant},
};

use gpui::{Context, Task, WindowBounds};

use crate::{
    desktop::Desktop,
    settings::{self, MIN_HUD_SIZE, Settings},
};

const REMINDER_DURATION: Duration = Duration::from_secs(4);

pub struct Model {
    pub settings: Settings,
    pub desktop: Option<Desktop>,
    pub at_login: bool,
    pub error: Option<String>,
    pub read_only: bool,
    reminder_until: Option<Instant>,
    save_task: Option<Task<()>>,
}

impl Model {
    pub fn new(
        loaded: io::Result<Settings>,
        desktop: Option<Desktop>,
        cx: &mut Context<Self>,
    ) -> Self {
        let read_only = loaded.is_err();
        let mut settings = loaded.unwrap_or_else(|err| {
            eprintln!("Could not load settings: {err}");
            Settings::default()
        });
        let mut error = None;
        if let Some(d) = &desktop {
            if let Err(err) = d.set_pinned(settings.pinned) {
                error = Some(err.to_string());
                settings.pinned = false;
            }
        } else {
            error = Some("Windows controls unavailable".into());
            settings.click_through = false;
        }
        let mut model = Self {
            settings,
            desktop,
            at_login: settings::at_login(),
            error,
            read_only,
            reminder_until: None,
            save_task: None,
        };
        if let Err(err) = model.apply_visibility() {
            model.settings.click_through = false;
            model.settings.hide_taskbar[0] = false;
            let _ = model.apply_visibility();
            model.error = Some(err.to_string());
        }
        model.update_reminder();
        cx.on_app_quit(|model, _| {
            model.flush();
            async {}
        })
        .detach();
        cx.on_release(|model, _| model.flush()).detach();
        model
    }

    fn apply_visibility(&mut self) -> io::Result<()> {
        let Some(desktop) = &mut self.desktop else {
            return Ok(());
        };
        let s = &self.settings;
        let i = usize::from(s.click_through);
        desktop.set_visibility(s.hide_taskbar[i], s.show_tray[i], s.click_through)
    }

    fn update_reminder(&mut self) {
        self.reminder_until = (self.settings.click_through && self.settings.notice)
            .then(|| Instant::now() + REMINDER_DURATION);
    }

    pub fn reminder_progress(&self, now: Instant) -> Option<f32> {
        let remaining = self.reminder_until?.saturating_duration_since(now);
        (!remaining.is_zero()).then(|| remaining.div_duration_f32(REMINDER_DURATION))
    }

    pub fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        let old = self.settings.clone();
        change(&mut self.settings);
        let s = &self.settings;
        if old == *s {
            return;
        }
        self.error = None;
        if self.desktop.is_none() && (s.pinned != old.pinned || s.click_through) {
            self.settings = old;
            self.error = Some("Windows controls unavailable".into());
            cx.notify();
            return;
        }
        if s.pinned != old.pinned
            && let Some(d) = &self.desktop
            && let Err(err) = d.set_pinned(s.pinned)
        {
            self.settings.pinned = old.pinned;
            self.error = Some(err.to_string());
        }
        if (old.click_through != self.settings.click_through
            || old.show_tray != self.settings.show_tray
            || old.hide_taskbar != self.settings.hide_taskbar)
            && let Err(err) = self.apply_visibility()
        {
            self.settings.click_through = old.click_through;
            self.settings.show_tray = old.show_tray;
            self.settings.hide_taskbar = old.hide_taskbar;
            let _ = self.apply_visibility();
            self.error = Some(err.to_string());
        }
        if old.click_through != self.settings.click_through {
            self.settings.hide_toolbar = false;
        }
        if old.click_through != self.settings.click_through || old.notice != self.settings.notice {
            self.update_reminder();
        }
        self.schedule_save(cx);
        cx.notify();
    }

    pub fn remember_bounds(&mut self, bounds: WindowBounds, cx: &mut Context<Self>) {
        if self.settings.fitted() || self.desktop.as_ref().is_some_and(Desktop::is_fitted) {
            return;
        }
        let rect = bounds.get_bounds();
        if rect.size.width < MIN_HUD_SIZE.width || rect.size.height < MIN_HUD_SIZE.height {
            return;
        }
        self.settings.bounds = Some(rect);
        self.settings.maximized = matches!(bounds, WindowBounds::Maximized(_));
        self.schedule_save(cx);
    }

    fn schedule_save(&mut self, cx: &mut Context<Self>) {
        if !self.read_only {
            self.save_task = Some(cx.spawn(async |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let _ = this.update(cx, |m, cx| {
                    m.flush();
                    cx.notify();
                });
            }));
        }
    }

    fn flush(&mut self) {
        if self.save_task.take().is_some()
            && let Err(err) = self.settings.save()
        {
            eprintln!("Could not save preferences: {err}");
            self.error = Some("Could not save preferences".into());
        }
    }
}

#[test]
fn reminder_counts_down_and_cancels_on_unlock() {
    let mut model = Model {
        settings: Settings {
            click_through: true,
            ..Default::default()
        },
        desktop: None,
        at_login: false,
        error: None,
        read_only: false,
        reminder_until: None,
        save_task: None,
    };
    model.update_reminder();
    let end = model.reminder_until.unwrap();
    assert_eq!(model.reminder_progress(end - REMINDER_DURATION), Some(1.));
    assert_eq!(
        model.reminder_progress(end - REMINDER_DURATION / 2),
        Some(0.5)
    );
    assert_eq!(model.reminder_progress(end), None);

    model.settings.click_through = false;
    model.update_reminder();
    assert_eq!(model.reminder_progress(end - REMINDER_DURATION / 2), None);
}
