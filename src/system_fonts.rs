//! Installed interface fonts and the Winamp playlist face.
//!
//! The fallbacks for scripts Inter does not cover come from
//! `fastframe_fonts::system`; this looks through the same font directories
//! for one family by name.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use skrifa::MetadataProvider as _;

/// A face from an installed font file.
pub struct PlaylistFace {
    pub bytes: Vec<u8>,
    pub index: u32,
}

/// How deep to walk each font directory. Distributions nest a level or two
/// (`/usr/share/fonts/truetype/noto`); nothing legitimate goes deeper, and the
/// bound also ends any symlink loop.
const FONT_SCAN_DEPTH: usize = 4;

/// A collection says how many faces it holds, and a corrupt or hostile file
/// can say billions. No real one holds more than a few dozen.
const MAX_FACES: u32 = 64;

/// The face Winamp's playlists were drawn in, or the nearest this desktop
/// carries: Arial, then the metric twins that stand in for it on Linux,
/// then a plain sans. `None` leaves it to the interface font.
pub fn pledit_face() -> Option<&'static PlaylistFace> {
    static FACE: OnceLock<Option<PlaylistFace>> = OnceLock::new();
    FACE.get_or_init(|| {
        find_family(&[
            "arial",
            "liberation sans",
            "arimo",
            "helvetica",
            "helvetica neue",
            "nimbus sans",
            "dejavu sans",
        ])
    })
    .as_ref()
}

/// The regular face of the first family in `wanted` that is installed.
fn find_family(wanted: &[&str]) -> Option<PlaylistFace> {
    let mut best: Option<(usize, PathBuf, u32)> = None;
    for dir in fastframe_fonts::system::font_directories() {
        walk_fonts(&dir, 0, &mut |path| rank_family(path, wanted, &mut best));
    }
    let (_, path, index) = best?;
    let bytes = std::fs::read(&path).ok()?;
    log::debug!("playlist face: {} (face {index})", path.display());
    Some(PlaylistFace { bytes, index })
}

/// Visits every font file below `dir`.
fn walk_fonts(dir: &Path, depth: usize, visit: &mut dyn FnMut(&Path)) {
    if depth >= FONT_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() || (kind.is_symlink() && path.is_dir()) {
            walk_fonts(&path, depth + 1, visit);
        } else if is_font_file(&path) {
            visit(&path);
        }
    }
}

/// Whether a path names a font this can open.
fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "ttf" | "otf" | "ttc" | "otc"
            )
        })
}

/// Keeps the file if it holds a regular face of a wanted family that ranks
/// above the one held so far.
fn rank_family(path: &Path, wanted: &[&str], best: &mut Option<(usize, PathBuf, u32)>) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    // Safety: a read-only mapping that lives inside this call, so only the
    // pages holding the names are read. A font file rewritten underneath it
    // meanwhile could fault, the bet every font enumerator makes.
    let Ok(map) = (unsafe { memmap2::Mmap::map(&file) }) else {
        return;
    };
    let faces: Vec<(u32, skrifa::FontRef)> = match skrifa::raw::FileRef::new(&map) {
        Ok(skrifa::raw::FileRef::Font(font)) => vec![(0, font)],
        Ok(skrifa::raw::FileRef::Collection(collection)) => (0..collection.len().min(MAX_FACES))
            .filter_map(|index| collection.get(index).ok().map(|font| (index, font)))
            .collect(),
        Err(_) => return,
    };
    for (index, font) in faces {
        let attributes = font.attributes();
        if attributes.style != skrifa::attribute::Style::Normal
            || !(350.0..=450.0).contains(&attributes.weight.value())
        {
            continue;
        }
        let family = font
            .localized_strings(skrifa::string::StringId::FAMILY_NAME)
            .english_or_first()
            .map(|name| name.to_string())
            .unwrap_or_default()
            .to_lowercase();
        let Some(rank) = wanted.iter().position(|name| *name == family) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|(held, held_path, _)| (rank, path) < (*held, held_path.as_path()))
        {
            *best = Some((rank, path.to_path_buf(), index));
        }
    }
}

#[derive(Clone, Debug)]
pub struct InstalledFamily {
    pub name: String,
    path: PathBuf,
    index: u32,
}

static FAMILIES: OnceLock<Vec<InstalledFamily>> = OnceLock::new();

fn scan_families() -> Vec<InstalledFamily> {
    let mut families = std::collections::BTreeMap::new();
    for dir in fastframe_fonts::system::font_directories() {
        walk_fonts(&dir, 0, &mut |path| collect_families(path, &mut families));
    }
    families.into_values().map(|(_, family)| family).collect()
}

