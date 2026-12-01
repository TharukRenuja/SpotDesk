//! Combined light/dark themes alongside legacy FastFrame palettes.
use super::{CustomTheme, Palette, Style};
use std::{collections::BTreeMap, io::Read, path::PathBuf, sync::mpsc};

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Modes {
    pub light: Option<Palette>,
    pub dark: Option<Palette>,
}
impl Modes {
    pub fn both(self) -> bool {
        self.light.is_some() && self.dark.is_some()
    }
    pub fn palette(self, dark: bool) -> Option<Palette> {
        if dark {
            self.dark.or(self.light)
        } else {
            self.light.or(self.dark)
        }
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            #[serde(default)]
            light: Option<serde_json::Value>,
            #[serde(default)]
            dark: Option<serde_json::Value>,
            #[serde(default)]
            style: Option<serde_json::Value>,
        }
        if text.len() > 64 * 1024 {
            return Err("theme exceeds 64 KiB".into());
        }
        let file: File = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let shared = file
            .style
            .as_ref()
            .map(|value| Style::parse(value.to_string().as_bytes()))
            .transpose()?;
        let parse = |value: Option<serde_json::Value>,
                     dark: bool|
         -> Result<Option<Palette>, String> {
            value
                .map(|mut value| {
                    let object = value.as_object_mut().ok_or("mode must be an object")?;
                    let style = object
                        .remove("style")
                        .map(|value| Style::parse(value.to_string().as_bytes()))
                        .transpose()?
                        .or(shared);
                    if object.contains_key("base") {
                        return Err("mode determines its base; omit base".into());
                    }
                    object.insert("base".into(), if dark { "dark" } else { "light" }.into());
                    let mut palette: Palette = fastframe_theme::parse_palette(&value.to_string())
                        .map_err(|error| error.to_string())?;
                    if let Some(style) = style {
                        palette.style = style;
                    }
                    Ok(palette)
                })
                .transpose()
        };
        let modes = Self {
            light: parse(file.light, false)?,
            dark: parse(file.dark, true)?,
        };
        if modes.light.is_none() && modes.dark.is_none() {
            return Err("theme needs a light or dark mode".into());
        }
        Ok(modes)
    }
}

