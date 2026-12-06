//! Wheel gestures start in the hovered row and retain their axis until the gesture ends.

use egui::{Context, Id, Rect, ScrollArea, Ui, Vec2};

const GESTURE_PAUSE: f64 = 0.22;
const SHELF_HOVER_DELAY: f64 = 0.25;

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy)]
struct Gesture {
    frame: u64,
    last_event: f64,
    axis: Option<Axis>,
    owner: Option<Id>,
}
impl Default for Gesture {
    fn default() -> Self {
        Self {
            frame: u64::MAX,
            last_event: f64::NEG_INFINITY,
            axis: None,
            owner: None,
        }
    }
}
impl Gesture {
    fn input(&mut self, now: f64, delta: Vec2, shift: bool, smooth: Vec2) {
        if now - self.last_event > GESTURE_PAUSE && (delta != Vec2::ZERO || smooth == Vec2::ZERO) {
            self.axis = None;
            self.owner = None;
        }
        if delta != Vec2::ZERO {
            self.last_event = now;
            if shift || (self.axis.is_none() && delta.x.abs() > delta.y.abs() * 1.25) {
                self.axis = Some(Axis::Horizontal);
            }
        }
    }
    fn horizontal(&mut self, owner: Id, can_move: bool) -> bool {
        if self.axis == Some(Axis::Vertical) || self.owner.is_some_and(|id| id != owner) {
            return false;
        }
        if self.axis == Some(Axis::Horizontal) || can_move {
            self.axis = Some(Axis::Horizontal);
            self.owner = Some(owner);
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy)]
struct Hover {
    rect: Rect,
    offset: f32,
    maximum: f32,
    dwell: Option<(egui::Pos2, f64)>,
}

fn gesture_id(ctx: &Context) -> Id {
    Id::new("wheel-gesture").with(ctx.viewport_id())
}

fn begin(ctx: &Context) -> Gesture {
    let id = gesture_id(ctx);
    let mut gesture = ctx.data(|data| data.get_temp::<Gesture>(id).unwrap_or_default());
    let frame = ctx.cumulative_pass_nr();
    if gesture.frame != frame {
        gesture.frame = frame;
        ctx.input(|input| {
            let delta = input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::MouseWheel { delta, .. } => Some(*delta),
                    _ => None,
                })
                .fold(Vec2::ZERO, |sum, delta| sum + delta);
            gesture.input(
                input.time,
                delta,
                input.modifiers.shift,
                input.smooth_scroll_delta,
            );
            if !input.focused {
                gesture.axis = None;
                gesture.owner = None;
            }
        });
        ctx.data_mut(|data| data.insert_temp(id, gesture));
    }
    gesture
}

pub fn show<R>(
    ui: &mut Ui,
    area: ScrollArea,
    axes: egui::Vec2b,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    show_with_delay(ui, area, axes, false, contents)
}

pub fn shelf<R>(
    ui: &mut Ui,
    area: ScrollArea,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    show_with_delay(ui, area, egui::Vec2b::new(true, false), true, contents)
}

