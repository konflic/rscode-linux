//! Manual updates for the amd64 Debian package.

mod deb;
pub mod unattended_restart;

use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context as _, bail};
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global};

const CURL: &str = "/usr/bin/curl";
pub(crate) const RELEASE_REPOSITORY: &str = "konflic/rscode-linux";

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Uninitialized,
    Disabled(DisablementReason),
    /// `error` and `not_available` are one-time: the state keeps neither after its event.
    Idle { error: Option<String>, not_available: bool },
    CheckingForUpdates { explicit: bool },
    /// An update awaiting explicit confirmation.
    AvailableForDownload { update: Update },
    /// `started_at` is `startTime`, for the tooltip's speed and time remaining.
    Downloading { update: Update, explicit: bool, downloaded_bytes: u64, total_bytes: Option<u64>, started_at: std::time::Instant },
    Downloaded { update: Update },
    Ready { update: Update, app: PathBuf },
    Restarting { update: Update, app: PathBuf },
}

impl State {
    /// `StateType`, the value of the `updateState` context key.
    pub fn type_name(&self) -> &'static str {
        match self {
            State::Uninitialized => "uninitialized",
            State::Disabled(_) => "disabled",
            State::Idle { .. } => "idle",
            State::CheckingForUpdates { .. } => "checking for updates",
            State::AvailableForDownload { .. } => "available for download",
            State::Downloading { .. } => "downloading",
            State::Downloaded { .. } => "downloaded",
            State::Ready { .. } => "ready",
            State::Restarting { .. } => "restarting",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DisablementReason {
    /// Not running from an app bundle (a build folder), as upstream out of sources.
    NotBuilt,
    ManuallyDisabled,
    RestartRequired,
    /// No Debian version in product.json.
    MissingConfiguration,
}

/// `IUpdate`: one build in the feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    /// The stable release tag.
    pub version: String,
    /// The Debian version.
    pub product_version: String,
    /// When the build was packaged, in ms since the epoch: a later build is newer.
    pub timestamp: i64,
    /// The release asset in the fork.
    pub url: String,
    pub sha256hash: String,
}

/// GETs the feed through curl (redirects followed, as a GitHub `releases/latest/download` URL needs): status and body.
pub fn fetch_feed(url: &str) -> anyhow::Result<(u16, Vec<u8>)> {
    let mut command = Command::new(CURL);
    exthost::hide_console(&mut command);
    let output = command.args(["-q", "-sSL", "--proto", "=https", "--max-filesize", "4194304", "--max-time", "30", "-w", "\n%{http_code}", url]).output()?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    let split = output.stdout.iter().rposition(|byte| *byte == b'\n').context("curl wrote no status")?;
    let status = std::str::from_utf8(&output.stdout[split + 1..])?.parse()?;
    Ok((status, output.stdout[..split].to_vec()))
}

pub struct UpdateService {
    state: State,
    disabled: Option<bool>,
    check_id: u64,
    version: Option<String>,
}

impl EventEmitter<State> for UpdateService {}

struct GlobalUpdateService(Entity<UpdateService>);

impl Global for GlobalUpdateService {}

/// The service, created with the first window.
pub fn service(cx: &mut App) -> Entity<UpdateService> {
    if let Some(global) = cx.try_global::<GlobalUpdateService>() {
        return global.0.clone();
    }
    let entity = cx.new(|_| UpdateService {
        state: State::Uninitialized,
        disabled: None,
        check_id: 0,
        version: crate::product::get("debVersion").as_str().map(str::to_owned),
    });
    cx.set_global(GlobalUpdateService(entity.clone()));
    entity
}

impl UpdateService {
    pub fn state(&self) -> &State {
        &self.state
    }