fn collect_families(
    path: &Path,
    families: &mut std::collections::BTreeMap<String, (u32, InstalledFamily)>,
) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    // The mapping only lives while reading the font's metadata.
    let Ok(map) = (unsafe { memmap2::Mmap::map(&file) }) else {
        return;
    };
    for index in 0..MAX_FACES {
        let Ok(font) = skrifa::FontRef::from_index(&map, index) else {
            break;
        };
        let attributes = font.attributes();
        if attributes.style != skrifa::attribute::Style::Normal
            || !['A', 'a', '0']
                .into_iter()
                .all(|ch| font.charmap().map(ch).is_some())
        {
            continue;
        }
        let Some(name) = font
            .localized_strings(skrifa::string::StringId::TYPOGRAPHIC_FAMILY_NAME)
            .english_or_first()
            .or_else(|| {
                font.localized_strings(skrifa::string::StringId::FAMILY_NAME)
                    .english_or_first()
            })
            .map(|name| name.to_string())
            .filter(|name| !name.trim().is_empty())
        else {
            continue;
        };
        let distance = (attributes.weight.value() - 400.0).abs() as u32;
        let key = name.to_lowercase();
        if families.get(&key).is_none_or(|(held, family)| {
            (distance, path, index) < (*held, family.path.as_path(), family.index)
        }) {
            families.insert(
                key,
                (
                    distance,
                    InstalledFamily {
                        name,
                        path: path.to_owned(),
                        index,
                    },
                ),
            );
        }
    }
}

/// Starts discovery once and repaints when the searchable catalogue is ready.
pub fn families(ctx: &egui::Context) -> Option<&'static [InstalledFamily]> {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            FAMILIES.get_or_init(scan_families);
            ctx.request_repaint();
        });
    });
    FAMILIES.get().map(Vec::as_slice)
}

fn load_family(name: &str) -> Result<fastframe_fonts::LocalFont, String> {
    let family = FAMILIES
        .get_or_init(scan_families)
        .iter()
        .find(|family| family.name == name)
        .ok_or_else(|| format!("Installed font family unavailable: {name}"))?;
    fastframe_fonts::LocalFont::load(&family.path, family.index).map_err(|error| error.to_string())
}

const PREVIEW_PREFIX: &str = "spotdesk-font-preview-";
const PREVIEW_LIMIT: usize = 16;
const PREVIEW_BYTES: usize = 32 * 1024 * 1024;

type PreviewResult = (String, Result<std::sync::Arc<egui::FontData>, String>);

#[derive(Default)]
struct Previews {
    faces: std::collections::VecDeque<(String, std::sync::Arc<egui::FontData>)>,
    pending: Option<std::sync::mpsc::Receiver<PreviewResult>>,
    failed: std::collections::HashSet<String>,
    deferred: std::collections::HashSet<String>,
    visible: Vec<String>,
    previous_visible: Vec<String>,
}

