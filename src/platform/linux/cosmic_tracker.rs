use crate::core::collider::WindowCollider;
use crate::platform::{DesktopSnapshot, WindowTracker};
use cosmic_protocols::overlap_notify::v1::client::{
    zcosmic_overlap_notification_v1, zcosmic_overlap_notify_v1,
};
use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1, zcosmic_toplevel_info_v1,
};
use cosmic_protocols::workspace::v1::client::zcosmic_workspace_handle_v1;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use wayland_client::protocol::{wl_compositor, wl_output, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1, ext_foreign_toplevel_list_v1,
};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1, ext_workspace_handle_v1, ext_workspace_manager_v1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

#[derive(Default)]
struct OutputEntry {
    wl_output: Option<wl_output::WlOutput>,
    global_x: i32,
    global_y: i32,
}

#[derive(Clone, Copy)]
struct OutputGeom {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

struct TrackedToplevel {
    stable_id: u64,
    cosmic_handle: Option<zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1>,
    app_id: String,
    title: String,
    minimized: bool,
    activated: bool,
    fullscreen: bool,
    workspaces: HashSet<u32>,
    geometries: HashMap<u32, OutputGeom>,
}

struct LayerProbe {
    _surface: wl_surface::WlSurface,
    _layer_surface: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    _notification: zcosmic_overlap_notification_v1::ZcosmicOverlapNotificationV1,
}

#[derive(Clone)]
struct OverlappingLayer {
    namespace: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Default)]
struct CosmicWaylandState {
    next_stable_id: u64,
    compositor: Option<wl_compositor::WlCompositor>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    overlap_notify: Option<zcosmic_overlap_notify_v1::ZcosmicOverlapNotifyV1>,
    foreign_list: Option<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1>,
    toplevel_info: Option<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1>,
    toplevel_info_version: u32,
    workspace_mgr: Option<ext_workspace_manager_v1::ExtWorkspaceManagerV1>,
    outputs: HashMap<u32, OutputEntry>,
    layer_probes: HashMap<u32, LayerProbe>,
    overlapping_layers: HashMap<(u32, String), OverlappingLayer>,
    workspace_states: HashMap<u32, bool>,
    foreign_to_stable: HashMap<u32, u64>,
    cosmic_to_stable: HashMap<u32, u64>,
    toplevels: HashMap<u64, TrackedToplevel>,
    pending_foreign: Vec<ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1>,
}

impl CosmicWaylandState {
    fn attach_cosmic_handle(
        &mut self,
        foreign: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        qh: &QueueHandle<Self>,
    ) {
        let Some(ref info) = self.toplevel_info else {
            self.pending_foreign.push(foreign.clone());
            return;
        };
        if self.toplevel_info_version < 2 {
            return;
        }
        let Some(&stable_id) = self.foreign_to_stable.get(&foreign.id().protocol_id()) else {
            return;
        };
        let cosmic_handle = info.get_cosmic_toplevel(foreign, qh, ());
        self.cosmic_to_stable
            .insert(cosmic_handle.id().protocol_id(), stable_id);
        if let Some(entry) = self.toplevels.get_mut(&stable_id) {
            entry.cosmic_handle = Some(cosmic_handle);
        }
    }

    fn setup_overlap_probes(&mut self, qh: &QueueHandle<Self>) {
        let (Some(compositor), Some(layer_shell), Some(overlap_notify)) = (
            self.compositor.as_ref(),
            self.layer_shell.as_ref(),
            self.overlap_notify.as_ref(),
        ) else {
            return;
        };

        let out_ids: Vec<u32> = self.outputs.keys().copied().collect();
        for out_id in out_ids {
            if self.layer_probes.contains_key(&out_id) {
                continue;
            }
            let Some(wl_out) = self
                .outputs
                .get(&out_id)
                .and_then(|entry| entry.wl_output.as_ref())
            else {
                continue;
            };

            let surface = compositor.create_surface(qh, ());
            let layer_surface = layer_shell.get_layer_surface(
                &surface,
                Some(wl_out),
                zwlr_layer_shell_v1::Layer::Bottom,
                "snowdrift-probe".into(),
                qh,
                (),
            );
            layer_surface.set_anchor(
                zwlr_layer_surface_v1::Anchor::Top
                    | zwlr_layer_surface_v1::Anchor::Bottom
                    | zwlr_layer_surface_v1::Anchor::Left
                    | zwlr_layer_surface_v1::Anchor::Right,
            );
            layer_surface.set_exclusive_zone(-1);
            surface.commit();

            let notification = overlap_notify.notify_on_overlap(&layer_surface, qh, out_id);
            self.layer_probes.insert(
                out_id,
                LayerProbe {
                    _surface: surface,
                    _layer_surface: layer_surface,
                    _notification: notification,
                },
            );
        }
    }
}