    fn set_state(&mut self, state: State, cx: &mut Context<Self>) {
        if self.state.type_name() != state.type_name() {
            eprintln!("[update] update#setState {}", state.type_name());
        }
        self.state = state.clone();
        cx.emit(state);
        cx.notify();
        if let State::Idle { .. } = self.state {
            self.state = State::Idle { error: None, not_available: false };
        }
    }

    /// An inherited "default" or "start" preference must never enable background checks.
    pub fn reconfigure(&mut self, mode: &str, cx: &mut Context<Self>) {
        let disabled = mode == "none";
        if self.disabled == Some(disabled) { return; }
        self.disabled = Some(disabled);
        // The approved APT transaction cannot be canceled by a settings change. Keep
        // it exclusive and apply the latest preference once it completes.
        if matches!(self.state, State::Downloading { .. } | State::Disabled(DisablementReason::RestartRequired)) {
            return;
        }
        let state = match &self.version {
            None => State::Disabled(DisablementReason::NotBuilt),
            Some(version) if version.is_empty() => State::Disabled(DisablementReason::MissingConfiguration),
            Some(_) if disabled => State::Disabled(DisablementReason::ManuallyDisabled),
            Some(_) => State::Idle { error: None, not_available: false },
        };
        self.set_state(state, cx);
    }

    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        let (State::Idle { .. }, Some(version)) = (&self.state, self.version.clone()) else { return };
        self.set_state(State::CheckingForUpdates { explicit: true }, cx);
        self.check_id += 1;
        let check_id = self.check_id;
        let check = cx.background_spawn(async move { deb::check(&version) });
        cx.spawn(async move |this, cx| {
            let result = check.await;
            let _ = this.update(cx, |this, cx| {
                if this.check_id != check_id || !matches!(this.state, State::CheckingForUpdates { .. }) { return; }
                let state = match result {
                    Ok(Some(update)) => State::AvailableForDownload { update },
                    Ok(None) => State::Idle { error: None, not_available: true },
                    Err(error) => State::Idle { error: Some(format!("{error:#}")), not_available: false },
                };
                this.set_state(state, cx);
            });
        }).detach();
    }

    pub fn confirm_update(&mut self, offered: Update, approved: bool, cx: &mut Context<Self>) {
        if !matches!(&self.state, State::AvailableForDownload { update } if *update == offered) { return; }
        if !approved {
            self.set_state(State::Idle { error: None, not_available: false }, cx);
            return;
        }
        self.set_state(State::Downloading { update: offered.clone(), explicit: true, downloaded_bytes: 0, total_bytes: None, started_at: std::time::Instant::now() }, cx);
        let install = cx.background_spawn(async move { deb::install(&offered).map(|()| offered) });
        cx.spawn(async move |this, cx| {
            let result = install.await;
            let _ = this.update(cx, |this, cx| this.finish_install(result, cx));
        }).detach();
    }

    fn finish_install(&mut self, result: anyhow::Result<Update>, cx: &mut Context<Self>) {
        match result {
            Ok(update) => {
                self.version = Some(update.product_version.clone());
                self.set_state(State::Downloaded { update }, cx);
                self.set_state(State::Disabled(DisablementReason::RestartRequired), cx);
            }
            Err(error) => {
                self.set_state(State::Idle { error: Some(format!("{error:#}")), not_available: false }, cx);
                if self.disabled == Some(true) {
                    self.set_state(State::Disabled(DisablementReason::ManuallyDisabled), cx);
                }
            }
        }
    }

    pub fn begin_restart(&mut self, cx: &mut Context<Self>) -> bool {
        let State::Ready { update, app } = &self.state else { return false };
        let state = State::Restarting { update: update.clone(), app: app.clone() };
        self.set_state(state, cx);
        true
    }

    pub fn cancel_restart(&mut self, cx: &mut Context<Self>) {
        if let State::Restarting { update, app } = &self.state {
            let state = State::Ready { update: update.clone(), app: app.clone() };
            self.set_state(state, cx);
        }
    }
}

#[cfg(test)]
mod tests;