impl Previews {
    fn remember(&mut self, name: String, data: std::sync::Arc<egui::FontData>) {
        self.faces.push_front((name, data));
        while self.faces.len() > PREVIEW_LIMIT
            || self
                .faces
                .iter()
                .map(|(_, data)| data.font.len())
                .sum::<usize>()
                > PREVIEW_BYTES
        {
            if let Some((name, _)) = self.faces.pop_back() {
                self.deferred.insert(name);
            }
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        // Large faces that cannot coexist must not reload each other every frame.
        if self.visible != self.previous_visible {
            self.deferred.clear();
        }
        self.previous_visible = std::mem::take(&mut self.visible);
        let mut changed = false;
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok((name, result)) => {
                    self.pending = None;
                    match result {
                        Ok(data) => {
                            self.remember(name, data);
                            changed = true;
                        }
                        Err(_) => {
                            self.failed.insert(name);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => {
                    self.pending = None;
                }
            }
        }
        let missing = ctx.fonts(|fonts| {
            self.faces.iter().any(|(name, _)| {
                !fonts
                    .definitions()
                    .families
                    .contains_key(&egui::FontFamily::Name(
                        format!("{PREVIEW_PREFIX}{name}").into(),
                    ))
            })
        });
        if changed || missing {
            let mut definitions = ctx.fonts(|fonts| fonts.definitions().clone());
            definitions
                .font_data
                .retain(|name, _| !name.starts_with(PREVIEW_PREFIX));
            definitions.families.retain(|family, _| {
                !matches!(family,
                egui::FontFamily::Name(name) if name.starts_with(PREVIEW_PREFIX))
            });
            let fallback = definitions.families[&egui::FontFamily::Proportional].clone();
            for (name, data) in &self.faces {
                let key = format!("{PREVIEW_PREFIX}{name}");
                definitions.font_data.insert(key.clone(), data.clone());
                definitions.families.insert(
                    egui::FontFamily::Name(key.clone().into()),
                    std::iter::once(key)
                        .chain(fallback.iter().cloned())
                        .collect(),
                );
            }
            ctx.set_fonts(definitions);
            ctx.request_repaint();
        }
    }

    fn font(&mut self, ctx: &egui::Context, name: &str) -> egui::FontId {
        self.visible.push(name.to_owned());
        if let Some(index) = self.faces.iter().position(|(held, _)| held == name) {
            let face = self.faces.remove(index).unwrap();
            self.faces.push_front(face);
        } else if self.pending.is_none()
            && !self.failed.contains(name)
            && !self.deferred.contains(name)
        {
            let name = name.to_owned();
            let (send, receive) = std::sync::mpsc::channel();
            self.pending = Some(receive);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = load_family(&name).map(|font| {
                    let definitions = fastframe_fonts::FontSetup::default()
                        .weights(&[fastframe_fonts::Weight::Regular])
                        .system_fallbacks(false)
                        .local_font(font)
                        .definitions();
                    let key = &definitions.families[&egui::FontFamily::Proportional][0];
                    definitions.font_data[key].clone()
                });
                let _ = send.send((name, result));
                ctx.request_repaint();
            });
        }
        let family = egui::FontFamily::Name(format!("{PREVIEW_PREFIX}{name}").into());
        if ctx.fonts(|fonts| fonts.definitions().families.contains_key(&family)) {
            egui::FontId::new(crate::theme::regular(13.0).size, family)
        } else {
            crate::theme::regular(13.0)
        }
    }
}

/// Replacing the receiver discards an older selection's eventual result.
#[derive(Default)]
pub struct Selection {
    family: Option<String>,
    pending: Option<std::sync::mpsc::Receiver<Result<fastframe_fonts::LocalFont, String>>>,
    pub failed: bool,
    previews: Previews,
}

impl Selection {
    pub fn selected(&self) -> Option<&str> {
        self.family.as_deref()
    }

    pub fn loading(&self) -> bool {
        self.pending.is_some()
    }

