//! Files dropped onto the window on Linux, where the window system's part of it is patchy.
//!
//! * **Wayland**: `winit` knows nothing of drops there, so this listens for them itself, on the
//!   window's own connection. That works in every desktop and in the window Opnix Zone shares.
//! * **X11**: a drop that comes while a frame is being drawn is lost: the names of the files arrive
//!   after it, and look like files that still hang over the window. But as long as something is
//!   dragged, the pointer belongs to whoever drags it. So once it moves here again they were let go.
//!
//! Both end as the same messages other systems get.

use bevy::{
    prelude::*,
    window::{CursorMoved, FileDragAndDrop, PrimaryWindow, RawHandleWrapper},
};
use raw_window_handle::RawDisplayHandle;
use std::{
    ffi::OsStr,
    fs::File,
    io::Read,
    os::{fd::AsFd, unix::ffi::OsStrExt},
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, backend::Backend, event_created_child,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{DndAction, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};

/// How lists of files are handed over.
const FILES: &str = "text/uri-list";
/// The longest list taken, in bytes.
const LONGEST: u64 = 4 << 20;
/// How long the other program may take to hand it over.
const PATIENCE: Duration = Duration::from_secs(10);

pub fn install(app: &mut App) {
    app.init_resource::<Landing>().add_systems(PreUpdate, (listen, let_go));
}

/// The files in a `text/uri-list`. Whatever is not a file on this computer is left out.
fn files(list: &[u8]) -> Vec<PathBuf> {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    list.split(|b| matches!(b, b'\r' | b'\n' | 0))
        .filter_map(|line| {
            // (Between the slashes some name the computer.)
            let rest = line.strip_prefix(b"file://")?;
            let mut rest = &rest[rest.iter().position(|b| *b == b'/')?..];
            let mut path = Vec::new();
            while let Some((first, tail)) = rest.split_first() {
                rest = tail;
                match (first, tail) {
                    (b'%', [a, b, after @ ..]) if hex(*a).is_some() && hex(*b).is_some() => {
                        path.push(hex(*a)? << 4 | hex(*b)?);
                        rest = after;
                    }
                    _ => path.push(*first),
                }
            }
            Some(PathBuf::from(OsStr::from_bytes(&path)))
        })
        .filter(|path| path.exists())
        .collect()
}

/// Something dragged over the window.
struct Offer {
    offer: WlDataOffer,
    /// It holds files.
    files: bool,
    /// The two sides agreed on what is to happen with it.
    agreed: bool,
}

struct Dropped {
    offer: Offer,
    list: Receiver<Vec<PathBuf>>,
    since: Instant,
}

/// What came in since it was last looked at.
#[derive(Default)]
struct Wayland {
    manager: Option<WlDataDeviceManager>,
    seats: Vec<WlSeat>,
    devices: Vec<WlDataDevice>,
    offers: Vec<Offer>,
    /// The one over the window.
    over: Option<Offer>,
    dropped: Vec<Dropped>,
    news: Vec<News>,
}

enum News {
    Over,
    Away,
    Files(Vec<PathBuf>),
}

impl Wayland {
    /// A device for each seat, once both are known.
    fn pair(&mut self, queue: &QueueHandle<Self>) {
        if let Some(manager) = &self.manager {
            self.devices.extend(self.seats.drain(..).map(|seat| manager.get_data_device(&seat, queue, ())));
        }
    }

    fn clear(&mut self) {
        if let Some(over) = self.over.take() {
            over.offer.destroy();
            self.news.push(News::Away);
        }
    }

    fn land(&mut self) {
        let Some(over) = self.over.take() else { return };
        let (tell, list) = channel();
        if over.files
            && let Ok((from, to)) = std::io::pipe()
        {
            over.offer.receive(FILES.into(), to.as_fd());
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = File::from(std::os::fd::OwnedFd::from(from)).take(LONGEST).read_to_end(&mut bytes);
                let _ = tell.send(files(&bytes));
            });
            self.dropped.push(Dropped { offer: over, list, since: Instant::now() });
        } else {
            over.offer.destroy();
            self.news.push(News::Away);
        }
    }

    /// Takes the lists that have arrived, and tells those who gave them.
    fn collect(&mut self) {
        let news = &mut self.news;
        self.dropped.retain(|drop| {
            let files = match drop.list.try_recv() {
                Ok(files) => files,
                Err(TryRecvError::Empty) if drop.since.elapsed() < PATIENCE => return true,
                Err(_) => Vec::new(),
            };
            // (Saying so without an agreement would be a mistake that ends the connection.)
            if drop.offer.agreed && drop.offer.offer.version() >= 3 {
                drop.offer.offer.finish();
            }
            drop.offer.offer.destroy();
            news.push(if files.is_empty() { News::Away } else { News::Files(files) });
            false
        });
    }
}