fn show_with_delay<R>(
    ui: &mut Ui,
    mut area: ScrollArea,
    axes: egui::Vec2b,
    delayed: bool,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let mut gesture = begin(ui.ctx());
    let gesture_key = gesture_id(ui.ctx());
    let key = ui.next_auto_id().with("wheel-hover");
    let previous = ui.ctx().data(|data| data.get_temp::<Hover>(key));
    let smooth = ui.input(|input| input.smooth_scroll_delta);
    let horizontal = axes.x && !axes.y;
    let now = ui.input(|input| input.time);
    let pointer = ui.ctx().pointer_hover_pos();
    let mut dwell = None;
    let original = ui.style().always_scroll_the_only_direction;
    if horizontal {
        let hovered = previous.is_some_and(|previous| {
            ui.rect_contains_pointer(previous.rect.intersect(ui.clip_rect()))
        });
        let can_move = previous.is_some_and(|previous| {
            previous.maximum > 0.5
                && ((smooth.y < 0.0 && previous.offset < previous.maximum - 0.5)
                    || (smooth.y > 0.0 && previous.offset > 0.5))
        });
        let overflowing = previous.is_some_and(|previous| previous.maximum > 0.5);

        if hovered
            && ui.input(|input| input.focused)
            && let Some(pointer) = pointer
        {
            dwell = Some(
                previous
                    .and_then(|hover| hover.dwell)
                    .filter(|(anchor, _)| anchor.distance(pointer) <= 6.0)
                    .unwrap_or((pointer, now)),
            );
        }
        let ready = !delayed
            || gesture.axis == Some(Axis::Horizontal)
            || dwell.is_some_and(|(_, since)| now - since >= SHELF_HOVER_DELAY);
        let allow = if hovered && overflowing && ready {
            gesture.horizontal(key, can_move)
        } else {
            false
        };
        ui.style_mut().always_scroll_the_only_direction = allow;
        area = area.scroll_source(egui::scroll_area::ScrollSource {
            mouse_wheel: allow,
            ..Default::default()
        });
        ui.ctx()
            .data_mut(|data| data.insert_temp(gesture_key, gesture));
    }
    let output = area.show(ui, contents);
    ui.style_mut().always_scroll_the_only_direction = original;
    if horizontal {
        // inner_rect is the space available before layout, not the row's final
        // height. Lower shelves can extend past it inside a vertical ScrollArea.
        let mut visible_row = output.inner_rect;
        visible_row.max.y = visible_row.min.y + output.content_size.y;
        let dwell = if ui.rect_contains_pointer(visible_row) && ui.input(|input| input.focused) {
            dwell.or_else(|| pointer.map(|pointer| (pointer, now)))
        } else {
            None
        };
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                key,
                Hover {
                    rect: visible_row.intersect(ui.clip_rect()),
                    offset: output.state.offset.x,
                    maximum: (output.content_size.x - output.inner_rect.width()).max(0.0),
                    dwell,
                },
            )
        });
    } else if axes.y {
        let after = ui.input(|input| input.smooth_scroll_delta.y);
        if smooth.y != 0.0 && after != smooth.y {
            ui.ctx().data_mut(|data| {
                let gesture = data.get_temp_mut_or_default::<Gesture>(gesture_key);
                if gesture.axis != Some(Axis::Horizontal) {
                    gesture.axis = Some(Axis::Vertical);
                }
            });
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel_event(delta: Vec2, shift: bool) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            modifiers: egui::Modifiers {
                shift,
                ..Default::default()
            },
            phase: egui::TouchPhase::Move,
        }
    }

    #[test]
    fn shelf_hover_delay_keeps_chips_and_explicit_sideways_input_immediate() {
        for (delayed, wait, delta, shift, moving, horizontal) in [
            (true, 0.10, Vec2::new(0.0, -120.0), false, false, false),
            (true, 0.26, Vec2::new(0.0, -120.0), false, false, true),
            (true, 0.01, Vec2::new(-120.0, 0.0), false, false, true),
            (true, 0.01, Vec2::new(0.0, -120.0), true, false, true),
            (false, 0.01, Vec2::new(0.0, -120.0), false, false, true),
            (true, 0.26, Vec2::new(0.0, -120.0), false, true, false),
        ] {
            let ctx = Context::default();
            let mut pointer = egui::Pos2::ZERO;
            let mut render = |time, mut events: Vec<egui::Event>| {
                events.insert(
                    0,
                    egui::Event::ModifiersChanged(egui::Modifiers {
                        shift,
                        ..Default::default()
                    }),
                );
                let mut offsets = Vec2::ZERO;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::new(500.0, 400.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let page = show(
                            ui,
                            ScrollArea::vertical().id_salt("page").animated(false),
                            egui::Vec2b::new(false, true),
                            |ui| {
                                let area = ScrollArea::horizontal().id_salt("row").animated(false);
                                let row = show_with_delay(
                                    ui,
                                    area,
                                    egui::Vec2b::new(true, false),
                                    delayed,
                                    |ui| {
                                        ui.allocate_space(Vec2::new(1200.0, 72.0));
                                    },
                                );
                                pointer = row.inner_rect.min + Vec2::splat(10.0);
                                offsets.x = row.state.offset.x;
                                ui.allocate_space(Vec2::new(100.0, 1000.0));
                            },
                        );
                        offsets.y = page.state.offset.y;
                    },
                );
                output.textures_delta.clear();
                (offsets, pointer)
            };
            let (_, pointer) = render(0.0, vec![]);
            render(0.01, vec![egui::Event::PointerMoved(pointer)]);
            if moving {
                render(
                    0.21,
                    vec![egui::Event::PointerMoved(pointer + Vec2::new(30.0, 0.0))],
                );
            }
            render(0.01 + wait, vec![wheel_event(delta, shift)]);
            let (offset, _) = render(0.06 + wait, vec![]);
            assert_eq!(
                offset.x > 0.0,
                horizontal,
                "delayed={delayed}, wait={wait}, shift={shift}"
            );
            assert_eq!(offset.y > 0.0, !horizontal);
            if delayed && !shift && horizontal && !moving {
                let (continued, _) = render(
                    0.08 + wait,
                    vec![
                        egui::Event::PointerMoved(pointer + Vec2::new(30.0, 0.0)),
                        wheel_event(delta, false),
                    ],
                );
                assert!(
                    continued.x > offset.x,
                    "an owned gesture does not wait again"
                );
                assert_eq!(continued.y, 0.0);
            }
        }
    }

    #[test]
    fn a_continuing_page_gesture_is_not_stolen_after_the_shelf_dwell_expires() {
        let ctx = Context::default();
        let mut pointer = egui::Pos2::ZERO;
        let mut render = |time, events| {
            let mut offset = Vec2::ZERO;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(500.0, 400.0),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let page = show(
                        ui,
                        ScrollArea::vertical().id_salt("page").animated(false),
                        egui::Vec2b::new(false, true),
                        |ui| {
                            let row = shelf(
                                ui,
                                ScrollArea::horizontal().id_salt("row").animated(false),
                                |ui| {
                                    ui.allocate_space(Vec2::new(1200.0, 72.0));
                                },
                            );
                            pointer = row.inner_rect.min + Vec2::splat(10.0);
                            offset.x = row.state.offset.x;
                            ui.allocate_space(Vec2::new(100.0, 2000.0));
                        },
                    );
                    offset.y = page.state.offset.y;
                },
            );
            output.textures_delta.clear();
            (offset, pointer)
        };
        let (_, pointer) = render(0.0, vec![]);
        render(0.01, vec![egui::Event::PointerMoved(pointer)]);
        let mut offset = Vec2::ZERO;
        for frame in 0..9 {
            offset = render(
                0.02 + f64::from(frame) * 0.05,
                vec![wheel_event(Vec2::new(0.0, -2.0), false)],
            )
            .0;
        }
        assert_eq!(offset.x, 0.0);
        assert!(offset.y > 0.0);
    }

    #[test]
    fn separate_horizontal_rows_receive_wheel_gestures_without_scrolling_the_page() {
        let ctx = Context::default();
        let mut rows = [Rect::NOTHING; 2];
        let mut offsets = [0.0; 2];
        let mut page_offset = 0.0;
        let mut render = |time, target: Option<usize>, wheel| {
            let mut events = Vec::new();
            if let Some(index) = target {
                events.push(egui::Event::PointerMoved(rows[index].center()));
            }
            if wheel {
                events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -100.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                });
            }
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(500.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let page = show(
                        ui,
                        ScrollArea::vertical().id_salt("page").animated(false),
                        egui::Vec2b::new(false, true),
                        |ui| {
                            for index in 0..2 {
                                let row = show(
                                    ui,
                                    ScrollArea::horizontal()
                                        .id_salt(("row", index))
                                        .animated(false),
                                    egui::Vec2b::new(true, false),
                                    |ui| {
                                        ui.allocate_space(Vec2::new(1200.0, 72.0));
                                    },
                                );
                                rows[index] = Rect::from_min_size(
                                    row.inner_rect.min,
                                    Vec2::new(
                                        row.inner_rect.width(),
                                        row.content_size.y.min(row.inner_rect.height()),
                                    ),
                                );
                                offsets[index] = row.state.offset.x;
                            }
                            ui.allocate_space(Vec2::new(100.0, 1000.0));
                        },
                    );
                    page_offset = page.state.offset.y;
                },
            );
            output.textures_delta.clear();
            (offsets, page_offset)
        };
        render(0.0, None, false);
        render(0.016, None, false);
        render(0.032, Some(0), true);
        let (first, page) = render(0.1, None, false);
        assert!(first[0] > 0.0);
        assert_eq!(first[1], 0.0);
        assert_eq!(page, 0.0);
        render(1.0, Some(1), true);
        let (second, page) = render(1.1, None, false);
        assert_eq!(second[0], first[0]);
        assert!(second[1] > 0.0);
        assert_eq!(page, 0.0);
    }

    #[test]
    fn vertical_gestures_cannot_be_stolen_by_a_horizontal_row() {
        let mut gesture = Gesture {
            axis: Some(Axis::Vertical),
            ..Default::default()
        };
        assert!(!gesture.horizontal(Id::new("shelf"), true));
    }

    #[test]
    fn a_wheel_gesture_over_a_row_starts_immediately_and_keeps_its_owner() {
        let mut gesture = Gesture::default();
        gesture.input(0.0, Vec2::new(0.0, -100.0), false, Vec2::ZERO);
        assert!(gesture.horizontal(Id::new("first"), true));
        assert!(!gesture.horizontal(Id::new("other"), true));
        gesture.input(1.0, Vec2::new(0.0, -100.0), false, Vec2::ZERO);
        assert!(gesture.horizontal(Id::new("other"), true));
    }

    #[test]
    fn explicit_sideways_input_and_shift_wheel_work_without_a_hover_delay() {
        for (delta, shift) in [
            (Vec2::new(100.0, 2.0), false),
            (Vec2::new(0.0, -100.0), true),
        ] {
            let mut gesture = Gesture::default();
            gesture.input(0.0, delta, shift, Vec2::ZERO);
            assert!(gesture.horizontal(Id::new("shelf"), true));
        }
        assert!(!Gesture::default().horizontal(Id::new("edge"), false));
    }
}
