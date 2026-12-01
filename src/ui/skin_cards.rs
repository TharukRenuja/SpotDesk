//! Horizontally arranged skin previews. Only visible pictures are painted;
//! every card remains reachable by keyboard and screen reader.

use egui::{Color32, CornerRadius, Rect, Sense, StrokeKind, Ui, pos2, vec2};

use crate::skin_previews::{SkinPreviews, Thumb};
use crate::theme::{self, Palette};

const CARD_WIDTH: f32 = 168.0;
const GAP: f32 = 10.0;
const PADDING: f32 = 8.0;
/// A card's picture is this share of its width tall.
const PICTURE_SHARE: f32 = 0.5;
const LABEL_HEIGHT: f32 = 26.0;
const LABEL_SIZE: f32 = 13.0;
const ROUNDING: u8 = 8;
const RING: f32 = 2.0;

/// One card: what its picture is filed under, and the name it shows.
pub struct Card<'a> {
    pub key: &'a str,
    pub label: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    count: usize,
}

impl Row {
    fn size(self) -> egui::Vec2 {
        vec2(
            self.count as f32 * CARD_WIDTH + self.count.saturating_sub(1) as f32 * GAP,
            if self.count == 0 {
                0.0
            } else {
                CARD_WIDTH * PICTURE_SHARE + LABEL_HEIGHT + 2.0 * PADDING
            },
        )
    }

    fn card_rect(self, origin: egui::Pos2, index: usize) -> Rect {
        Rect::from_min_size(
            origin + vec2(index as f32 * (CARD_WIDTH + GAP), 0.0),
            vec2(CARD_WIDTH, self.size().y),
        )
    }
}

/// `size` as big as fits `room`, in the middle of it, in whole pixels of
/// the picture when it is made bigger.
fn fitted(room: Rect, size: [usize; 2]) -> Rect {
    let (width, height) = (size[0] as f32, size[1] as f32);
    let mut scale = (room.width() / width).min(room.height() / height);
    if scale >= 1.0 {
        scale = scale.floor();
    }
    Rect::from_center_size(room.center(), vec2(width, height) * scale)
}

fn paint_label(ui: &Ui, palette: &Palette, rect: Rect, label: &str, selected: bool) {
    let font = theme::medium(LABEL_SIZE);
    let color = if selected {
        palette.window
    } else {
        palette.text
    };
    let room = rect.shrink2(vec2(8.0, 0.0));
    let galley = crate::bidi::layout(
        ui.painter(),
        label,
        font,
        color,
        room.width().max(1.0),
        1,
        Some('…'),
    );
    if selected {
        let pill = rect.height() / 2.0;
        ui.painter().rect_filled(rect, pill, palette.text);
    }
    let top = rect.center().y - galley.size().y / 2.0;
    let line = Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), rect.bottom()));
    ui.painter()
        .galley(crate::bidi::galley_pos(line, &galley), galley, color);
}

/// Draws the cards and says which was clicked.
pub fn row(
    ui: &mut Ui,
    palette: &Palette,
    previews: &mut SkinPreviews,
    cards: &[Card<'_>],
    current: Option<usize>,
) -> Option<usize> {
    let layout = Row { count: cards.len() };
    let size = layout.size();
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut clicked = None;
    for (index, card) in cards.iter().enumerate() {
        let rect = layout.card_rect(area.min, index);
        let selected = current == Some(index);
        let id = ui.id().with(("skin-card", card.key));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                ui.is_enabled(),
                selected,
                card.label,
            )
        });
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            clicked = Some(index);
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let response = response.on_hover_text(card.label);
        // The section around them is `surface`: a card must stand off it.
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.window
        };
        let rounding = CornerRadius::same(ROUNDING);
        ui.painter().rect_filled(rect, rounding, fill);
        let inner = rect.shrink(PADDING);
        let (picture, label) = inner.split_top_bottom_at_y(inner.bottom() - LABEL_HEIGHT);
        match previews.thumb(card.key) {
            Thumb::Picture(texture, size) => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter()
                    .image(texture, fitted(picture, size), uv, Color32::WHITE);
                paint_label(ui, palette, label, card.label, selected);
            }
            Thumb::Placeholder => {
                let rounding = CornerRadius::same(ROUNDING / 2);
                ui.painter()
                    .rect_filled(picture, rounding, palette.surface_hover);
                paint_label(ui, palette, label, card.label, selected);
            }
            // No picture: the name is all there is, in the middle.
            Thumb::Failed => {
                let middle =
                    Rect::from_center_size(inner.center(), vec2(inner.width(), LABEL_HEIGHT));
                paint_label(ui, palette, middle, card.label, selected);
            }
        }
        if selected {
            let ring = egui::Stroke::new(RING, palette.text);
            ui.painter()
                .rect_stroke(rect, rounding, ring, StrokeKind::Inside);
        }
        theme::focus_ring(ui, &response);
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_cards_stay_on_one_row_and_extend_horizontally() {
        let row = Row { count: 5 };
        let first = row.card_rect(egui::Pos2::ZERO, 0);
        let last = row.card_rect(egui::Pos2::ZERO, 4);
        assert_eq!(first.top(), last.top());
        assert_eq!(last.right(), row.size().x);
        assert_eq!(last.height(), row.size().y);
        assert!(row.size().x > 640.0);
    }

    #[test]
    fn empty_skin_rows_take_no_space() {
        assert_eq!((Row { count: 0 }).size(), egui::Vec2::ZERO);
    }

    /// Scrolls a row of 500 cards, every one a widget, for 120 frames.
    #[test]
    fn hundreds_of_cards_cost_little_a_frame() {
        let names: Vec<String> = (0..500).map(|index| format!("Skin {index}")).collect();
        let cards: Vec<Card> = names
            .iter()
            .map(|name| Card {
                key: name,
                label: name,
            })
            .collect();
        let palette = crate::theme::Palette::dark();
        let ctx = egui::Context::default();
        ctx.set_fonts(fastframe_fonts::FontSetup::default().definitions());
        let mut previews = SkinPreviews::default();
        let mut slowest = std::time::Duration::ZERO;
        let mut total = std::time::Duration::ZERO;
        for frame in 0..120 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0))),
                ..Default::default()
            };
            let started = std::time::Instant::now();
            let mut output = ctx.run_ui(input, |ui| {
                egui::ScrollArea::horizontal()
                    .horizontal_scroll_offset(frame as f32 * 80.0)
                    .show(ui, |ui| {
                        row(ui, &palette, &mut previews, &cards, Some(3));
                    });
            });
            let spent = started.elapsed();
            output.textures_delta.clear();
            total += spent;
            if frame > 2 {
                slowest = slowest.max(spent);
            }
        }
        println!("500 cards: {:?} a frame, {slowest:?} at worst", total / 120);
        // Unoptimised, on a test runner: well inside a 60 Hz frame on average.
        assert!(
            total / 120 < std::time::Duration::from_millis(12),
            "{total:?}"
        );
    }

    #[test]
    fn a_small_picture_grows_in_whole_steps_and_a_big_one_just_fits() {
        let room = Rect::from_min_size(pos2(0.0, 0.0), vec2(280.0, 120.0));
        assert_eq!(fitted(room, [120, 50]).size(), vec2(240.0, 100.0));
        assert_eq!(fitted(room, [560, 100]).size(), vec2(280.0, 50.0));
    }
}