impl Dispatch<WlRegistry, ()> for Wayland {
    fn event(state: &mut Self, registry: &WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, queue: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == WlSeat::interface().name {
                state.seats.push(registry.bind(name, version.min(5), queue, ()));
            } else if interface == WlDataDeviceManager::interface().name {
                state.manager = Some(registry.bind(name, version.min(3), queue, ()));
            }
            state.pair(queue);
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Wayland {
    fn event(state: &mut Self, _: &WlDataDevice, event: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_data_device::Event::DataOffer { id } => state.offers.push(Offer { offer: id, files: false, agreed: false }),
            wl_data_device::Event::Enter { serial, id: Some(id), .. } => {
                state.clear();
                let Some(at) = state.offers.iter().position(|o| o.offer == id) else { return };
                let over = state.offers.swap_remove(at);
                over.offer.accept(serial, over.files.then(|| FILES.into()));
                if over.offer.version() >= 3 {
                    let wish = if over.files { DndAction::Copy } else { DndAction::None };
                    over.offer.set_actions(wish, wish);
                }
                if over.files {
                    state.news.push(News::Over);
                }
                state.over = Some(over);
            }
            wl_data_device::Event::Leave => state.clear(),
            wl_data_device::Event::Drop => state.land(),
            // What is copied somewhere is announced here too, and of no interest.
            wl_data_device::Event::Selection { id } => state.offers.retain(|o| {
                let done = id.as_ref() == Some(&o.offer);
                if done {
                    o.offer.destroy();
                }
                !done
            }),
            _ => {}
        }
    }

    event_created_child!(Self, WlDataDevice, [wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ())]);
}

impl Dispatch<WlDataOffer, ()> for Wayland {
    fn event(state: &mut Self, offer: &WlDataOffer, event: wl_data_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let all = state.offers.iter_mut().chain(&mut state.over).chain(state.dropped.iter_mut().map(|d| &mut d.offer));
        let Some(it) = all.into_iter().find(|o| o.offer == *offer) else { return };
        match event {
            wl_data_offer::Event::Offer { mime_type } => it.files |= mime_type == FILES,
            wl_data_offer::Event::Action { dnd_action } => it.agreed = dnd_action.into_result().is_ok_and(|a| !a.is_empty()),
            _ => {}
        }
    }
}

wayland_client::delegate_noop!(Wayland: ignore WlSeat);
wayland_client::delegate_noop!(Wayland: ignore WlDataDeviceManager);

struct Ear {
    link: Connection,
    queue: EventQueue<Wayland>,
    state: Wayland,
    /// Keeps the window, and with it the connection, for as long as we use it. (Last, so it goes last.)
    _window: RawHandleWrapper,
}

impl Drop for Ear {
    fn drop(&mut self) {
        // The window may live on in another game: nobody listens here any more.
        self.state.devices.iter().filter(|d| d.version() >= 2).for_each(WlDataDevice::release);
        let _ = self.link.flush();
    }
}

#[derive(Resource, Default)]
enum Landing {
    #[default]
    Unknown,
    X11(X11),
    Wayland(Box<Mutex<Ear>>),
}

/// The files that hang over an X11 window, and whether they did a frame ago.
#[derive(Default)]
struct X11 {
    over: Vec<PathBuf>,
    settled: bool,
}

