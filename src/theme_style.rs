//! Optional geometry companions to colour-only palette files.
use std::{collections::BTreeMap, path::PathBuf, sync::mpsc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentPolicy {
    User,
    Theme,
    Artwork,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub allow_accent_override: bool,
    pub accent_policy: Option<AccentPolicy>,
    pub allow_font_override: bool,
    pub button_radius: Option<u8>,
    pub button_padding: [f32; 2],
    pub chip_radius: Option<u8>,
    pub chip_padding: [f32; 2],
    pub input_radius: Option<u8>,
    pub search_radius: Option<u8>,
    pub control_padding: [f32; 2],
    pub menu_radius: u8,
    pub menu_padding: i8,
    pub menu_item_radius: u8,
    pub menu_item_padding: [f32; 2],
    pub menu_item_height: f32,
    pub dialog_radius: Option<u8>,
    pub dialog_padding: Option<i8>,
    pub border_width: f32,
    pub focus_width: f32,
    pub shadow_blur: Option<u8>,
    pub icon_size: f32,
    pub font_scale: f32,
    pub monospace: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            allow_accent_override: true,
            accent_policy: None,
            allow_font_override: true,
            button_radius: None,
            button_padding: [18.0, 8.0],
            chip_radius: None,
            chip_padding: [12.0, 7.0],
            input_radius: None,
            search_radius: None,
            control_padding: [12.0, 6.0],
            menu_radius: 8,
            menu_padding: 6,
            menu_item_radius: 6,
            menu_item_padding: [10.0, 4.0],
            menu_item_height: 28.0,
            dialog_radius: None,
            dialog_padding: None,
            border_width: 1.0,
            focus_width: 1.0,
            shadow_blur: None,
            icon_size: 16.0,
            font_scale: 1.0,
            monospace: false,
        }
    }
}
impl Style {
    pub fn accent_policy(self) -> AccentPolicy {
        self.accent_policy.unwrap_or(if self.allow_accent_override {
            AccentPolicy::User
        } else {
            AccentPolicy::Theme
        })
    }

    pub fn allows_accent_override(self) -> bool {
        self.accent_policy() == AccentPolicy::User
    }

    pub fn accent_source(
        self,
        preferred: crate::settings::AccentSource,
    ) -> crate::settings::AccentSource {
        match self.accent_policy() {
            AccentPolicy::User => preferred,
            AccentPolicy::Theme => crate::settings::AccentSource::Theme,
            AccentPolicy::Artwork => crate::settings::AccentSource::Artwork,
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 16 * 1024 {
            return Err("style file exceeds 16 KiB".into());
        }
        let style: Self = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        for (name, value, min, max) in [
            ("border_width", style.border_width, 0.0, 4.0),
            ("focus_width", style.focus_width, 1.0, 4.0),
            ("icon_size", style.icon_size, 12.0, 24.0),
            ("font_scale", style.font_scale, 0.8, 1.25),
            ("menu_item_height", style.menu_item_height, 24.0, 56.0),
        ] {
            if !value.is_finite() || !(min..=max).contains(&value) {
                return Err(format!("{name} must be between {min} and {max}"));
            }
        }
        for pair in [
            style.button_padding,
            style.chip_padding,
            style.menu_item_padding,
            style.control_padding,
        ] {
            if pair
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=24.0).contains(v))
            {
                return Err("padding must be between 0 and 24 points".into());
            }
        }
        if !(0..=24).contains(&style.menu_padding)
            || style
                .dialog_padding
                .is_some_and(|padding| !(0..=40).contains(&padding))
            || style.shadow_blur.is_some_and(|blur| blur > 64)
        {
            return Err("frame padding or shadow exceeds supported bounds".into());
        }
        Ok(style)
    }
    pub fn padding(pair: [f32; 2]) -> egui::Vec2 {
        egui::vec2(pair[0], pair[1])
    }
}

pub fn read_cached<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Style, D::Error> {
    use serde::Deserialize;
    let value = serde_json::Value::deserialize(deserializer)?;
    let bytes = serde_json::to_vec(&value).map_err(serde::de::Error::custom)?;
    Style::parse(&bytes).map_err(serde::de::Error::custom)
}

