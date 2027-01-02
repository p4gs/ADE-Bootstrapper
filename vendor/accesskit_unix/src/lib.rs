//! Stand-in for AccessKit's Linux adapter. The Control Center ships on macOS
//! only, so this is never compiled into it. On Linux it does nothing: there is
//! NO screen reader support. Remove it when AccessKit moves to zbus 6.
use accesskit::{ActionHandler, ActivationHandler, DeactivationHandler, Rect, TreeUpdate};

pub struct Adapter;

impl Adapter {
    pub fn new(
        _: impl 'static + ActivationHandler + Send,
        _: impl 'static + ActionHandler + Send,
        _: impl 'static + DeactivationHandler + Send,
    ) -> Self {
        Self
    }
    pub fn set_root_window_bounds(&mut self, _: Rect, _: Rect) {}
    pub fn update_if_active(&mut self, _: impl FnOnce() -> TreeUpdate) {}
    pub fn update_window_focus_state(&mut self, _: bool) {}
}
