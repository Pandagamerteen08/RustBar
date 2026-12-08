//! Bar geometry for every docked edge, in physical pixels.
//!
//! One function decides where the bar is drawn; one decides what strip Windows
//! should reserve. Keeping them separate is what lets the Liquid Glass preset
//! float the bar while still reserving a full work-area strip, so maximised
//! windows never slide underneath it.

use core_win32::Bounds;
use core_win32::appbar::Edge;

/// Resolved geometry for one bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarGeometry {
    /// Where the bar paints.
    pub bounds: Bounds,
    /// What Windows reserves as work area (always edge-to-edge).
    pub reserved: Bounds,
    pub edge: Edge,
    pub thickness: f32,
    /// True when the bar is inset from the screen edge (island / floating).
    pub floating: bool,
}

/// Compute bar geometry inside a monitor's work area.
///
/// * `monitor` - the monitor's full bounds.
/// * `thickness` - bar height for horizontal edges, width for vertical ones.
/// * `floating` - inset the painted bar by `margin` on the two non-docked sides.
/// * `margin` - inset in pixels, already DPI-scaled.
pub fn bar_bounds(
    monitor: Bounds,
    edge: Edge,
    thickness: f32,
    floating: bool,
    margin: f32,
) -> BarGeometry {
    let reserved = reserved_strip(monitor, edge, thickness);
    let inset = if floating { margin } else { 0.0 };
    let bounds = match edge {
        Edge::Bottom => Bounds::new(
            monitor.x + inset,
            monitor.bottom() - thickness - inset,
            (monitor.w - inset * 2.0).max(0.0),
            thickness,
        ),
        Edge::Top => Bounds::new(
            monitor.x + inset,
            monitor.y + inset,
            (monitor.w - inset * 2.0).max(0.0),
            thickness,
        ),
        Edge::Left => Bounds::new(
            monitor.x + inset,
            monitor.y + inset,
            thickness,
            (monitor.h - inset * 2.0).max(0.0),
        ),
        Edge::Right => Bounds::new(
            monitor.right() - thickness - inset,
            monitor.y + inset,
            thickness,
            (monitor.h - inset * 2.0).max(0.0),
        ),
    };
    BarGeometry {
        bounds,
        reserved,
        edge,
        thickness,
        floating,
    }
}

/// The edge-to-edge strip Windows should treat as occupied by the bar.
pub fn reserved_strip(monitor: Bounds, edge: Edge, thickness: f32) -> Bounds {
    match edge {
        Edge::Bottom => Bounds::new(
            monitor.x,
            monitor.bottom() - thickness,
            monitor.w,
            thickness,
        ),
        Edge::Top => Bounds::new(monitor.x, monitor.y, monitor.w, thickness),
        Edge::Left => Bounds::new(monitor.x, monitor.y, thickness, monitor.h),
        Edge::Right => Bounds::new(monitor.right() - thickness, monitor.y, thickness, monitor.h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> Bounds {
        Bounds::new(0.0, 0.0, 1920.0, 1080.0)
    }

    #[test]
    fn bottom_bar_sits_on_bottom_edge() {
        let geometry = bar_bounds(monitor(), Edge::Bottom, 48.0, false, 0.0);
        assert_eq!(geometry.bounds.y, 1032.0);
        assert_eq!(geometry.bounds.h, 48.0);
        assert_eq!(geometry.bounds.w, 1920.0);
    }

    #[test]
    fn floating_bar_is_inset_but_reserves_full_strip() {
        let geometry = bar_bounds(monitor(), Edge::Bottom, 48.0, true, 8.0);
        assert_eq!(geometry.bounds.x, 8.0);
        assert_eq!(geometry.bounds.w, 1904.0);
        assert_eq!(geometry.bounds.y, 1024.0);
        assert_eq!(geometry.reserved.y, 1032.0);
        assert_eq!(geometry.reserved.w, 1920.0);
    }

    #[test]
    fn right_edge_uses_thickness_as_width() {
        let geometry = bar_bounds(monitor(), Edge::Right, 56.0, false, 0.0);
        assert_eq!(geometry.bounds.x, 1864.0);
        assert_eq!(geometry.bounds.w, 56.0);
        assert_eq!(geometry.bounds.h, 1080.0);
    }
}
