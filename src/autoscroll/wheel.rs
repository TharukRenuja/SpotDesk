//! Wheel gestures keep their axis; a resting pointer may opt into a horizontal row.

use egui::{Context, Id, Pos2, Rect, ScrollArea, Ui, Vec2};

const HOVER_SECONDS: f64 = 0.45;
const GESTURE_PAUSE: f64 = 0.22;
const POINTER_SLOP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy)]
struct Gesture {
    frame: u64,
    last_event: f64,
    last_vertical: f64,
    axis: Option<Axis>,
    owner: Option<Id>,
}
impl Default for Gesture {
    fn default() -> Self {
        Self {
            frame: u64::MAX,
            last_event: f64::NEG_INFINITY,
            last_vertical: f64::NEG_INFINITY,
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
    fn horizontal(
        &mut self,
        owner: Id,
        now: f64,
        hovered_since: Option<f64>,
        can_move: bool,
    ) -> bool {
        if self.axis == Some(Axis::Vertical) || self.owner.is_some_and(|id| id != owner) {
            return false;
        }
        if self.axis == Some(Axis::Horizontal) {
            self.owner = Some(owner);
            return true;
        }
        let rested = hovered_since.is_some_and(|since| now - since >= HOVER_SECONDS)
            && now - self.last_vertical >= HOVER_SECONDS;
        if rested && can_move {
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
    anchor: Option<(Pos2, f64)>,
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
    mut area: ScrollArea,
    axes: egui::Vec2b,
    contents: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let mut gesture = begin(ui.ctx());
    let gesture_key = gesture_id(ui.ctx());
    let key = ui.next_auto_id().with("wheel-hover");
    let previous = ui.ctx().data(|data| data.get_temp::<Hover>(key));
    let (now, pointer, smooth) = ui.input(|input| {
        (
            input.time,
            input.pointer.hover_pos(),
            input.smooth_scroll_delta,
        )
    });
    let horizontal = axes.x && !axes.y;
    let mut anchor = previous.and_then(|previous| previous.anchor);
    let original = ui.style().always_scroll_the_only_direction;
    if horizontal {
        let hovered = previous.is_some_and(|previous| {
            ui.rect_contains_pointer(previous.rect.intersect(ui.clip_rect()))
        });
        if let Some(pointer) = pointer.filter(|_| hovered) {
            if anchor.is_none_or(|(before, _)| before.distance(pointer) > POINTER_SLOP) {
                anchor = Some((pointer, now));
            }
        } else {
            anchor = None;
        }
        let can_move = previous.is_some_and(|previous| {
            previous.maximum > 0.5
                && ((smooth.y < 0.0 && previous.offset < previous.maximum - 0.5)
                    || (smooth.y > 0.0 && previous.offset > 0.5))
        });
        let overflowing = previous.is_some_and(|previous| previous.maximum > 0.5);
        let allow = if hovered && overflowing {
            gesture.horizontal(key, now, anchor.map(|(_, since)| since), can_move)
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
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                key,
                Hover {
                    rect: output.inner_rect.intersect(ui.clip_rect()),
                    offset: output.state.offset.x,
                    maximum: (output.content_size.x - output.inner_rect.width()).max(0.0),
                    anchor,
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
                    gesture.last_vertical = now;
                }
            });
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vertical_gestures_cannot_be_stolen_by_a_rested_shelf() {
        let mut gesture = Gesture {
            axis: Some(Axis::Vertical),
            ..Default::default()
        };
        assert!(!gesture.horizontal(Id::new("shelf"), 2.0, Some(0.0), true));
    }
    #[test]
    fn stationary_hover_arms_only_after_vertical_scrolling_has_stopped() {
        let mut gesture = Gesture {
            last_vertical: 1.0,
            ..Default::default()
        };
        let id = Id::new("shelf");
        assert!(!gesture.horizontal(id, 1.2, Some(0.0), true));
        assert!(gesture.horizontal(id, 1.6, Some(0.0), true));
        assert!(!gesture.horizontal(Id::new("other"), 1.7, Some(0.0), true));
    }
    #[test]
    fn explicit_sideways_input_skips_the_hover_wait_and_edges_bubble() {
        let mut gesture = Gesture::default();
        gesture.input(0.0, Vec2::new(100.0, 2.0), false, Vec2::ZERO);
        assert!(gesture.horizontal(Id::new("shelf"), 0.0, None, true));
        let mut ordinary = Gesture::default();
        assert!(!ordinary.horizontal(Id::new("edge"), 2.0, Some(0.0), false));
    }
    #[test]
    fn shift_wheel_is_immediate_and_a_new_gesture_releases_ownership() {
        let mut gesture = Gesture::default();
        gesture.input(0.0, Vec2::new(0.0, -100.0), true, Vec2::ZERO);
        assert!(gesture.horizontal(Id::new("first"), 0.0, None, true));
        gesture.input(1.0, Vec2::new(0.0, -100.0), false, Vec2::ZERO);
        assert!(gesture.horizontal(Id::new("second"), 1.0, Some(0.0), true));
    }
}
