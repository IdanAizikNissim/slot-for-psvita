//! RetroAchievements in slot. (the `achievements` feature, which slot-vita
//! turns on): the slot-achievements service, signing in from Tools >
//! RetroAchievements, a banner as an achievement unlocks, the game menu's
//! Achievements page and the shelf's sync icon. Everything here is inert
//! until `start` is called, and always without the feature.

use std::collections::VecDeque;
use std::path::PathBuf;

use slot_input::Millis;
use slot_retro::RetroCore;
use slot_store::Platform;

/// How long a banner shows, sliding in and out included.
pub const BANNER_MS: Millis = 4500;

/// What a banner says. `badge` is a cached PNG, read off the render thread
/// when the banner is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub title: String,
    pub detail: String,
    pub badge: Option<PathBuf>,
}

/// One row of the game's Achievements page.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub points: u32,
    pub badge: Option<PathBuf>,
    pub earned: bool,
}

/// What the Achievements page shows: the visible rows (the picked one
/// marked), the rows a page either side (to build ahead), and the heading.
#[derive(Clone, Debug, PartialEq)]
pub struct ListView {
    pub rows: Vec<ListRow>,
    pub picked: usize,
    pub ahead: Vec<ListRow>,
    pub heading: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameList {
    pub title: String,
    pub rows: Vec<ListRow>,
}

impl GameList {
    pub fn earned(&self) -> usize {
        self.rows.iter().filter(|r| r.earned).count()
    }

    /// "3 of 24 earned, 25 of 300 points".
    pub fn summary(&self) -> String {
        let points: u32 = self.rows.iter().map(|r| r.points).sum();
        let got: u32 = self
            .rows
            .iter()
            .filter(|r| r.earned)
            .map(|r| r.points)
            .sum();
        format!(
            "{} of {} earned, {got} of {points} points",
            self.earned(),
            self.rows.len()
        )
    }
}

/// The shelf's sync icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncIcon {
    /// Preparing games, downloading badges or sending unlocks.
    Busy,
    /// Unlocks wait for the internet, or something needs attention.
    Waiting,
}

/// RetroAchievements' console for a shelf, if it has achievements here.
pub fn console(platform: Platform) -> Option<u32> {
    match platform {
        Platform::Gb => Some(4),
        Platform::Gba => Some(5),
        Platform::Gbc => Some(6),
        _ => None,
    }
}

#[derive(Default)]
pub struct Ra {
    #[cfg(feature = "achievements")]
    live: Option<live::Live>,
    /// Banners waiting to be shown, oldest first.
    banners: VecDeque<Banner>,
}

#[cfg(feature = "achievements")]
mod live {
    use std::path::PathBuf;
    use std::sync::mpsc::Receiver;

    use slot_achievements::{Service, SignIn};

    pub(super) enum Then {
        /// Signed in: start the service for the account.
        Start,
        /// Signing out: forget the token once the old service is down.
        SignOut,
    }

    pub(super) struct Live {
        pub root: PathBuf,
        pub service: Option<Service>,
        pub stopping: Option<(Service, Then)>,
        pub signing: Option<Receiver<SignIn>>,
        pub account: Option<String>,
        pub username: String,
        pub password: String,
        pub note: Option<&'static str>,
    }
}

#[cfg(feature = "achievements")]
impl Ra {
    /// Starts the service for the account in Config/retroachievements.toml,
    /// if any (and stays ready to sign in otherwise).
    pub fn start(&mut self, root: PathBuf) {
        let account = slot_achievements::account(&root);
        let username = slot_achievements::configured(&root).unwrap_or_default();
        let service = slot_achievements::Service::start(root.clone());
        self.live = Some(live::Live {
            root,
            service: Some(service),
            stopping: None,
            signing: None,
            account,
            username,
            password: String::new(),
            note: None,
        });
    }

    pub fn on(&self) -> bool {
        self.live.is_some()
    }

