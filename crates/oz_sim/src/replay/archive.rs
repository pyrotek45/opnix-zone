//! Stream an authoritative match to a replay file on a background writer.

use super::{EventAt, Frame};
use crate::{loot::Pickup, player::Health, state::{Phase, Rules}};
use bevy::prelude::*;
use bincode::Options;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{atomic::{AtomicU64, Ordering}, mpsc::{self, Receiver, SyncSender}},
    time::{SystemTime, UNIX_EPOCH},
};

const MAGIC: &[u8; 8] = b"OPNIXREC";
const LEGACY_FORMAT_VERSION: u16 = 4;
/// Format 5 without husk poses (still read).
const POSELESS_FORMAT_VERSION: u16 = 5;
pub const ARCHIVE_FORMAT_VERSION: u16 = 6;
const MAX_PACKET: usize = 4 * 1024 * 1024;
const QUEUE: usize = 256;
static FILE_NUMBER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Header {
    pub format: u16,
    pub rules: Rules,
    pub started_at: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct EnemyFrame {
    pub id: u32,
    pub kind: u16,
    pub position: Vec3,
    pub rotation: Quat,
    pub health: Health,
    pub attacks: u8,
    pub melee_progress: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PickupFrame {
    pub id: u32,
    pub position: Vec3,
    pub rotation: Quat,
    pub pickup: Pickup,
}

/// What a horde husk was doing and which limbs it had lost (`Enemy::pose`, `Enemy::limbs`),
/// one per entry of `SceneFrame::enemies`.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct EnemyLook {
    pub pose: u8,
    pub limbs: u8,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SceneFrame {
    pub frame: Frame,
    pub enemies: Vec<EnemyFrame>,
    pub pickups: Vec<PickupFrame>,
    /// Stored beside the scene (see `Packet::Posed`) so older replays still read.
    #[serde(skip)]
    pub looks: Vec<EnemyLook>,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Packet {
    Frame(Frame),
    Events(Vec<EventAt>),
    End(Phase),
    Scene(SceneFrame),
    /// A scene with each husk's pose and lost limbs (format 6 on).
    Posed(SceneFrame, Vec<EnemyLook>),
}

/// Optional full-match export from this authority.
#[derive(Resource)]
pub struct ArchiveCapture {
    directory: PathBuf,
    started: bool,
    writer: Option<SyncSender<Packet>>,
}

impl ArchiveCapture {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory, started: false, writer: None }
    }

    pub fn from_args() -> Option<Self> {
        std::env::args_os().skip_while(|argument| argument != "--record-directory").nth(1)
            .map(|directory| Self::new(directory.into()))
    }

    pub(super) fn begin(&mut self, rules: &Rules, time: f32) {
        if self.started {
            return;
        }
        self.started = true;
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        let directory = self.directory.clone();
        let header = Header { format: ARCHIVE_FORMAT_VERSION, rules: rules.clone(), started_at: time };
        match std::thread::Builder::new().name("opnix-replay-writer".into()).spawn(move || {
            if let Err(error) = write_archive(&directory, &header, rx) {
                warn!(%error, "Replay archive could not be saved");
            }
        }) {
            Ok(_) => self.writer = Some(tx),
            Err(error) => warn!(%error, "Replay archive writer could not start"),
        }
    }

    pub(super) fn writing(&self) -> bool {
        self.writer.is_some()
    }

    pub(super) fn send(&mut self, packet: Packet) {
        if let Some(writer) = &self.writer
            && let Err(error) = writer.try_send(packet)
        {
            warn!(%error, "Replay archive interrupted");
            self.writer = None;
        }
    }

    pub(super) fn end(&mut self, phase: Phase) {
        self.send(Packet::End(phase));
        self.writer = None;
    }

    pub(super) fn reset(&mut self, phase: Phase) {
        self.end(phase);
        self.started = false;
    }
}

pub(crate) fn close(capture: Option<ResMut<ArchiveCapture>>, state: Res<crate::state::MatchState>) {
    if let Some(mut capture) = capture {
        capture.reset(state.phase);
    }
}

fn serialization() -> impl Options {
    bincode::DefaultOptions::new().with_fixint_encoding().with_limit(MAX_PACKET as u64)
}

fn invalid(error: impl std::error::Error + Send + Sync + 'static) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

fn write_packet(file: &mut impl Write, packet: &impl Serialize) -> io::Result<()> {
    let bytes = serialization().serialize(packet).map_err(invalid)?;
    file.write_all(&(bytes.len() as u32).to_le_bytes())?;
    file.write_all(&bytes)
}

fn read_packet<T: DeserializeOwned>(file: &mut impl Read) -> io::Result<T> {
    let mut length = [0; 4];
    file.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length == 0 || length > MAX_PACKET {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid replay packet size"));
    }
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)?;
    serialization().deserialize(&bytes).map_err(invalid)
}

fn write_archive(directory: &Path, header: &Header, packets: Receiver<Packet>) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let number = FILE_NUMBER.fetch_add(1, Ordering::Relaxed);
    let written = directory.join(format!("match-{stamp}-{}-{number}.opnix-replay", std::process::id()));
    let temporary = written.with_extension("partial");
    let file = OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let mut file = BufWriter::new(file);
    let result = (|| {
        file.write_all(MAGIC)?;
        write_packet(&mut file, header)?;
        for packet in packets {
            write_packet(&mut file, &packet)?;
            if matches!(packet, Packet::End(_)) {
                file.flush()?;
                file.get_ref().sync_all()?;
                fs::rename(&temporary, &written)?;
                info!(path = %written.display(), "Saved replay archive");
                return Ok(());
            }
        }
        Err(io::Error::new(io::ErrorKind::UnexpectedEof, "replay ended before its final packet"))
    })();
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(temporary);
    }
    result
}

