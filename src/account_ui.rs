//! Account-owned UI data, separate from shared appearance and window preferences.
use crate::settings::{LibraryShelf, LibrarySort, SessionState, Settings};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    search_history: Vec<String>,
    pinned_contexts: Vec<String>,
    liked_songs_pinned: bool,
    sidebar_order: Vec<String>,
    library_sort: BTreeMap<LibraryShelf, LibrarySort>,
    library_by_you: bool,
    engine_quality: Option<spotcore::AudioQuality>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self::capture(&Settings::default())
    }
}

impl Preferences {
    pub(crate) fn capture(settings: &Settings) -> Self {
        Self {
            search_history: settings.search_history.clone(),
            pinned_contexts: settings.pinned_contexts.clone(),
            liked_songs_pinned: settings.liked_songs_pinned,
            sidebar_order: settings.sidebar_order.clone(),
            library_sort: settings.library_sort.clone(),
            library_by_you: settings.library_by_you,
            engine_quality: settings.engine_quality,
        }
    }

    pub(crate) fn apply(&self, settings: &mut Settings) {
        settings.search_history.clone_from(&self.search_history);
        settings.pinned_contexts.clone_from(&self.pinned_contexts);
        settings.liked_songs_pinned = self.liked_songs_pinned;
        settings.sidebar_order.clone_from(&self.sidebar_order);
        settings.library_sort.clone_from(&self.library_sort);
        settings.library_by_you = self.library_by_you;
        settings.engine_quality = self.engine_quality;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub avatar: Option<String>,
    pub session: SessionState,
    pub preferences: Preferences,
}

pub struct Loaded {
    pub state: State,
    pub history: crate::history::History,
}

pub(crate) async fn load(dirs: &crate::paths::AppDirs, account: &str) -> Loaded {
    let state = crate::account_cache::read(&dirs.account_ui_file(account), account).await;
    let dirs = dirs.clone();
    let account = account.to_owned();
    tokio::task::spawn_blocking(move || {
        let history_path = dirs.account_history_file(&account);
        let has_history = history_path.exists();
        let history = crate::history::History::load(&history_path);
        if let Some(state) = state {
            return Loaded { state, history };
        }
        let legacy = SessionState::load(&dirs.session_file());
        // Old files have no owner except the verified rootlist identity. Never guess.
        if legacy
            .rootlist
            .as_ref()
            .is_some_and(|root| root.account_id == account)
        {
            Loaded {
                state: State {
                    avatar: None,
                    session: legacy,
                    preferences: Preferences::capture(&Settings::load(&dirs.settings_file())),
                },
                history: if has_history {
                    history
                } else {
                    let mut history = crate::history::History::load(&dirs.history_file());
                    history.mark_dirty();
                    history
                },
            }
        } else {
            Loaded {
                state: State::default(),
                history,
            }
        }
    })
    .await
    .unwrap_or_else(|_| Loaded {
        state: State::default(),
        history: crate::history::History::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_replace_private_values_without_changing_appearance() {
        let mut settings = Settings {
            search_history: vec!["account A".into()],
            engine_quality: Some(spotcore::AudioQuality::VeryHigh),
            pinned_contexts: vec!["playlist A".into()],
            ..Settings::default()
        };
        let zoom = settings.zoom;
        let saved = Preferences::capture(&settings);
        Preferences::default().apply(&mut settings);
        assert!(settings.search_history.is_empty());
        assert_eq!(settings.engine_quality, None);
        assert!(settings.pinned_contexts.is_empty());
        assert_eq!(settings.zoom, zoom);
        saved.apply(&mut settings);
        assert_eq!(settings.search_history, ["account A"]);
        assert_eq!(
            settings.engine_quality,
            Some(spotcore::AudioQuality::VeryHigh)
        );
        let restored: Preferences =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(restored.engine_quality, saved.engine_quality);
        assert_eq!(
            serde_json::from_str::<Preferences>("{}")
                .unwrap()
                .engine_quality,
            None
        );
    }
}

#[cfg(test)]
mod storage_tests {
    use super::*;
    use crate::paths::AppDirs;

    #[tokio::test]
    async fn account_files_do_not_expose_another_accounts_preferences() {
        let root = std::env::temp_dir().join(format!("spotdesk-account-ui-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let mut state = State::default();
        state.preferences.search_history = vec!["private A".into()];
        crate::account_cache::write(
            &dirs.account_ui_file("A"),
            &crate::account_cache::Cache::new("A".into(), state),
        )
        .await
        .unwrap();
        assert_eq!(
            load(&dirs, "A").await.state.preferences.search_history,
            ["private A"]
        );
        assert!(
            load(&dirs, "B")
                .await
                .state
                .preferences
                .search_history
                .is_empty()
        );
        std::fs::copy(dirs.account_ui_file("A"), dirs.account_ui_file("B")).unwrap();
        assert!(
            load(&dirs, "B")
                .await
                .state
                .preferences
                .search_history
                .is_empty()
        );
        let history = vec![crate::api::models::PlayHistory {
            track: crate::api::models::Track {
                uri: "spotify:track:historyA".into(),
                ..Default::default()
            },
            played_at: None,
            context: None,
        }];
        std::fs::create_dir_all(dirs.account_history_file("A").parent().unwrap()).unwrap();
        std::fs::write(
            dirs.account_history_file("A"),
            serde_json::to_vec(&history).unwrap(),
        )
        .unwrap();
        std::fs::remove_file(dirs.account_ui_file("A")).unwrap();
        assert_eq!(load(&dirs, "A").await.history.plays().len(), 1);
        assert!(load(&dirs, "B").await.history.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
