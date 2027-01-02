//! A presentation-only, original soundscape for the same shared settlement.
//! The audio clock never advances jobs, changes inventories or enters saves.
mod synthesis;

use crate::{
    camera::{CameraInput, CameraRig},
    simulation::{Settlement, Task, Worker},
    world::Daylight,
};
use bevy::{
    audio::{
        AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable,
        PlaybackSettings, Sample, SampleRate, Source, SpatialAudioSink, SpatialListener,
        SpatialScale, Volume,
    },
    prelude::*,
    window::PrimaryWindow,
};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

const RATE: u32 = 24_000;
const LIMIT: usize = 8;
const VARIANTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cue {
    Surf,
    Wind,
    Bird,
    Gull,
    Hen,
    Sheep,
    Cow,
    Goat,
    Pig,
    Goose,
    Chop,
    Hammer,
    Splash,
}
impl Cue {
    const ALL: [Self; 13] = [
        Self::Surf,
        Self::Wind,
        Self::Bird,
        Self::Gull,
        Self::Hen,
        Self::Sheep,
        Self::Cow,
        Self::Goat,
        Self::Pig,
        Self::Goose,
        Self::Chop,
        Self::Hammer,
        Self::Splash,
    ];
    fn bed(self) -> bool {
        matches!(self, Self::Surf | Self::Wind)
    }
    fn range(self) -> f32 {
        match self {
            Self::Bird | Self::Gull => 46.,
            Self::Hen | Self::Pig => 17.,
            Self::Sheep | Self::Goat => 23.,
            Self::Cow | Self::Goose => 30.,
            Self::Chop | Self::Hammer => 29.,
            Self::Splash => 19.,
            _ => 0.,
        }
    }
    fn gain(self) -> f32 {
        match self {
            Self::Bird => 0.22,
            Self::Gull => 0.24,
            Self::Hen => 0.27,
            Self::Sheep | Self::Goat => 0.25,
            Self::Cow => 0.32,
            Self::Pig => 0.22,
            Self::Goose => 0.26,
            Self::Chop => 0.39,
            Self::Hammer => 0.29,
            Self::Splash => 0.25,
            _ => 0.,
        }
    }
    fn interval(self) -> (f64, f64) {
        match self {
            Self::Bird => (5., 13.),
            Self::Gull => (9., 23.),
            Self::Hen => (3.8, 9.),
            Self::Sheep | Self::Goat => (10., 26.),
            Self::Cow => (16., 38.),
            Self::Pig => (7., 18.),
            Self::Goose => (8., 20.),
            Self::Chop => (0.95, 1.50),
            Self::Hammer => (0.68, 1.06),
            Self::Splash => (1.05, 1.65),
            _ => (5., 10.),
        }
    }
}
#[derive(Asset, TypePath, Clone)]
struct Pcm(Arc<[f32]>);
struct PcmDecoder {
    data: Arc<[f32]>,
    index: usize,
}
impl Iterator for PcmDecoder {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        let sample = *self.data.get(self.index)?;
        self.index += 1;
        Some(sample)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.data.len() - self.index;
        (n, Some(n))
    }
}
impl Source for PcmDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(if self.index == self.data.len() {
            0
        } else {
            self.data.len()
        })
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            self.data.len() as f64 / RATE as f64,
        ))
    }
}
impl Decodable for Pcm {
    type Decoder = PcmDecoder;
    fn decoder(&self) -> Self::Decoder {
        PcmDecoder {
            data: self.0.clone(),
            index: 0,
        }
    }
}
#[derive(Clone)]
struct Clip {
    handle: Handle<Pcm>,
    seconds: f64,
}
#[derive(Resource)]
struct Library(Vec<Vec<Clip>>);
impl Library {
    fn get(&self, cue: Cue, variant: usize) -> &Clip {
        let list = &self.0[cue as usize];
        &list[variant % list.len()]
    }
}
#[derive(Resource)]
pub(crate) struct Soundscape {
    pub enabled: bool,
    next: BTreeMap<Key, Schedule>,
    last: f64,
}
impl Default for Soundscape {
    fn default() -> Self {
        Self {
            enabled: true,
            next: default(),
            last: 0.,
        }
    }
}
#[derive(Component)]
struct Listener;
#[derive(Component)]
struct Bed {
    cue: Cue,
    gain: f32,
}
#[derive(Component)]
struct Shot {
    key: Key,
    expires: f64,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    cue: Cue,
    id: u32,
}
#[derive(Clone, Copy)]
struct Emitter {
    key: Key,
    position: Vec2,
}
impl Emitter {
    fn new(cue: Cue, id: u32, position: Vec2) -> Self {
        Self {
            key: Key { cue, id },
            position,
        }
    }
    fn transform(self) -> Transform {
        Transform::from_xyz(
            self.position.x,
            crate::landscape::height(self.position) + 0.65,
            self.position.y,
        )
    }
}
#[derive(Clone, Copy)]
struct Schedule {
    due: f64,
    sequence: u32,
}