type Loaded = BTreeMap<String, Result<Modes, String>>;
#[derive(Default)]
pub struct Catalog {
    legacy: fastframe_theme::Catalog<Palette>,
    modes: BTreeMap<String, Modes>,
    entries: Vec<CustomTheme>,
    pending: Option<mpsc::Receiver<Loaded>>,
}
impl std::ops::Deref for Catalog {
    type Target = fastframe_theme::Catalog<Palette>;
    fn deref(&self) -> &Self::Target {
        &self.legacy
    }
}
impl std::ops::DerefMut for Catalog {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.legacy
    }
}
impl Catalog {
    pub fn preview(themes: Vec<CustomTheme>, follows_omarchy: bool) -> Self {
        Self {
            legacy: fastframe_theme::Catalog::preview(themes, follows_omarchy),
            ..Self::default()
        }
    }
    pub fn start(
        &mut self,
        directory: PathBuf,
        selected: impl IntoIterator<Item = String>,
        waker: &fastframe_theme::Waker,
    ) {
        self.legacy.start(
            directory.clone(),
            selected.into_iter().filter(|name| name.ends_with(".json")),
            waker,
        );
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        let waker = waker.clone();
        let _ = std::thread::Builder::new()
            .name("theme-modes".into())
            .spawn(move || {
                let mut loaded = BTreeMap::new();
                if let Ok(entries) = std::fs::read_dir(directory) {
                    let entries: Vec<_> = entries.take(513).collect();
                    if entries.len() <= 512 {
                        let mut paths: Vec<_> = entries
                            .into_iter()
                            .flatten()
                            .map(|entry| entry.path())
                            .filter(|path| path.extension().is_some_and(|ext| ext == "theme"))
                            .collect();
                        paths.sort();
                        for path in paths.into_iter().take(128) {
                            let Some(filename) = path.file_name().and_then(|name| name.to_str())
                            else {
                                continue;
                            };
                            let result = (|| {
                                let file = std::fs::File::open(&path)
                                    .map_err(|error| error.to_string())?;
                                if !file
                                    .metadata()
                                    .map_err(|error| error.to_string())?
                                    .is_file()
                                {
                                    return Err("expected a regular theme file".into());
                                }
                                let mut text = String::new();
                                file.take(64 * 1024 + 1)
                                    .read_to_string(&mut text)
                                    .map_err(|error| error.to_string())?;
                                Modes::parse(&text)
                            })();
                            loaded.insert(filename.to_owned(), result);
                        }
                    }
                }
                let _ = sender.send(loaded);
                waker.wake();
            });
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = self.legacy.poll();
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok(loaded) => {
                    self.modes.retain(|name, _| loaded.contains_key(name));
                    for (name, result) in loaded {
                        match result {
                            Ok(modes) => {
                                self.modes.insert(name, modes);
                            }
                            Err(error) => log::error!(
                                "Theme {name}: {error}. Keeping the last accepted modes."
                            ),
                        }
                    }
                    self.entries = self
                        .modes
                        .iter()
                        .filter_map(|(filename, modes)| {
                            Some(CustomTheme {
                                filename: filename.clone(),
                                palette: modes.palette(true)?,
                            })
                        })
                        .collect();
                    self.pending = None;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        changed
    }
    pub fn loading(&self) -> bool {
        self.pending.is_some() || self.legacy.loading()
    }
    pub fn modes(&self, filename: &str) -> Option<Modes> {
        self.modes.get(filename).copied()
    }
    pub fn find(&self, filename: &str) -> Option<&CustomTheme> {
        self.entries
            .iter()
            .find(|theme| theme.filename == filename)
            .or_else(|| self.legacy.find(filename))
    }
    pub fn picker_themes(&self) -> impl Iterator<Item = &CustomTheme> {
        self.legacy
            .picker_themes()
            .filter(|theme| !self.bundled_alias(theme))
            .chain(&self.entries)
    }
    fn bundled_alias(&self, theme: &CustomTheme) -> bool {
        super::BUNDLED_THEMES.iter().any(|(name, body)| {
            *name == theme.filename
                && super::combined_name(name).is_some_and(|name| self.modes.contains_key(name))
                && fastframe_theme::parse_palette::<Palette>(body)
                    .is_ok_and(|palette| palette == theme.palette)
        })
    }
    pub fn status(&self, selected: Option<&str>) -> Option<fastframe_theme::Status> {
        if self.loading() {
            return Some(fastframe_theme::Status::Loading);
        }
        if selected.is_some_and(|name| self.find(name).is_none()) {
            return Some(fastframe_theme::Status::SelectedUnavailable);
        }
        self.legacy.status(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_modes_validate_bases_styles_and_missing_modes() {
        let modes = Modes::parse(r##"{"light":{"colors":{"accent":"#123456"}},"dark":{"colors":{"accent":"#abcdef"}},"style":{"button_radius":6}}"##).unwrap();
        assert!(modes.both());
        assert!(!modes.palette(false).unwrap().dark);
        assert!(modes.palette(true).unwrap().dark);
        assert_eq!(modes.palette(false).unwrap().style.button_radius, Some(6));
        let locked =
            Modes::parse(r#"{"light":{},"dark":{},"style":{"allow_accent_override":false}}"#)
                .unwrap();
        assert!(!locked.palette(false).unwrap().style.allow_accent_override);
        assert!(!locked.palette(true).unwrap().style.allow_accent_override);
        let only = Modes::parse(r#"{"light":{}}"#).unwrap();
        assert!(!only.both());
        assert!(!only.palette(true).unwrap().dark);
        for bad in [
            r#"{}"#,
            r#"{"dark":{"base":"light"}}"#,
            r##"{"light":{"colors":{"oops":"#fff"}}}"##,
            r#"{"dark":{},"style":{"font_scale":100}}"#,
        ] {
            assert!(Modes::parse(bad).is_err(), "{bad}");
        }
        assert!(Modes::parse(&" ".repeat(65537)).is_err());
    }
}
