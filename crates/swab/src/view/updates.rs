use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div,
};
use swab_core::update::Version;

use super::{Colors, Phase, Swab};
use crate::update::Updater;

const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum UpdateState {
    #[default]
    Unknown,
    Checking,
    UpToDate,
    Available(Version),
    Installing(Version),
    Failed(Version, String),
}

impl Swab {
    pub(super) fn check_for_update_if_due(&mut self, cx: &mut Context<Self>) {
        let Some(updater) = self.startup.updater.clone() else {
            return;
        };
        let busy = matches!(
            self.update,
            UpdateState::Checking | UpdateState::Installing(_) | UpdateState::Available(_)
        );
        let due = self
            .update_checked_at
            .is_none_or(|at| at.elapsed() >= CHECK_EVERY);
        if busy || !due {
            return;
        }

        self.update = UpdateState::Checking;
        self.update_checked_at = Some(Instant::now());

        let work = cx.background_spawn(async move { updater.check() });
        self.update_task = Some(cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |this, cx| {
                this.update = match found {
                    Ok(Some(version)) => UpdateState::Available(version),
                    Ok(None) | Err(_) => UpdateState::UpToDate,
                };
                cx.notify();
            });
        }));
    }

    pub(super) fn install_update(&mut self, cx: &mut Context<Self>) {
        let version = match &self.update {
            UpdateState::Available(version) | UpdateState::Failed(version, _) => *version,
            _ => return,
        };
        let Some(updater) = self.startup.updater.clone() else {
            return;
        };
        if matches!(self.phase, Phase::Cleaning(_)) {
            return;
        }

        self.update = UpdateState::Installing(version);
        cx.notify();

        let work = cx.background_spawn(async move { updater.update(version) });
        self.update_task = Some(cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| match done {
                Ok(()) => cx.quit(),
                Err(why) => {
                    this.update = UpdateState::Failed(version, why);
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn update_row(
        &self,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let cleaning = matches!(self.phase, Phase::Cleaning(_));
        let (text, button) = match &self.update {
            UpdateState::Available(version) => {
                (format!("Swab {version} is available"), Some("Update"))
            }
            UpdateState::Installing(version) => (format!("Installing Swab {version}…"), None),
            UpdateState::Failed(version, why) => (
                format!(
                    "Swab {version} could not be installed: {why}. This version keeps running."
                ),
                Some("Try Again"),
            ),
            _ => return None,
        };

        let button = button.map(|label| {
            div().debug_selector(|| "update-button".into()).child(
                Button::new("update")
                    .xsmall()
                    .primary()
                    .label(label)
                    .disabled(cleaning)
                    .on_click(cx.listener(|this, _, _, cx| this.install_update(cx))),
            )
        });

        Some(
            h_flex()
                .debug_selector(|| "update-row".into())
                .justify_between()
                .gap_2()
                .px_4()
                .py_1p5()
                .border_t_1()
                .border_color(colors.border)
                .text_xs()
                .child(div().flex_1().min_w_0().child(text))
                .when_some(button, |row, button| row.child(button)),
        )
    }
}

pub(crate) fn updater_for_this_copy() -> Option<Arc<Updater>> {
    let updater = Updater::for_this_copy()?;
    crate::update::remove_leftovers(&updater.bundle);

    Some(Arc::new(updater))
}