    pub fn signed_in(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.account.is_some())
    }

    fn busy(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| l.signing.is_some() || l.stopping.is_some())
    }

    /// Polls sign-in and sign-out, and takes the service's notices.
    pub fn tick(&mut self) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if let Some(rx) = &live.signing {
            if let Ok(answer) = rx.try_recv() {
                live.signing = None;
                use slot_achievements::SignIn;
                match answer {
                    SignIn::Done(name) => {
                        live.account = Some(name.clone());
                        live.username = name;
                        live.password.clear();
                        live.note = None;
                        if let Some(old) = live.service.take() {
                            live.stopping = Some((old, live::Then::Start));
                        }
                    }
                    SignIn::Refused => live.note = Some("Wrong Name or Password"),
                    SignIn::Offline => live.note = Some("No Connection"),
                    SignIn::Failed => live.note = Some("Sign In Failed"),
                }
            }
        }
        if let Some((old, _)) = &live.stopping {
            if old.flush_ready() && old.shutdown_ready() {
                let (_, then) = live.stopping.take().expect("stopping");
                if let live::Then::SignOut = then {
                    if let Err(e) = slot_achievements::sign_out(&live.root) {
                        eprintln!("slot: achievements: sign out: {e}");
                    }
                    live.account = None;
                }
                live.service = Some(slot_achievements::Service::start(live.root.clone()));
            }
        }
        if let Some(service) = &live.service {
            for _ in 0..4 {
                let Some(notice) = service.take_notice() else {
                    break;
                };
                self.banners.push_back(Banner {
                    title: notice.title,
                    detail: notice.detail,
                    badge: notice.badge.filter(|p| p.exists()),
                });
            }
        }
    }

    pub fn set_username(&mut self, name: &str) {
        if let Some(live) = self.live.as_mut() {
            live.username = name.trim().to_string();
            live.note = None;
        }
    }

    pub fn set_password(&mut self, password: &str) {
        if let Some(live) = self.live.as_mut() {
            live.password = password.to_string();
            live.note = None;
        }
    }

    pub fn username(&self) -> String {
        self.live
            .as_ref()
            .map(|l| l.username.clone())
            .unwrap_or_default()
    }

    /// Signs in with the name and password typed, on a thread. False when
    /// either is missing or one is already under way.
    pub fn sign_in(&mut self) -> bool {
        let busy = self.busy();
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        if busy || live.username.is_empty() || live.password.is_empty() {
            return false;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (root, name, password) = (
            live.root.clone(),
            live.username.clone(),
            live.password.clone(),
        );
        let spawned = std::thread::Builder::new()
            .name("slot-ra-signin".into())
            .spawn(move || {
                let _ = tx.send(slot_achievements::sign_in(&root, &name, &password));
            });
        match spawned {
            Ok(_) => {
                live.signing = Some(rx);
                live.note = None;
                true
            }
            Err(_) => false,
        }
    }

    /// Signs out once the service has saved and stopped.
    pub fn sign_out(&mut self) -> bool {
        let busy = self.busy();
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        if busy || live.account.is_none() {
            return false;
        }
        match live.service.take() {
            Some(old) => live.stopping = Some((old, live::Then::SignOut)),
            None => return false,
        }
        true
    }

    /// The values the menu shows: the Tools row, the account (or the name
    /// typed), the sync status (or the password's dots), and Sign In's.
    pub fn texts(&self) -> [String; 4] {
        let Some(live) = self.live.as_ref() else {
            return Default::default();
        };
        let signing = live.signing.is_some();
        let stopping = live.stopping.is_some();
        let tools = match (&live.account, signing, stopping) {
            (_, true, _) => "Signing In".to_string(),
            (Some(_), _, true) => "Signing Out".to_string(),
            (Some(name), _, _) => name.clone(),
            (None, _, _) => "Off".to_string(),
        };
        match &live.account {
            Some(name) => [tools, name.clone(), self.status_text(), String::new()],
            None => {
                let user = match live.username.is_empty() {
                    true => "Not Set".to_string(),
                    false => live.username.clone(),
                };
                let dots = match live.password.chars().count() {
                    0 => "Not Set".to_string(),
                    n => "\u{2022}".repeat(n.min(12)),
                };
                let sign_in = match (signing, live.note) {
                    (true, _) => "Signing In".to_string(),
                    (false, Some(note)) => note.to_string(),
                    (false, None) => String::new(),
                };
                [tools, user, dots, sign_in]
            }
        }
    }

    fn status_text(&self) -> String {
        use slot_achievements::{SyncDetail, SyncStatus};
        let Some(live) = self.live.as_ref() else {
            return String::new();
        };
        if live.stopping.is_some() {
            return "Signing Out".into();
        }
        let Some(service) = &live.service else {
            return String::new();
        };
        let progress = service
            .sync_progress()
            .map(|p| format!(" {p}%"))
            .unwrap_or_default();
        match (service.sync_status(), service.sync_detail()) {
            (SyncStatus::Disabled, _) => "Off".into(),
            (SyncStatus::Syncing, SyncDetail::Games) => format!("Preparing Games{progress}"),
            (SyncStatus::Syncing, SyncDetail::Badges) => format!("Getting Badges{progress}"),
            (SyncStatus::Syncing, _) => "Syncing".into(),
            (SyncStatus::Ready, _) => "Up to Date".into(),
            (SyncStatus::Offline, _) if service.sync_pending() => "Offline, Unlocks Waiting".into(),
            (SyncStatus::Offline, _) => "Offline".into(),
            (SyncStatus::Attention, SyncDetail::Login) => "Sign In Again".into(),
            (SyncStatus::Attention, SyncDetail::Server) => "Server Error".into(),
            (SyncStatus::Attention, SyncDetail::Storage) => "Cannot Save".into(),
            (SyncStatus::Attention, _) => "Needs Attention".into(),
        }
    }

    /// The core, tracked for achievements when signed in on a system that
    /// has them.
    pub fn track(&self, core: Box<dyn RetroCore>, platform: Platform) -> Box<dyn RetroCore> {
        let service = self.live.as_ref().and_then(|l| l.service.as_ref());
        match (service, console(platform)) {
            (Some(service), Some(console)) if self.signed_in() => {
                service.wrap_for_console(core, console)
            }
            _ => core,
        }
    }

    /// The game being played and its achievements, once its set is known.
    pub fn game_list(&self) -> Option<GameList> {
        let view = self.live.as_ref()?.service.as_ref()?.game_view()?;
        (!view.achievements.is_empty()).then(|| GameList {
            title: view.title,
            rows: view
                .achievements
                .into_iter()
                .map(|a| ListRow {
                    id: a.id,
                    title: a.title,
                    description: a.description,
                    points: a.points,
                    badge: a.badge,
                    earned: a.earned,
                })
                .collect(),
        })
    }

    pub fn sync_icon(&self) -> Option<SyncIcon> {
        use slot_achievements::SyncStatus;
        let live = self.live.as_ref()?;
        live.account.as_ref()?;
        let service = live.service.as_ref()?;
        match service.sync_status() {
            SyncStatus::Syncing => Some(SyncIcon::Busy),
            SyncStatus::Offline if service.sync_pending() => Some(SyncIcon::Waiting),
            SyncStatus::Attention => Some(SyncIcon::Waiting),
            _ => None,
        }
    }
}

