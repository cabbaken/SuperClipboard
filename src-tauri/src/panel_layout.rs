#[derive(Clone, Copy, Debug)]
pub(crate) struct SideAnchor {
    pub x: i32,
    pub top: i32,
    pub bottom: i32,
}
impl SideAnchor {
    pub(crate) fn point(x: i32, y: i32) -> Self {
        Self {
            x,
            top: y,
            bottom: y,
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct SideLayout {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub(crate) fn side_layout(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
    anchor: Option<SideAnchor>,
) -> SideLayout {
    let margin = (12.0 * scale).round() as u32;
    let horizontal = margin.min(width.saturating_sub(1) / 2);
    let vertical = margin.min(height.saturating_sub(1) / 2);
    let panel_width = ((400.0 * scale).round() as u32)
        .max(1)
        .min(width.saturating_sub(horizontal * 2).max(1));
    let panel_height = ((540.0 * scale).round() as u32)
        .max(1)
        .min(height.saturating_sub(vertical * 2).max(1));
    let left = i64::from(x) + i64::from(horizontal);
    let top = i64::from(y) + i64::from(vertical);
    let right = i64::from(x) + i64::from(width) - i64::from(horizontal);
    let bottom = i64::from(y) + i64::from(height) - i64::from(vertical);
    let max_x = (right - i64::from(panel_width)).max(left);
    let max_y = (bottom - i64::from(panel_height)).max(top);
    let (target_x, target_y) = match anchor {
        Some(anchor) => {
            let gap = (8.0 * scale).round() as i64;
            let beside = i64::from(anchor.x) + gap;
            let below = i64::from(anchor.bottom) + gap;
            let px = if beside <= max_x {
                beside
            } else {
                i64::from(anchor.x) - i64::from(panel_width) - gap
            };
            let py = if below <= max_y {
                below
            } else {
                i64::from(anchor.top) - i64::from(panel_height) - gap
            };
            (px.clamp(left, max_x), py.clamp(top, max_y))
        }
        None => (max_x, max_y),
    };
    SideLayout {
        x: target_x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y: target_y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        width: panel_width,
        height: panel_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_below_the_caret_and_leaves_the_editing_line_visible() {
        assert_eq!(
            side_layout(
                0,
                0,
                1920,
                1040,
                1.0,
                Some(SideAnchor {
                    x: 300,
                    top: 100,
                    bottom: 120
                })
            ),
            SideLayout {
                x: 308,
                y: 128,
                width: 400,
                height: 540
            }
        );
    }
    #[test]
    fn opens_beside_the_mouse_when_there_is_no_caret() {
        assert_eq!(
            side_layout(0, 0, 1920, 1040, 1.0, Some(SideAnchor::point(300, 200))),
            SideLayout {
                x: 308,
                y: 208,
                width: 400,
                height: 540
            }
        );
    }
    #[test]
    fn flips_above_and_left_near_the_bottom_right_edge() {
        assert_eq!(
            side_layout(
                0,
                0,
                1920,
                1040,
                1.0,
                Some(SideAnchor {
                    x: 1900,
                    top: 1000,
                    bottom: 1020
                })
            ),
            SideLayout {
                x: 1492,
                y: 452,
                width: 400,
                height: 540
            }
        );
    }
    #[test]
    fn uses_the_anchor_monitor_with_negative_coordinates_and_a_taskbar() {
        assert_eq!(
            side_layout(
                -1920,
                40,
                1920,
                1000,
                1.0,
                Some(SideAnchor::point(-1800, 100))
            ),
            SideLayout {
                x: -1792,
                y: 108,
                width: 400,
                height: 540
            }
        );
    }
    #[test]
    fn scales_the_popup_and_gap_on_a_high_dpi_monitor() {
        assert_eq!(
            side_layout(
                0,
                0,
                3840,
                2080,
                2.0,
                Some(SideAnchor {
                    x: 500,
                    top: 200,
                    bottom: 240
                })
            ),
            SideLayout {
                x: 516,
                y: 256,
                width: 800,
                height: 1080
            }
        );
    }
    #[test]
    fn clamps_a_small_work_area_and_an_offscreen_anchor() {
        assert_eq!(
            side_layout(
                100,
                200,
                300,
                280,
                1.0,
                Some(SideAnchor::point(-1000, -1000))
            ),
            SideLayout {
                x: 112,
                y: 212,
                width: 276,
                height: 256
            }
        );
        assert_eq!(
            side_layout(0, 0, 10, 10, 2.0, Some(SideAnchor::point(1000, 1000))),
            SideLayout {
                x: 4,
                y: 4,
                width: 2,
                height: 2
            }
        );
    }
    #[test]
    fn retains_an_onscreen_fallback_when_neither_anchor_is_available() {
        assert_eq!(
            side_layout(-1920, 40, 1920, 1000, 1.0, None),
            SideLayout {
                x: -412,
                y: 488,
                width: 400,
                height: 540
            }
        );
    }
}