fn listen(mut landing: ResMut<Landing>, windows: Query<(Entity, &RawHandleWrapper), With<PrimaryWindow>>, mut files: MessageWriter<FileDragAndDrop>) {
    let Ok((window, handle)) = windows.single() else { return };
    if let Landing::Unknown = *landing {
        *landing = match handle.get_display_handle() {
            RawDisplayHandle::Wayland(display) => {
                // SAFETY: the display is open as long as the window is, and `Ear` keeps that.
                let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
                let link = Connection::from_backend(backend);
                let queue = link.new_event_queue();
                link.display().get_registry(&queue.handle(), ());
                Landing::Wayland(Box::new(Mutex::new(Ear { link, queue, state: Wayland::default(), _window: handle.clone() })))
            }
            _ => Landing::X11(X11::default()),
        };
    }
    let Landing::Wayland(ear) = &mut *landing else { return };
    let Ok(ear) = ear.get_mut() else { return };
    // (The window itself reads the connection; what is for us waits in our queue.)
    let _ = ear.queue.dispatch_pending(&mut ear.state);
    ear.state.collect();
    let _ = ear.link.flush();
    for news in ear.state.news.drain(..) {
        match news {
            News::Over => {
                files.write(FileDragAndDrop::HoveredFile { window, path_buf: PathBuf::new() });
            }
            News::Away => {
                files.write(FileDragAndDrop::HoveredFileCanceled { window });
            }
            News::Files(list) => {
                files.write_batch(list.into_iter().map(|path_buf| FileDragAndDrop::DroppedFile { window, path_buf }));
            }
        }
    }
}

fn let_go(mut landing: ResMut<Landing>, mut moves: MessageReader<CursorMoved>, mut files: ParamSet<(MessageReader<FileDragAndDrop>, MessageWriter<FileDragAndDrop>)>, windows: Query<Entity, With<PrimaryWindow>>) {
    let moved = moves.read().count() > 0;
    let Landing::X11(x11) = &mut *landing else { return };
    if x11.settled && moved && !x11.over.is_empty() && files.p0().is_empty() {
        x11.settled = false;
        let Ok(window) = windows.single() else { return };
        for path_buf in x11.over.drain(..) {
            files.p1().write(FileDragAndDrop::DroppedFile { window, path_buf });
        }
        files.p0().clear();
        return;
    }
    x11.settled = !x11.over.is_empty();
    for file in files.p0().read() {
        match file {
            FileDragAndDrop::HoveredFile { path_buf, .. } => x11.over.push(path_buf.clone()),
            _ => x11.over.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_files_is_read_however_it_is_written() {
        let dir = std::env::temp_dir().join(format!("sluice-land-{:x}", oz_net::random_u64()));
        std::fs::create_dir_all(&dir).unwrap();
        let odd = dir.join("a b #1 50% ü.txt");
        std::fs::write(&odd, "x").unwrap();
        let base = dir.to_str().unwrap();
        let list = format!("# a remark\r\nfile://{base}/a%20b%20%231%2050%25%20%C3%BC.txt\r\nhttps://example.org/x.png\r\nfile://localhost{base}\nfile://{base}/gone\r\n");
        assert_eq!(files(list.as_bytes()), [odd, dir.clone()]);
        assert!(files(b"").is_empty() && files(b"file://%").is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_let_go_during_a_frame_are_not_lost_on_x11() {
        let mut app = App::new();
        app.add_message::<FileDragAndDrop>().add_message::<CursorMoved>().insert_resource(Landing::X11(X11::default())).add_systems(PreUpdate, let_go);
        let window = app.world_mut().spawn(PrimaryWindow).id();
        let dropped = |app: &mut App| {
            app.update();
            app.world_mut().resource_mut::<Messages<FileDragAndDrop>>().drain().filter(|f| matches!(f, FileDragAndDrop::DroppedFile { .. })).count()
        };
        let moves = |app: &mut App| {
            app.world_mut().write_message(CursorMoved { window, position: Vec2::ZERO, delta: None });
        };
        let over = |app: &mut App| {
            app.world_mut().write_message(FileDragAndDrop::HoveredFile { window, path_buf: "a".into() });
        };
        moves(&mut app);
        over(&mut app);
        assert_eq!(dropped(&mut app), 0, "the pointer moved before they came");
        moves(&mut app);
        assert_eq!(dropped(&mut app), 1);
        moves(&mut app);
        assert_eq!(dropped(&mut app), 0, "only once");
        over(&mut app);
        dropped(&mut app);
        app.world_mut().write_message(FileDragAndDrop::HoveredFileCanceled { window });
        dropped(&mut app);
        moves(&mut app);
        assert_eq!(dropped(&mut app), 0, "they went away again");
    }
}