pub struct SoundscapePlugin;
impl Plugin for SoundscapePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Soundscape>()
            .add_audio_source::<Pcm>()
            .add_systems(Startup, setup)
            .add_systems(Update, update.after(CameraInput));
    }
}
fn setup(
    mut commands: Commands,
    mut assets: ResMut<Assets<Pcm>>,
    mut sound: ResMut<Soundscape>,
    options: Option<Res<crate::performance::RunOptions>>,
) {
    // Leave the renderer benchmark free of sound-generation and sound mixing work.
    if options.is_some_and(|o| o.benchmark.is_some()) {
        sound.enabled = false;
        return;
    }
    let library = Library(
        Cue::ALL
            .into_iter()
            .map(|cue| {
                (0..if cue.bed() { 1 } else { VARIANTS })
                    .map(|variant| {
                        let samples = synthesis::clip(cue, variant);
                        let seconds = samples.len() as f64 / RATE as f64;
                        Clip {
                            handle: assets.add(Pcm(samples.into())),
                            seconds,
                        }
                    })
                    .collect()
            })
            .collect(),
    );
    commands.spawn((
        Listener,
        SpatialListener::new(1.7),
        Transform::default(),
        Name::new("Soundscape observer"),
    ));
    for cue in [Cue::Surf, Cue::Wind] {
        commands.spawn((
            Bed { cue, gain: 0. },
            AudioPlayer(library.get(cue, 0).handle.clone()),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.)),
            Name::new(format!("Ambience {cue:?}")),
        ));
    }
    commands.insert_resource(library);
}
fn bed_gain(cue: Cue, listener: Vec2, winter: bool) -> f32 {
    let distance = (crate::landscape::shoreline(listener.x) - listener.y).max(0.);
    match cue {
        Cue::Surf => 0.52 / (1. + distance / 8.).powi(2),
        Cue::Wind => {
            if winter {
                0.33
            } else {
                0.21
            }
        }
        _ => 0.,
    }
}
fn audible_gain(emitter: Emitter, listener: Vec2, observer_gain: f32) -> f32 {
    let d = emitter.position.distance(listener);
    let r = emitter.key.cue.range();
    let fall = (1. - d / r).clamp(0., 1.);
    emitter.key.cue.gain() * fall * fall * observer_gain
}
fn daytime(hour: f32) -> bool {
    (5.5..20.5).contains(&hour)
}
fn collect_emitters<'a>(
    s: &Settlement,
    workers: impl Iterator<Item = &'a Worker>,
    hour: f32,
) -> Vec<Emitter> {
    let mut list = Vec::new();
    if daytime(hour) {
        for (i, p) in [Vec2::new(-24., 6.5), Vec2::new(2., 9.), Vec2::new(26., 7.3)]
            .into_iter()
            .enumerate()
        {
            list.push(Emitter::new(Cue::Gull, i as u32, p));
        }
        // Scenic calls among the actual woods/meadows, not invisible villagers.
        for (i, p) in [
            Vec2::new(-11., -12.),
            Vec2::new(9., -13.),
            Vec2::new(33., -15.),
            Vec2::new(-24., -35.),
            Vec2::new(12., -96.),
            Vec2::new(12., -218.),
            Vec2::new(-32., -287.),
        ]
        .into_iter()
        .enumerate()
        {
            list.push(Emitter::new(Cue::Bird, i as u32, p));
        }
    }
    for (i, sheep) in s.flock.sheep.iter().enumerate() {
        list.push(Emitter::new(Cue::Sheep, i as u32, sheep.position));
    }
    if let Some(hens) = &s.poultry {
        for i in 0..crate::poultry::HENS {
            list.push(Emitter::new(Cue::Hen, i as u32, hens.hen_pose(i).position));
        }
    }
    if let Some(cows) = &s.dairy {
        for i in 0..crate::dairy::COWS {
            list.push(Emitter::new(Cue::Cow, i as u32, cows.cow(i).position));
        }
    }
    for slot in 0..crate::expansion::SITES.len() {
        let id = (slot as u32 + 1) * 16;
        if let Some(p) = s.expansion.local_pasture(slot)
            && let Some(flock) = &p.flock
        {
            for (i, sheep) in flock.sheep.iter().enumerate() {
                list.push(Emitter::new(
                    Cue::Sheep,
                    id + i as u32,
                    p.map(sheep.position),
                ));
            }
        }
        if let Some(p) = s.expansion.local_hens(slot)
            && let Some(flock) = &p.flock
        {
            for i in 0..crate::poultry::HENS {
                list.push(Emitter::new(
                    Cue::Hen,
                    id + i as u32,
                    p.map(flock.hen_pose(i).position),
                ));
            }
        }
        if let Some(p) = s.expansion.local_herd(slot).and_then(|h| h.cow()) {
            list.push(Emitter::new(Cue::Cow, id, p.position));
        }
        if let Some(p) = s.expansion.local_pig(slot).and_then(|h| h.pig()) {
            list.push(Emitter::new(Cue::Pig, id, p.position));
        }
        if let Some(p) = s.expansion.local_goat(slot).and_then(|h| h.goat()) {
            list.push(Emitter::new(Cue::Goat, id, p.position));
        }
        for bird in 0..2 {
            if let Some(p) = s.expansion.local_geese(slot).and_then(|h| h.goose(bird)) {
                list.push(Emitter::new(Cue::Goose, id + bird as u32, p.position));
            }
        }
    }
    for w in workers {
        let cue = if s.expansion.smithy_striking(w.id) {
            Some(Cue::Hammer)
        } else if matches!(w.task, Task::Felling | Task::Assembling | Task::Installing) {
            Some(Cue::Chop)
        } else if crate::fishing_boat::rowing(w.task) {
            Some(Cue::Splash)
        } else {
            None
        };
        if let Some(cue) = cue {
            let at = s
                .expansion
                .smithy_pose(w.id)
                .map_or(w.position, |p| p.position);
            list.push(Emitter::new(cue, w.id, at));
        }
    }
    for id in s.additional_residents() {
        let cue = if s.expansion.smithy_striking(id) {
            Some(Cue::Hammer)
        } else if s.expansion.forestry_felling(id) {
            Some(Cue::Chop)
        } else if s.expansion.skiff_rowing(id) {
            Some(Cue::Splash)
        } else {
            None
        };
        if let Some(cue) = cue
            && let Some(p) = crate::settlers::pose(s, id)
        {
            list.push(Emitter::new(cue, id, p.position));
        }
    }
    list
}
fn jitter(key: Key, sequence: u32) -> f64 {
    crate::world::noise(
        key.id
            .wrapping_mul(917)
            .wrapping_add((key.cue as u32 + 1) * 3187)
            .wrapping_add(sequence.wrapping_mul(367)),
    ) as f64
}
fn schedule_after(key: Key, sequence: u32, now: f64) -> f64 {
    let (a, b) = key.cue.interval();
    now + a + (b - a) * jitter(key, sequence)
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    mut sound: ResMut<Soundscape>,
    library: Option<Res<Library>>,
    rig: Res<CameraRig>,
    s: Res<Settlement>,
    day: Res<Daylight>,
    session: Res<crate::session::Session>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time<Real>>,
    workers: Query<&Worker>,
    mut listeners: Query<&mut Transform, (With<Listener>, Without<Shot>)>,
    mut beds: Query<(&mut Bed, Option<&mut AudioSink>)>,
    mut shots: Query<
        (Entity, &Shot, &mut Transform, Option<&mut SpatialAudioSink>),
        (With<Shot>, Without<Listener>),
    >,
) {
    let Some(library) = library else {
        return;
    };
    if windows.single().is_ok_and(|w| w.focused)
        && !session.blocks_input()
        && keys.just_pressed(KeyCode::F12)
    {
        sound.enabled = !sound.enabled;
    }
    let now = time.elapsed_secs_f64();
    let dt = (now - sound.last).clamp(0., 0.4) as f32;
    sound.last = now;
    let (listener, rotation, observer_gain) = rig.sound_listener();
    for mut tr in &mut listeners {
        *tr = Transform::from_xyz(
            listener.x,
            crate::landscape::height(listener) + 1.55,
            listener.y,
        )
        .with_rotation(rotation);
    }
    let focused = windows.single().is_ok_and(|w| w.focused);
    let active = sound.enabled && focused && !session.paused;
    // Keep gentle environmental air while using the pause menu; real work/animals
    // are silent while the simulation is stopped. Mute is immediate.
    for (mut bed, sink) in &mut beds {
        let target = if sound.enabled && focused {
            bed_gain(
                bed.cue,
                listener,
                s.calendar.season() == crate::calendar::Season::Winter,
            ) * if session.paused { 0.28 } else { 1. }
        } else {
            0.
        };
        bed.gain = if !sound.enabled || !focused {
            0.
        } else {
            bed.gain + (target - bed.gain) * (1. - (-dt * 3.).exp())
        };
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(bed.gain));
        }
    }
    if !active {
        sound.next.clear();
        for (e, _, _, sink) in &mut shots {
            if let Some(mut sink) = sink {
                sink.set_volume(Volume::Linear(0.));
            }
            commands.entity(e).despawn();
        }
        return;
    }
    let emitters = collect_emitters(&s, workers.iter(), day.hour);
    let mut live = 0;
    for (entity, shot, mut tr, sink) in &mut shots {
        let emitter = emitters.iter().find(|e| e.key == shot.key).copied();
        if now >= shot.expires || emitter.is_none() {
            if let Some(mut sink) = sink {
                sink.set_volume(Volume::Linear(0.));
            }
            commands.entity(entity).despawn();
            continue;
        }
        let emitter = emitter.unwrap();
        *tr = emitter.transform();
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(audible_gain(
                emitter,
                listener,
                observer_gain,
            )));
        }
        live += 1;
    }
    sound
        .next
        .retain(|key, _| emitters.iter().any(|e| e.key == *key));
    // Schedule by actual visible emitter identity, independent of simulation speed.
    // A source that first becomes audible gets a staggered start, never a backlog.
    let mut due = Vec::new();
    for e in emitters {
        let gain = audible_gain(e, listener, observer_gain);
        if gain < 0.014 {
            sound.next.remove(&e.key);
            continue;
        }
        let entry = sound.next.entry(e.key).or_insert_with(|| Schedule {
            due: now
                + 0.30
                + jitter(e.key, 0)
                    * if matches!(e.key.cue, Cue::Chop | Cue::Hammer | Cue::Splash) {
                        0.85
                    } else {
                        5.8
                    },
            sequence: 0,
        });
        if now >= entry.due {
            entry.sequence = entry.sequence.wrapping_add(1);
            entry.due = schedule_after(e.key, entry.sequence, now);
            due.push((e, gain, entry.sequence));
        }
    }
    due.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.key.cmp(&b.0.key)));
    for (e, gain, sequence) in due.into_iter().take(LIMIT.saturating_sub(live)) {
        let clip = library.get(e.key.cue, sequence as usize + e.key.id as usize);
        commands.spawn((
            Shot {
                key: e.key,
                expires: now + clip.seconds + 0.35,
            },
            e.transform(),
            AudioPlayer(clip.handle.clone()),
            PlaybackSettings::ONCE
                .with_spatial(true)
                .with_spatial_scale(SpatialScale::new(0.12))
                .with_volume(Volume::Linear(gain)),
            Name::new(format!("Sound {:?} {}", e.key.cue, e.key.id)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_clips_have_bounded_samples_and_smooth_bed_seams() {
        for cue in Cue::ALL {
            let samples = synthesis::clip(cue, 0);
            if let Ok(dir) = std::env::var("SOUNDS_EXPORT") {
                use std::io::Write;
                let path = std::path::Path::new(&dir).join(format!("{cue:?}.wav"));
                let mut file = std::fs::File::create(path).unwrap();
                let n = (samples.len() * 2) as u32;
                file.write_all(b"RIFF").unwrap();
                file.write_all(&(36 + n).to_le_bytes()).unwrap();
                file.write_all(b"WAVEfmt ").unwrap();
                file.write_all(&16u32.to_le_bytes()).unwrap();
                file.write_all(&1u16.to_le_bytes()).unwrap();
                file.write_all(&1u16.to_le_bytes()).unwrap();
                file.write_all(&RATE.to_le_bytes()).unwrap();
                file.write_all(&(RATE * 2).to_le_bytes()).unwrap();
                file.write_all(&2u16.to_le_bytes()).unwrap();
                file.write_all(&16u16.to_le_bytes()).unwrap();
                file.write_all(b"data").unwrap();
                file.write_all(&n.to_le_bytes()).unwrap();
                for &pcm in &samples {
                    file.write_all(&((pcm * 32767.) as i16).to_le_bytes())
                        .unwrap();
                }
            }

            let peak = samples.iter().map(|v| v.abs()).fold(0., f32::max);
            let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
            assert!(samples.iter().all(|v| v.is_finite()));
            assert!((0.02..0.95).contains(&peak), "{cue:?}: {peak}");
            assert!(rms > 0.004, "{cue:?}: {rms}");
            if cue.bed() {
                assert!(
                    (samples[0] - samples[samples.len() - 1]).abs() < 0.13,
                    "{cue:?}"
                );
            } else {
                assert!(samples[0].abs() < 0.001 && samples.last().unwrap().abs() < 0.001);
            }
        }
    }
    #[test]
    fn coast_fades_inland_and_local_emitters_are_not_global() {
        let shore = Vec2::new(0., crate::landscape::shoreline(0.));
        assert!(bed_gain(Cue::Surf, shore, false) > 0.5);
        assert!(bed_gain(Cue::Surf, Vec2::new(11., -220.), false) < 0.001);
        let source = Emitter::new(Cue::Hen, 0, Vec2::ZERO);
        assert!(audible_gain(source, Vec2::ZERO, 1.) > 0.2);
        assert_eq!(audible_gain(source, Vec2::new(100., -100.), 1.), 0.);
        let s = Settlement::playable();
        let day = collect_emitters(&s, std::iter::empty(), 10.);
        let night = collect_emitters(&s, std::iter::empty(), 1.);
        assert!(day.iter().any(|e| e.key.cue == Cue::Gull));
        assert!(
            !night
                .iter()
                .any(|e| matches!(e.key.cue, Cue::Gull | Cue::Bird))
        );
        assert_eq!(
            night.iter().filter(|e| e.key.cue == Cue::Sheep).count(),
            s.flock.sheep.len()
        );
        assert!(!day.iter().any(|e| matches!(
            e.key.cue,
            Cue::Pig | Cue::Goat | Cue::Goose | Cue::Chop | Cue::Hammer
        )));
        let before = serde_json::to_value(&s).unwrap();
        let _ = collect_emitters(&s, std::iter::empty(), 15.);
        assert_eq!(before, serde_json::to_value(&s).unwrap());
    }
    #[test]
    fn actual_scene_beds_and_bounded_cues_follow_pause_mute_and_camera_without_touching_world() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::audio::AudioPlugin::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .init_resource::<CameraRig>()
        .init_resource::<Daylight>()
        .init_resource::<crate::session::Session>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Settlement::playable())
        .add_plugins(SoundscapePlugin);
        app.world_mut().spawn((
            Window {
                focused: true,
                ..default()
            },
            PrimaryWindow,
        ));
        let mut worker = Worker::default();
        worker.task = Task::Felling;
        worker.position = Vec2::new(1., 1.);
        app.world_mut().spawn(worker);
        app.update();
        let initial = serde_json::to_value(app.world().resource::<Settlement>()).unwrap();
        let mut emitted = false;
        for _ in 0..200 {
            app.update();
            let world = app.world_mut();
            let shots = world.query::<&Shot>().iter(world).collect::<Vec<_>>();
            assert!(shots.len() <= LIMIT);
            emitted |= shots.iter().any(|shot| shot.key.cue == Cue::Chop);
        }
        assert!(
            emitted,
            "actual working resident should produce a local cue"
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<Bed>>()
                .iter(app.world())
                .count(),
            2
        );
        // Keep exactly one listener and two beds across the real camera mode switch.
        app.world_mut().resource_mut::<CameraRig>().toggle();
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<Listener>>()
                .iter(app.world())
                .count(),
            1
        );
        app.world_mut()
            .resource_mut::<crate::session::Session>()
            .paused = true;
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<Shot>>()
                .iter(app.world())
                .count(),
            0
        );
        app.world_mut()
            .resource_mut::<crate::session::Session>()
            .paused = false;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::F12);
        app.update();
        assert!(!app.world().resource::<Soundscape>().enabled);
        assert!(
            app.world_mut()
                .query::<&Bed>()
                .iter(app.world())
                .all(|b| b.gain == 0.)
        );
        assert_eq!(
            serde_json::to_value(app.world().resource::<Settlement>()).unwrap(),
            initial
        );
    }
    #[test]
    fn original_audio_pcm_decoder_is_finite_and_repeatable() {
        let pcm = Pcm(synthesis::clip(Cue::Chop, 1).into());
        let mut a = pcm.decoder();
        let b = pcm.decoder();
        assert_eq!(a.channels().get(), 1);
        assert_eq!(a.sample_rate().get(), RATE);
        let count = a.size_hint().0;
        assert_eq!(a.by_ref().collect::<Vec<_>>(), b.collect::<Vec<_>>());
        assert_eq!(a.current_span_len(), Some(0));
        assert_eq!(count, (RATE as f32 * 0.48).round() as usize);
    }
}