pub struct CosmicWindowTracker {
    conn: Connection,
    event_queue: EventQueue<CosmicWaylandState>,
    state: CosmicWaylandState,
}

impl CosmicWindowTracker {
    pub fn try_new() -> Option<Self> {
        std::env::var_os("WAYLAND_DISPLAY")?;
        let conn = Connection::connect_to_env().ok()?;
        let mut event_queue = conn.new_event_queue();
        let qh = event_queue.handle();
        let _registry = conn.display().get_registry(&qh, ());

        let mut state = CosmicWaylandState {
            next_stable_id: 1,
            ..CosmicWaylandState::default()
        };

        event_queue.roundtrip(&mut state).ok()?;
        event_queue.roundtrip(&mut state).ok()?;

        if state.toplevel_info.is_none() || state.toplevel_info_version < 2 {
            return None;
        }

        let pending = std::mem::take(&mut state.pending_foreign);
        for foreign in &pending {
            state.attach_cosmic_handle(foreign, &qh);
        }
        state.setup_overlap_probes(&qh);
        let _ = event_queue.roundtrip(&mut state);

        Some(Self {
            conn,
            event_queue,
            state,
        })
    }

    fn flush_and_dispatch(&mut self) {
        let _ = self.conn.flush();
        if let Some(guard) = self.event_queue.prepare_read() {
            let _ = guard.read();
        }
        let _ = self.event_queue.dispatch_pending(&mut self.state);
    }
}