#[derive(Default)]
pub struct Catalog {
    values: BTreeMap<String, Result<Style, String>>,
    pending: Option<mpsc::Receiver<BTreeMap<String, Result<Style, String>>>>,
    loaded: bool,
}
impl Catalog {
    pub fn start(&mut self, directory: PathBuf, wake: impl FnOnce() + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        let _ = std::thread::Builder::new()
            .name("theme-styles".into())
            .spawn(move || {
                let mut values = BTreeMap::new();
                if let Ok(entries) = std::fs::read_dir(directory) {
                    let entries: Vec<_> = entries.take(513).collect();
                    if entries.len() > 512 {
                        wake();
                        return;
                    }
                    for entry in entries.into_iter().flatten() {
                        let path = entry.path();
                        if path.extension().is_none_or(|ext| ext != "style") {
                            continue;
                        }
                        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                            continue;
                        };
                        let result = (|| {
                            use std::io::Read;
                            let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
                            let mut bytes = Vec::new();
                            file.take(16 * 1024 + 1)
                                .read_to_end(&mut bytes)
                                .map_err(|e| e.to_string())?;
                            Style::parse(&bytes)
                        })();
                        values.insert(format!("{stem}.json"), result);
                    }
                } else {
                    wake();
                    return;
                }
                let _ = sender.send(values);
                wake();
            });
    }
    pub fn poll(&mut self) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Ok(values) => {
                self.values = values;
                self.loaded = true;
                self.pending = None;
                true
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                false
            }
            Err(mpsc::TryRecvError::Empty) => false,
        }
    }
    pub fn resolve(&self, filename: &str, cached: Style) -> Style {
        if !self.loaded {
            return cached;
        }
        match self.values.get(filename) {
            Some(Ok(style)) => *style,
            Some(Err(_)) => cached,
            None => Style::default(),
        }
    }
    pub fn errors(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values.iter().filter_map(|(name, value)| {
            value
                .as_ref()
                .err()
                .map(|error| (name.as_str(), error.as_str()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accent_policies_resolve_sources_and_preserve_legacy_locks() {
        use crate::settings::AccentSource;
        let user = Style::parse(br#"{}"#).unwrap();
        let theme = Style::parse(br#"{"accent_policy":"theme"}"#).unwrap();
        let artwork =
            Style::parse(br#"{"accent_policy":"artwork","allow_accent_override":false}"#).unwrap();
        let legacy = Style::parse(br#"{"allow_accent_override":false}"#).unwrap();
        assert_eq!(
            user.accent_source(AccentSource::Custom),
            AccentSource::Custom
        );
        assert_eq!(
            theme.accent_source(AccentSource::Custom),
            AccentSource::Theme
        );
        assert_eq!(
            artwork.accent_source(AccentSource::Green),
            AccentSource::Artwork
        );
        assert_eq!(legacy.accent_policy(), AccentPolicy::Theme);
        assert!(!theme.allows_accent_override());
        assert!(!artwork.allows_accent_override());
        assert!(Style::parse(br#"{"accent_policy":"unknown"}"#).is_err());
        assert!(user.allow_font_override);
        assert!(
            !Style::parse(br#"{"allow_font_override":false}"#)
                .unwrap()
                .allow_font_override
        );
    }

    #[test]
    fn partial_styles_preserve_defaults_and_reject_unsafe_metrics() {
        let style = Style::parse(br#"{"button_radius":6,"font_scale":1.1}"#).unwrap();
        assert_eq!(style.button_radius, Some(6));
        assert!(style.allow_accent_override);
        let locked = Style::parse(br#"{"allow_accent_override":false}"#).unwrap();
        assert!(!locked.allow_accent_override);
        let cached: Style = serde_json::from_str("{}").unwrap();
        assert!(cached.allow_accent_override);
        assert!(Style::parse(br#"{"allow_accent_override":"false"}"#).is_err());
        assert_eq!(style.menu_item_height, Style::default().menu_item_height);
        for bad in [
            br#"{"font_scale":10}"#.as_slice(),
            br#"{"button_padding":[-1,4]}"#,
            br#"{"focus_width":0}"#,
            br#"{"unknown":3}"#,
        ] {
            assert!(Style::parse(bad).is_err());
        }
        assert!(Style::parse(&vec![b' '; 16 * 1024 + 1]).is_err());
    }
    #[test]
    fn companions_load_off_thread_and_reload_without_losing_last_good_values() {
        let root = std::env::current_dir()
            .unwrap()
            .join(".cache")
            .join(format!("theme-style-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("Example.style");
        std::fs::write(&path, br#"{"button_radius":3,"font_scale":1.1}"#).unwrap();
        let mut catalog = Catalog::default();
        let reload = |catalog: &mut Catalog| {
            catalog.start(root.clone(), || {});
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while !catalog.poll() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "style loader timed out"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        reload(&mut catalog);
        let accepted = catalog.resolve("Example.json", Style::default());
        assert_eq!(accepted.button_radius, Some(3));
        assert_eq!(accepted.font_scale, 1.1);
        std::fs::write(&path, br#"{"font_scale":99}"#).unwrap();
        reload(&mut catalog);
        assert_eq!(catalog.resolve("Example.json", accepted), accepted);
        assert_eq!(catalog.errors().count(), 1);
        std::fs::remove_file(&path).unwrap();
        reload(&mut catalog);
        assert_eq!(catalog.resolve("Example.json", accepted), Style::default());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_rounding_is_independent_of_regular_inputs_and_old_caches() {
        let old = Style::parse(br#"{"input_radius":5}"#).unwrap();
        assert_eq!(old.search_radius, None);
        assert_eq!(old.input_radius, Some(5));
        let explicit = Style::parse(br#"{"input_radius":5,"search_radius":17}"#).unwrap();
        assert_eq!(explicit.search_radius, Some(17));
        assert_eq!(explicit.input_radius, Some(5));
        assert_eq!(
            Style::parse(&serde_json::to_vec(&explicit).unwrap()).unwrap(),
            explicit
        );
    }

    #[test]
    fn invalid_companions_keep_last_accepted_style_and_missing_ones_reset() {
        let cached = Style {
            button_radius: Some(3),
            ..Style::default()
        };
        let mut catalog = Catalog::default();
        assert_eq!(catalog.resolve("Nord.json", cached), cached);
        catalog.loaded = true;
        catalog
            .values
            .insert("Nord.json".into(), Err("bad style".into()));
        assert_eq!(catalog.resolve("Nord.json", cached), cached);
        catalog.values.clear();
        assert_eq!(catalog.resolve("Nord.json", cached), Style::default());
    }
}
