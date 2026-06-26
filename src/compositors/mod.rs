pub mod hyprland;
pub mod niri;

use std::io::{Error, ErrorKind, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnifiedWorkspace {
    pub id: i32,
    pub name: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnifiedWindow {
    pub id: String,
    pub title: String,
    pub class: String,
    pub workspace_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnifiedEvent {
    WorkspaceChanged(i32),
    WindowFocused(String),
    WorkspaceCreated(i32),
    WorkspaceDestroyed(i32),
}

pub trait CompositorBackend: Send + Sync {
    fn get_workspaces(&mut self) -> Result<Vec<UnifiedWorkspace>>;
    fn get_windows(&mut self) -> Result<Vec<UnifiedWindow>>;
    fn switch_workspace(&mut self, id: i32) -> Result<()>;
    fn start_event_loop(&mut self, callback: Box<dyn Fn(UnifiedEvent) + Send + 'static>) -> Result<()>;
}

pub fn detect_and_init() -> Result<Box<dyn CompositorBackend>> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        return Ok(Box::new(hyprland::HyprlandIntegration::new()?));
    }

    if std::env::var_os("NIRI_SOCKET").is_some() {
        return Ok(Box::new(niri::NiriIntegration::new()?));
    }

    Err(Error::new(
        ErrorKind::NotFound,
        "error(100): [neon/compositors] - there are no supported wayland compositors running, cannot run neon.",
    ))
}