#[cfg(not(feature = "achievements"))]
impl Ra {
    pub fn start(&mut self, _root: PathBuf) {}

    pub fn on(&self) -> bool {
        false
    }

    pub fn signed_in(&self) -> bool {
        false
    }

    pub fn tick(&mut self) {}

    pub fn set_username(&mut self, _name: &str) {}

    pub fn set_password(&mut self, _password: &str) {}

    pub fn username(&self) -> String {
        String::new()
    }

    pub fn sign_in(&mut self) -> bool {
        false
    }

    pub fn sign_out(&mut self) -> bool {
        false
    }

    pub fn texts(&self) -> [String; 4] {
        Default::default()
    }

    pub fn track(&self, core: Box<dyn RetroCore>, _platform: Platform) -> Box<dyn RetroCore> {
        core
    }

    pub fn game_list(&self) -> Option<GameList> {
        None
    }

    pub fn sync_icon(&self) -> Option<SyncIcon> {
        None
    }
}

impl Ra {
    pub fn next_banner(&mut self) -> Option<Banner> {
        self.banners.pop_front()
    }

    #[cfg(test)]
    pub(crate) fn push_banner(&mut self, banner: Banner) {
        self.banners.push_back(banner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_sums_what_was_earned() {
        let row = |id, points, earned| ListRow {
            id,
            title: String::new(),
            description: String::new(),
            points,
            badge: None,
            earned,
        };
        let list = GameList {
            title: "Game".into(),
            rows: vec![row(1, 5, true), row(2, 10, false), row(3, 25, true)],
        };
        assert_eq!(list.earned(), 2);
        assert_eq!(list.summary(), "2 of 3 earned, 30 of 40 points");
    }

    #[test]
    fn only_game_boy_systems_have_achievements_here() {
        assert_eq!(console(Platform::Gb), Some(4));
        assert_eq!(console(Platform::Gba), Some(5));
        assert_eq!(console(Platform::Gbc), Some(6));
        assert_eq!(console(Platform::Gbav), None);
    }

    #[test]
    fn without_start_nothing_is_on() {
        let mut ra = Ra::default();
        assert!(!ra.on() && !ra.signed_in() && !ra.sign_in() && !ra.sign_out());
        assert_eq!(ra.texts(), <[String; 4]>::default());
        assert!(ra.game_list().is_none() && ra.sync_icon().is_none());
        ra.push_banner(Banner {
            title: "A".into(),
            detail: String::new(),
            badge: None,
        });
        assert!(ra.next_banner().is_some() && ra.next_banner().is_none());
    }
}