    pub fn select(&mut self, family: Option<String>, ctx: &egui::Context) {
        self.family = family.clone();
        self.pending = None;
        self.failed = false;
        ctx.request_repaint();
        let Some(family) = family else {
            crate::theme::set_interface_font(ctx, None);
            return;
        };
        let (send, receive) = std::sync::mpsc::channel();
        self.pending = Some(receive);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(load_family(&family));
            ctx.request_repaint();
        });
    }

    pub fn preview_font(&mut self, ctx: &egui::Context, name: &str) -> egui::FontId {
        self.previews.font(ctx, name)
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.pending else {
            self.previews.poll(ctx);
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(error) => Err(error.to_string()),
        };
        self.pending = None;
        let font = match result {
            Ok(font) => Some(font),
            Err(error) => {
                log::warn!("Interface font unavailable: {error}");
                self.failed = true;
                None
            }
        };
        crate::theme::set_interface_font(ctx, font);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_fonts_are_separate_from_the_active_font_and_bounded() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let defaults = finish_fonts(&ctx);
        let data = std::sync::Arc::new(egui::FontData::from_static(fastframe_fonts::INTER));
        let mut previews = Previews::default();
        let (send, receive) = std::sync::mpsc::channel();
        previews.pending = Some(receive);
        send.send(("Example".into(), Ok(data.clone()))).unwrap();
        previews.poll(&ctx);
        let definitions = finish_fonts(&ctx);
        let font = previews.font(&ctx, "Example");
        assert_eq!(
            font.family,
            egui::FontFamily::Name(format!("{PREVIEW_PREFIX}Example").into())
        );
        assert_eq!(
            definitions.families[&egui::FontFamily::Proportional],
            defaults.families[&egui::FontFamily::Proportional]
        );
        assert_eq!(
            definitions.families[&font.family][0],
            format!("{PREVIEW_PREFIX}Example")
        );
        crate::theme::set_interface_font(&ctx, None);
        finish_fonts(&ctx);
        previews.poll(&ctx);
        assert!(finish_fonts(&ctx).families.contains_key(&font.family));

        for index in 0..PREVIEW_LIMIT + 1 {
            previews.remember(format!("Face {index}"), data.clone());
        }
        assert_eq!(previews.faces.len(), PREVIEW_LIMIT);
        assert!(!previews.faces.iter().any(|(name, _)| name == "Face 0"));
        let large = std::sync::Arc::new(egui::FontData::from_owned(vec![0; PREVIEW_BYTES / 2 + 1]));
        previews.remember("Large first".into(), large.clone());
        previews.remember("Large second".into(), large);
        assert_eq!(previews.faces.len(), 1);
        assert_eq!(previews.faces[0].0, "Large second");
        assert!(previews.deferred.contains("Large first"));
        previews.font(&ctx, "Large first");
        assert!(
            previews.pending.is_none(),
            "an evicted visible face must not start a reload loop"
        );
    }

    #[test]
    fn installed_families_are_deduplicated_and_invalid_files_are_ignored() {
        let root = std::env::temp_dir().join(format!("spotdesk-font-scan-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let first = root.join("first.ttf");
        let second = root.join("second.ttf");
        let invalid = root.join("invalid.ttf");
        std::fs::write(&first, fastframe_fonts::INTER).unwrap();
        std::fs::write(&second, fastframe_fonts::INTER).unwrap();
        std::fs::write(&invalid, b"invalid").unwrap();
        let mut families = std::collections::BTreeMap::new();
        collect_families(&second, &mut families);
        collect_families(&invalid, &mut families);
        collect_families(&first, &mut families);
        assert_eq!(families.len(), 1);
        let (_, family) = families.values().next().unwrap();
        assert_eq!(family.name, "Inter Variable");
        assert_eq!(family.path, first);
        assert!(fastframe_fonts::LocalFont::load(&family.path, family.index).is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn finish_fonts(ctx: &egui::Context) -> egui::FontDefinitions {
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        ctx.fonts(|fonts| fonts.definitions().clone())
    }

    #[test]
    fn interface_font_selection_preserves_fallbacks_and_reset_discards_pending_results() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let defaults = finish_fonts(&ctx);
        let font =
            fastframe_fonts::LocalFont::from_bytes(fastframe_fonts::INTER.to_vec(), 0).unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let mut selection = Selection {
            pending: Some(receive),
            failed: false,
            ..Default::default()
        };
        send.send(Ok(font.clone())).unwrap();
        selection.poll(&ctx);
        assert!(!selection.loading());
        assert!(!selection.failed);
        let selected = finish_fonts(&ctx);
        for weight in fastframe_fonts::Weight::ALL {
            let family = weight.family();
            assert!(selected.families[&family][0].starts_with("fastframe-local-"));
            let fallback_names: Vec<_> = selected.families[&family][1..]
                .iter()
                .map(|name| {
                    name.strip_prefix("fastframe-local-fallback-")
                        .map_or_else(|| name.clone(), |script| format!("fallback-{script}"))
                })
                .collect();
            assert_eq!(fallback_names, defaults.families[&family]);
            for (selected_name, default_name) in selected.families[&family][1..]
                .iter()
                .zip(&defaults.families[&family])
            {
                assert!(
                    selected.font_data[selected_name].font == defaults.font_data[default_name].font
                );
            }
        }
        assert_eq!(
            selected.families[&egui::FontFamily::Monospace],
            defaults.families[&egui::FontFamily::Monospace]
        );
        let (send, receive) = std::sync::mpsc::channel();
        selection.pending = Some(receive);
        send.send(Ok(font)).unwrap();
        selection.select(None, &ctx);
        selection.poll(&ctx);
        assert_eq!(finish_fonts(&ctx).families, defaults.families);

        let (send, receive) = std::sync::mpsc::channel();
        selection.pending = Some(receive);
        send.send(Err("removed font".into())).unwrap();
        selection.poll(&ctx);
        assert!(selection.failed);
        assert!(!selection.loading());
        assert_eq!(finish_fonts(&ctx).families, defaults.families);
    }

    #[test]
    fn only_font_files_are_probed() {
        assert!(is_font_file(Path::new("/x/NotoSans.ttf")));
        assert!(is_font_file(Path::new("/x/NotoSansCJK.TTC")));
        assert!(is_font_file(Path::new("/x/PingFang.otf")));
        assert!(!is_font_file(Path::new("/x/fonts.dir")));
        assert!(!is_font_file(Path::new("/x/README")));
    }

    #[test]
    fn asking_the_system_never_panics() {
        // Whatever fonts this machine has, including none.
        let _ = pledit_face();
    }
}
