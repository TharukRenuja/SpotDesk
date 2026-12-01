//! Presentation selection for chapter markers supplied by SpotCore.
pub use spotcore::web::ChapterMarker;

pub fn at(markers: &[ChapterMarker], position: u32) -> Option<(usize, &ChapterMarker)> {
    markers
        .iter()
        .enumerate()
        .rev()
        .find(|(_, marker)| marker.start_ms <= position)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn active_marker_follows_playback_position() {
        let markers = vec![
            ChapterMarker {
                start_ms: 1000,
                title: "Intro".into(),
            },
            ChapterMarker {
                start_ms: 60000,
                title: "Topic".into(),
            },
        ];
        assert!(at(&markers, 0).is_none());
        assert_eq!(at(&markers, 1000).unwrap().0, 0);
        assert_eq!(at(&markers, 60000).unwrap().0, 1);
    }
}