impl WindowTracker for CosmicWindowTracker {
    fn poll(&mut self, _ignored_ids: &[u64]) -> DesktopSnapshot {
        self.flush_and_dispatch();

        let has_workspace_info = !self.state.workspace_states.is_empty();
        let mut dock_and_panel_ledges = Vec::new();
        let mut active_windows = Vec::new();
        let mut background_windows = Vec::new();
        let mut fullscreen_active = false;

        for (&(out_id, ref ident), layer) in &self.state.overlapping_layers {
            if layer.namespace.contains("snowdrift") || layer.width < 48 || layer.height < 18 {
                continue;
            }
            if layer.y <= 16 {
                continue;
            }
            let (ox, oy) = self
                .state
                .outputs
                .get(&out_id)
                .map(|o| (o.global_x, o.global_y))
                .unwrap_or((0, 0));

            let mut hasher = DefaultHasher::new();
            ident.hash(&mut hasher);
            out_id.hash(&mut hasher);
            let id = (1_u64 << 62) | (hasher.finish() & 0x3FFF_FFFF_FFFF_FFFF);

            dock_and_panel_ledges.push(WindowCollider {
                id,
                x: ox + layer.x,
                y: oy + layer.y,
                width: layer.width,
                height: layer.height,
            });
        }

        for tl in self.state.toplevels.values() {
            if tl.minimized {
                continue;
            }
            if tl.app_id == "io.github.Ghostyshka.Snowdrift" || tl.title == "Snowdrift Overlay" {
                continue;
            }

            if has_workspace_info && !tl.workspaces.is_empty() {
                let on_active_ws = tl.workspaces.iter().any(|ws_id| {
                    self.state
                        .workspace_states
                        .get(ws_id)
                        .copied()
                        .unwrap_or(false)
                });
                if !on_active_ws {
                    continue;
                }
            }

            if tl.fullscreen {
                fullscreen_active = true;
            }

            for (&out_id, geom) in &tl.geometries {
                if geom.width < 60 || geom.height < 32 {
                    continue;
                }
                let (ox, oy) = self
                    .state
                    .outputs
                    .get(&out_id)
                    .map(|o| (o.global_x, o.global_y))
                    .unwrap_or((0, 0));

                let collider = WindowCollider {
                    id: (tl.stable_id << 16) ^ u64::from(out_id),
                    x: ox + geom.x,
                    y: oy + geom.y,
                    width: geom.width,
                    height: geom.height,
                };

                if tl.activated {
                    active_windows.push(collider);
                } else {
                    background_windows.push(collider);
                }
            }
        }

        dock_and_panel_ledges.extend(active_windows);
        dock_and_panel_ledges.extend(background_windows);

        DesktopSnapshot {
            windows_top_to_bottom: dock_and_panel_ledges,
            fullscreen_active,
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for CosmicWaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                }
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(
                        registry.bind::<zwlr_layer_shell_v1::ZwlrLayerShellV1, _, _>(
                            name,
                            version.min(4),
                            qh,
                            (),
                        ),
                    );
                }
                "zcosmic_overlap_notify_v1" => {
                    state.overlap_notify = Some(
                        registry.bind::<zcosmic_overlap_notify_v1::ZcosmicOverlapNotifyV1, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                }
                "wl_output" => {
                    let out =
                        registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                    state.outputs.insert(
                        out.id().protocol_id(),
                        OutputEntry {
                            wl_output: Some(out),
                            global_x: 0,
                            global_y: 0,
                        },
                    );
                }
                "ext_foreign_toplevel_list_v1" => {
                    state.foreign_list = Some(
                        registry
                            .bind::<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, _, _>(
                                name,
                                version.min(1),
                                qh,
                                (),
                            ),
                    );
                }
                "zcosmic_toplevel_info_v1" if version >= 2 => {
                    let bind_ver = version.min(3);
                    state.toplevel_info_version = bind_ver;
                    state.toplevel_info = Some(
                        registry.bind::<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, _, _>(
                            name,
                            bind_ver,
                            qh,
                            (),
                        ),
                    );
                }
                "ext_workspace_manager_v1" => {
                    state.workspace_mgr = Some(
                        registry.bind::<ext_workspace_manager_v1::ExtWorkspaceManagerV1, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_layer_surface_v1::Event::Configure { serial, .. } = event {
            layer_surface.ack_configure(serial);
        }
    }
}

impl Dispatch<zcosmic_overlap_notify_v1::ZcosmicOverlapNotifyV1, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &zcosmic_overlap_notify_v1::ZcosmicOverlapNotifyV1,
        _: zcosmic_overlap_notify_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zcosmic_overlap_notification_v1::ZcosmicOverlapNotificationV1, u32>
    for CosmicWaylandState
{
    fn event(
        state: &mut Self,
        _: &zcosmic_overlap_notification_v1::ZcosmicOverlapNotificationV1,
        event: zcosmic_overlap_notification_v1::Event,
        &out_id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zcosmic_overlap_notification_v1::Event::LayerEnter {
                identifier,
                namespace,
                x,
                y,
                width,
                height,
                ..
            } => {
                state.overlapping_layers.insert(
                    (out_id, identifier),
                    OverlappingLayer {
                        namespace,
                        x,
                        y,
                        width,
                        height,
                    },
                );
            }
            zcosmic_overlap_notification_v1::Event::LayerLeave { identifier } => {
                state.overlapping_layers.remove(&(out_id, identifier));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for CosmicWaylandState {
    fn event(
        state: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Geometry { x, y, .. } = event
            && let Some(entry) = state.outputs.get_mut(&output.id().protocol_id())
        {
            entry.global_x = x;
            entry.global_y = y;
        }
    }
}

impl Dispatch<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, ()> for CosmicWaylandState {
    fn event(
        state: &mut Self,
        _: &ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            let stable_id = state.next_stable_id;
            state.next_stable_id += 1;

            state
                .foreign_to_stable
                .insert(toplevel.id().protocol_id(), stable_id);
            state.toplevels.insert(
                stable_id,
                TrackedToplevel {
                    stable_id,
                    cosmic_handle: None,
                    app_id: String::new(),
                    title: String::new(),
                    minimized: false,
                    activated: false,
                    fullscreen: false,
                    workspaces: HashSet::new(),
                    geometries: HashMap::new(),
                },
            );
            state.attach_cosmic_handle(&toplevel, qh);
        }
    }

    event_created_child!(
        CosmicWaylandState,
        ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1,
        [
            ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (
                ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
                ()
            ),
        ]
    );
}

impl Dispatch<ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ()>
    for CosmicWaylandState
{
    fn event(
        state: &mut Self,
        handle: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let fid = handle.id().protocol_id();
        match event {
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                if let Some(&sid) = state.foreign_to_stable.get(&fid)
                    && let Some(tl) = state.toplevels.get_mut(&sid)
                {
                    tl.app_id = app_id;
                }
            }
            ext_foreign_toplevel_handle_v1::Event::Title { title } => {
                if let Some(&sid) = state.foreign_to_stable.get(&fid)
                    && let Some(tl) = state.toplevels.get_mut(&sid)
                {
                    tl.title = title;
                }
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                if let Some(sid) = state.foreign_to_stable.remove(&fid)
                    && let Some(removed) = state.toplevels.remove(&sid)
                    && let Some(cosmic) = removed.cosmic_handle
                {
                    state.cosmic_to_stable.remove(&cosmic.id().protocol_id());
                    cosmic.destroy();
                }
                handle.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1,
        _: zcosmic_toplevel_info_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1, ()> for CosmicWaylandState {
    fn event(
        state: &mut Self,
        handle: &zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1,
        event: zcosmic_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(&sid) = state.cosmic_to_stable.get(&handle.id().protocol_id()) else {
            return;
        };
        let Some(tl) = state.toplevels.get_mut(&sid) else {
            return;
        };

        match event {
            zcosmic_toplevel_handle_v1::Event::Geometry {
                output,
                x,
                y,
                width,
                height,
            } => {
                tl.geometries.insert(
                    output.id().protocol_id(),
                    OutputGeom {
                        x,
                        y,
                        width,
                        height,
                    },
                );
            }
            zcosmic_toplevel_handle_v1::Event::OutputLeave { output } => {
                tl.geometries.remove(&output.id().protocol_id());
            }
            zcosmic_toplevel_handle_v1::Event::State { state: raw_bytes } => {
                let mut minimized = false;
                let mut activated = false;
                let mut fullscreen = false;
                for &chunk in raw_bytes.as_chunks::<4>().0 {
                    let val = u32::from_ne_bytes(chunk);
                    match val {
                        1 => minimized = true,
                        2 => activated = true,
                        3 => fullscreen = true,
                        _ => {}
                    }
                }
                tl.minimized = minimized;
                tl.activated = activated;
                tl.fullscreen = fullscreen;
            }
            zcosmic_toplevel_handle_v1::Event::ExtWorkspaceEnter { workspace } => {
                tl.workspaces.insert(workspace.id().protocol_id());
            }
            zcosmic_toplevel_handle_v1::Event::ExtWorkspaceLeave { workspace } => {
                tl.workspaces.remove(&workspace.id().protocol_id());
            }
            _ => {}
        }
    }
}

impl Dispatch<zcosmic_workspace_handle_v1::ZcosmicWorkspaceHandleV1, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &zcosmic_workspace_handle_v1::ZcosmicWorkspaceHandleV1,
        _: zcosmic_workspace_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ext_workspace_manager_v1::ExtWorkspaceManagerV1, ()> for CosmicWaylandState {
    fn event(
        state: &mut Self,
        _: &ext_workspace_manager_v1::ExtWorkspaceManagerV1,
        event: ext_workspace_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_workspace_manager_v1::Event::Workspace { workspace } = event {
            state
                .workspace_states
                .entry(workspace.id().protocol_id())
                .or_insert(false);
        }
    }

    event_created_child!(
        CosmicWaylandState,
        ext_workspace_manager_v1::ExtWorkspaceManagerV1,
        [
            ext_workspace_manager_v1::EVT_WORKSPACE_GROUP_OPCODE => (
                ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1,
                ()
            ),
            ext_workspace_manager_v1::EVT_WORKSPACE_OPCODE => (
                ext_workspace_handle_v1::ExtWorkspaceHandleV1,
                ()
            ),
        ]
    );
}

impl Dispatch<ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1, ()> for CosmicWaylandState {
    fn event(
        _: &mut Self,
        _: &ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1,
        event: ext_workspace_group_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_workspace_group_handle_v1::Event::Removed = event {}
    }
}

impl Dispatch<ext_workspace_handle_v1::ExtWorkspaceHandleV1, ()> for CosmicWaylandState {
    fn event(
        state: &mut Self,
        workspace: &ext_workspace_handle_v1::ExtWorkspaceHandleV1,
        event: ext_workspace_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = workspace.id().protocol_id();
        match event {
            ext_workspace_handle_v1::Event::State { state: ws_state } => {
                let is_active = ws_state
                    .into_result()
                    .map(|flags| flags.contains(ext_workspace_handle_v1::State::Active))
                    .unwrap_or(false);
                state.workspace_states.insert(id, is_active);
            }
            ext_workspace_handle_v1::Event::Removed => {
                state.workspace_states.remove(&id);
                workspace.destroy();
            }
            _ => {}
        }
    }
}