/// Reads one packet at a time with bounded memory.
pub struct ArchiveReader {
    pub header: Header,
    file: BufReader<File>,
    ended: bool,
}

impl ArchiveReader {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let mut file = BufReader::new(File::open(path)?);
        let mut magic = [0; MAGIC.len()];
        file.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid OPNIX replay signature"));
        }
        let header: Header = read_packet(&mut file)?;
        if !matches!(header.format, LEGACY_FORMAT_VERSION | POSELESS_FORMAT_VERSION | ARCHIVE_FORMAT_VERSION) || !header.started_at.is_finite() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported replay format"));
        }
        Ok(Self { header, file, ended: false })
    }

    pub fn next_packet(&mut self) -> io::Result<Option<Packet>> {
        if self.ended {
            return Ok(None);
        }
        let packet = read_packet(&mut self.file)?;
        if matches!(packet, Packet::End(_)) {
            let mut trailing = [0];
            if self.file.read(&mut trailing)? != 0 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "extra data after the replay's final packet"));
            }
            self.ended = true;
        }
        Ok(Some(packet))
    }
}

/// A disk-backed presentation timeline. The index holds timestamps and file
/// offsets, so seeking does not keep an entire match's state in memory.
pub struct ArchiveTimeline {
    reader: ArchiveReader,
    frames: Vec<(f32, u64)>,
    events: Vec<(f32, f32, u64)>,
    pub phase: Phase,
}

impl ArchiveTimeline {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let mut reader = ArchiveReader::open(path)?;
        let mut frames = Vec::new();
        let mut events = Vec::new();
        let mut latest_frame = reader.header.started_at;
        let mut latest_event = reader.header.started_at;
        let corrupt = || io::Error::new(io::ErrorKind::InvalidData, "invalid replay timeline");
        let phase = loop {
            let offset = reader.file.stream_position()?;
            match reader.next_packet()?.ok_or_else(corrupt)? {
                Packet::Frame(frame) | Packet::Scene(SceneFrame { frame, .. }) | Packet::Posed(SceneFrame { frame, .. }, _) => {
                    if !frame.time.is_finite() || frame.time < latest_frame {
                        return Err(corrupt());
                    }
                    frames.push((frame.time, offset));
                    latest_frame = frame.time;
                }
                Packet::Events(batch) => {
                    for event in &batch {
                        if !event.time.is_finite() || event.time < latest_event {
                            return Err(corrupt());
                        }
                        latest_event = event.time;
                    }
                    if let (Some(first), Some(last)) = (batch.first(), batch.last()) {
                        events.push((first.time, last.time, offset));
                    }
                }
                Packet::End(phase) => break phase,
            }
        };
        if frames.is_empty() {
            return Err(corrupt());
        }
        Ok(Self { reader, frames, events, phase })
    }

    pub fn header(&self) -> &Header {
        &self.reader.header
    }

    pub fn range(&self) -> (f32, f32) {
        (self.frames[0].0, self.frames.last().unwrap().0)
    }

    pub fn frame_index(&self, time: f32) -> usize {
        self.frames.partition_point(|(stamp, _)| *stamp <= time).saturating_sub(1)
    }

    /// Read an indexed frame. Reading the next index gives the interpolation endpoint.
    pub fn frame(&mut self, index: usize) -> io::Result<Option<SceneFrame>> {
        let Some(&(_, offset)) = self.frames.get(index) else { return Ok(None) };
        self.reader.file.seek(SeekFrom::Start(offset))?;
        match read_packet(&mut self.reader.file)? {
            Packet::Frame(frame) => Ok(Some(SceneFrame { frame, enemies: Vec::new(), pickups: Vec::new(), looks: Vec::new() })),
            Packet::Scene(scene) => Ok(Some(scene)),
            Packet::Posed(mut scene, looks) => {
                scene.looks = looks;
                Ok(Some(scene))
            }
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "replay frame changed after indexing")),
        }
    }

    pub fn events_between(&mut self, after: f32, through: f32) -> io::Result<Vec<EventAt>> {
        let mut result = Vec::new();
        let start = self.events.partition_point(|(_, last, _)| *last <= after);
        for &(first, _, offset) in &self.events[start..] {
            if first > through {
                break;
            }
            self.reader.file.seek(SeekFrom::Start(offset))?;
            match read_packet(&mut self.reader.file)? {
                Packet::Events(batch) => result.extend(batch.into_iter().filter(|event| event.time > after && event.time <= through)),
                _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "replay events changed after indexing")),
            }
        }
        Ok(result)
    }
}
