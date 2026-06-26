use niri_ipc::{Event, Request, Response};
use niri_ipc::socket::Socket;
use std::io::{Result, Error, ErrorKind};

use super::{CompositorBackend, UnifiedWorkspace, UnifiedWindow, UnifiedEvent};

pub struct NiriIntegration {
    socket: Socket,
}

impl NiriIntegration {
    // connect to the niri ipc socket
    pub fn new() -> Result<Self> {
        let socket = Socket::connect()?;
        Ok(Self { socket })
    }

    // requests niri compositor, and returns the response
    pub fn send_request(&mut self, request: Request) -> Result<std::result::Result<Response, String>> {
        self.socket.send(request)
    }

    // all wkspcs
    pub fn workspaces(&mut self) -> Result<std::result::Result<Response, String>> {
        self.send_request(Request::Workspaces)
    }

    // all wins
    pub fn windows(&mut self) -> Result<std::result::Result<Response, String>> {
        self.send_request(Request::Windows)
    }

    // listen event from the eventstream
    pub fn listen_events<F>(&mut self, mut callback: F) -> Result<()>
    where
        F: FnMut(Event),
    {
        // to listen to events WITHOUT consuming self.socket, we connect to new socket (change)
        let mut event_socket = Socket::connect()?;
        let reply = event_socket.send(Request::EventStream)?;

        if matches!(reply, Ok(Response::Handled)) {
            let mut read_event = event_socket.read_events(); // use event socket (NOT self)

            while let Ok(event) = read_event() {
                callback(event);
            }
            Ok(())
        } else {
            Err(Error::new(
                ErrorKind::Other,
                format!("error(102): [neon/niri] - failed to subscribe to event stream: {:?}", reply)
            ))
        }
    }
}

impl CompositorBackend for NiriIntegration {
    fn get_workspaces(&mut self) -> Result<Vec<UnifiedWorkspace>> {
        let reply = self.workspaces()?;
        match reply {
            Ok(Response::Workspaces(workspaces)) => {
                let mut result = Vec::new();
                for w in workspaces {
                    result.push(UnifiedWorkspace {
                        id: w.id as i32,
                        name: w.name.clone().unwrap_or_else(|| format!("{}", w.idx)),
                        is_active: w.is_active,
                    });
                }
                Ok(result)
            }
            Ok(other) => Err(Error::new(
                ErrorKind::Other,
                format!("error(103): [neon/niri] - unexpected response for workspaces: {:?}", other),
            )),
            Err(e) => Err(Error::new(ErrorKind::Other, e)),
        }
    }

    fn get_windows(&mut self) -> Result<Vec<UnifiedWindow>> {
        let reply = self.windows()?;
        match reply {
            Ok(Response::Windows(windows)) => {
                let mut result = Vec::new();
                for w in windows {
                    result.push(UnifiedWindow {
                        id: w.id.to_string(),
                        title: w.title.clone().unwrap_or_default(),
                        class: w.app_id.clone().unwrap_or_default(),
                        workspace_id: w.workspace_id.unwrap_or(0) as i32,
                    });
                }
                Ok(result)
            }
            Ok(other) => Err(Error::new(
                ErrorKind::Other,
                format!("error(104): [neon/niri] - unexpected response for windows: {:?}", other),
            )),
            Err(e) => Err(Error::new(ErrorKind::Other, e)),
        }
    }

    fn switch_workspace(&mut self, id: i32) -> Result<()> {
        let req = Request::Action(niri_ipc::Action::FocusWorkspace {
            reference: niri_ipc::WorkspaceReferenceArg::Id(id as u64),
        });
        let reply = self.send_request(req)?;
        match reply {
            Ok(Response::Handled) => Ok(()),
            Ok(other) => Err(Error::new(
                ErrorKind::Other,
                format!("error(105): [neon/niri] - unexpected response for switch_workspace: {:?}", other),
            )),
            Err(e) => Err(Error::new(ErrorKind::Other, e)),
        }
    }

    fn start_event_loop(&mut self, callback: Box<dyn Fn(UnifiedEvent) + Send + 'static>) -> Result<()> {
        let mut known_workspaces = std::collections::HashSet::new();
        if let Ok(Ok(Response::Workspaces(workspaces))) = self.workspaces() {
            for w in workspaces {
                known_workspaces.insert(w.id);
            }
        }

        self.listen_events(move |event| {
            match event {
                Event::WorkspaceActivated { id, .. } => {
                    callback(UnifiedEvent::WorkspaceChanged(id as i32));
                }
                Event::WindowFocusChanged { id } => {
                    if let Some(win_id) = id {
                        callback(UnifiedEvent::WindowFocused(win_id.to_string()));
                    }
                }
                Event::WorkspacesChanged { workspaces } => {
                    let mut current_ids = std::collections::HashSet::new();
                    for w in &workspaces {
                        current_ids.insert(w.id);
                        if !known_workspaces.contains(&w.id) {
                            callback(UnifiedEvent::WorkspaceCreated(w.id as i32));
                        }
                    }
                    for id in &known_workspaces {
                        if !current_ids.contains(id) {
                            callback(UnifiedEvent::WorkspaceDestroyed(*id as i32));
                        }
                    }
                    known_workspaces = current_ids;
                }
                _ => {}
            }
        })
    }
}
