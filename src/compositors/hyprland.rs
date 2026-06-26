use hyprland::data::{Clients, Workspaces};
use hyprland::dispatch::{Dispatch, DispatchType, WorkspaceIdentifierWithSpecial};
use hyprland::event_listener::EventListener;
use hyprland::shared::{HyprData, HyprError, WorkspaceType, HyprDataActive};
use std::io::{Result, Error, ErrorKind};

use super::{CompositorBackend, UnifiedWorkspace, UnifiedWindow, UnifiedEvent};

pub struct HyprlandIntegration {
    pub listener: EventListener,
}

impl HyprlandIntegration {
    // connect to the hyprland ipc socket
    pub fn new() -> Result<Self> {
        Ok(Self {
            listener: EventListener::new()
        })
    }

    // requests hyprland compositor, and returns the response
    pub fn send_request(&mut self, request: DispatchType) -> std::result::Result<(), HyprError> {
        Dispatch::call(request)
    }

    // all wkspcs
    pub fn workspaces(&mut self) -> std::result::Result<Workspaces, HyprError> {
        Workspaces::get()
    }

    // all clients (basically wins but name diff)
    pub fn windows(&mut self) -> std::result::Result<Clients, HyprError> {
        Clients::get()
    }

    // listen event from the eventstream
    pub fn listen_events(&mut self) -> Result<()> {
        if let Err(e) = self.listener.start_listener() {
            Err(Error::new(
                ErrorKind::Other,
                format!("error(101): [neon/hyprland] - failed to subscribe to event stream: {:?}", e)
            ))
        } else {
            Ok(())
        }
    }
}

impl CompositorBackend for HyprlandIntegration {
    fn get_workspaces(&mut self) -> Result<Vec<UnifiedWorkspace>> {
        let active = hyprland::data::Workspace::get_active()
            .map_err(|e: HyprError| Error::new(ErrorKind::Other, e.to_string()))?;
        let list = Workspaces::get()
            .map_err(|e: HyprError| Error::new(ErrorKind::Other, e.to_string()))?;
        let mut result = Vec::new();
        for w in list {
            result.push(UnifiedWorkspace {
                id: w.id,
                name: w.name.clone(),
                is_active: w.id == active.id,
            });
        }
        Ok(result)
    }

    fn get_windows(&mut self) -> Result<Vec<UnifiedWindow>> {
        let list = Clients::get()
            .map_err(|e: HyprError| Error::new(ErrorKind::Other, e.to_string()))?;
        let mut result = Vec::new();
        for c in list {
            result.push(UnifiedWindow {
                id: c.address.to_string(),
                title: c.title.clone(),
                class: c.class.clone(),
                workspace_id: c.workspace.id,
            });
        }
        Ok(result)
    }

    fn switch_workspace(&mut self, id: i32) -> Result<()> {
        Dispatch::call(DispatchType::Workspace(WorkspaceIdentifierWithSpecial::Id(id)))
            .map_err(|e: HyprError| Error::new(ErrorKind::Other, e.to_string()))
    }

    fn start_event_loop(&mut self, callback: Box<dyn Fn(UnifiedEvent) + Send + 'static>) -> Result<()> {
        let cb = std::sync::Arc::new(callback);

        // to detect wkspc change
        let cb_clone = cb.clone();
        self.listener.add_workspace_change_handler(move |w| {
            let id = match w {
                WorkspaceType::Regular(s) => s.parse::<i32>().unwrap_or(-1),
                WorkspaceType::Special(_) => -2,
            };
            cb_clone(UnifiedEvent::WorkspaceChanged(id));
        });

        // new wkspc added
        let cb_clone = cb.clone();
        self.listener.add_workspace_added_handler(move |w| {
            let id = match w {
                WorkspaceType::Regular(s) => s.parse::<i32>().unwrap_or(-1),
                WorkspaceType::Special(_) => -2,
            };
            cb_clone(UnifiedEvent::WorkspaceCreated(id));
        });

        // wkspc is deleted (basically an app closed in it)
        let cb_clone = cb.clone();
        self.listener.add_workspace_destroy_handler(move |w| {
            let id = match w {
                WorkspaceType::Regular(s) => s.parse::<i32>().unwrap_or(-1),
                WorkspaceType::Special(_) => -2,
            };
            cb_clone(UnifiedEvent::WorkspaceDestroyed(id));
        });

        // a window's focus changes
        let cb_clone = cb.clone();
        self.listener.add_active_window_change_handler(move |data| {
            if let Some(d) = data {
                cb_clone(UnifiedEvent::WindowFocused(d.window_address.to_string()));
            }
        });

        self.listen_events()
    }
}
