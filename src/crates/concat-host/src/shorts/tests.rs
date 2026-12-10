// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

use std::num::NonZeroU32;
use std::sync::Arc;

use concat_doc::commands::{Command, HAIR, KeyProperty, run};
use concat_doc::model::{Background, Crop, Ease, Item, ItemId, Media, MediaKind, Model, Size};
use concat_doc::{
    Budget, Document, Entry as Step, History, Origin, TICKS_PER_SECOND, Tick, TickDur, TickLen,
    TypedId,
};

use super::*;

const LAND: Fit = Fit {
    source: (1920.0, 1080.0),
    frame: (1080.0, 1920.0),
};

fn close(a: f64, b: f64, within: f64) -> bool {
    (a - b).abs() <= within
}

// ----- a small project ------------------------------------------------------

type Hist = History<Model, Command, ()>;

fn secs(s: f64) -> Tick {
    Tick::new((s * TICKS_PER_SECOND as f64).round() as i64)
}

fn dur(s: f64) -> TickDur {
    TickDur::new((s * TICKS_PER_SECOND as f64).round() as i64)
}

fn len(s: f64) -> TickLen {
    TickLen::new((s * TICKS_PER_SECOND as f64).round() as i64).unwrap()
}

fn exec(h: &mut Hist, command: Command) -> concat_doc::commands::Applied {
    let before = h.current().clone();
    let outcome = run(&before, &command, Origin(0)).unwrap_or_else(|e| panic!("refused: {e}"));
    if let Some(commit) = outcome.commit {
        h.record(commit, Step::new(vec![command], (), ())).unwrap();
    }
    outcome.applied
}

fn m(h: &Hist) -> &Model {
    h.current().tables()
}

fn created<I: TypedId>(applied: &concat_doc::commands::Applied) -> I {
    applied.created.unwrap().typed().unwrap()
}

fn file(path: &str, kind: MediaKind, size: Option<(u32, u32)>) -> Media {
    Media {
        path: path.to_owned(),
        name: path.to_owned(),
        kind,
        length: Some(len(60.0)),
        size: size.and_then(|(w, h)| Size::new(w, h)),
        has_sound: true,
        ..Media::default()
    }
}

/// A 1080x1920 timeline.
fn portrait() -> Hist {
    let mut h = History::new(Document::new(), Budget::default());
    exec(&mut h, Command::AddTimeline);
    let sequence = m(&h).view.showing.unwrap();
    let mut frame = m(&h).sequences.get(sequence).unwrap().frame.clone();
    frame.width = NonZeroU32::new(1080).unwrap();
    frame.height = NonZeroU32::new(1920).unwrap();
    exec(&mut h, Command::SetTimelineVideo { sequence, frame });
    h.clear();
    h
}

fn add(h: &mut Hist, media: Media, start: f64) -> ItemId {
    let media = created(&exec(h, Command::AddMedia { media }));
    created(&exec(
        h,
        Command::AddClipAtFirstFree {
            media,
            start: secs(start),
        },
    ))
}

fn gameplay(h: &mut Hist, start: f64) -> ItemId {
    add(
        h,
        file("game.mp4", MediaKind::Video, Some((1920, 1080))),
        start,
    )
}

fn clip(h: &Hist, id: ItemId) -> Item {
    Item::clone(m(h).items.get(id).unwrap())
}

fn apply(h: &mut Hist, command: Command) {
    exec(h, command);
}

/// The window a clip shows at a timeline time.
fn window_at(h: &Hist, id: ItemId, time: f64) -> Window {
    let c = clip(h, id);
    let at = c.offset + (secs(time) - c.start);
    match read(m(h), id, at).unwrap() {
        Read::Crop(window) => window,
        other => panic!("not cropped at {time}: {other:?}"),
    }
}

// ----- milestone 1: the window maths ----------------------------------------

#[test]
fn cover_of_landscape_in_portrait() {
    // 1920x1080 fits 1080 wide and 607.5, made 608, tall; it covers once
    // 608 is a little past 1920.
    assert!(close(
        LAND.cover(),
        (1920.0 + 2.0 * EDGE_MARGIN) / 608.0,
        1e-9
    ));
    assert!(LAND.cover() * 608.0 > 1920.0);
}

#[test]
fn default_window_is_centred() {
    let p = LAND.placement(Window::default());
    assert!(close(p.scale, LAND.cover(), 1e-12));
    assert!(close(p.offset_x, 0.0, 1e-9));
    assert!(close(p.offset_y, 0.0, 1e-9));
}

#[test]
fn window_clamped_at_edges() {
    let left = LAND.placement(Window {
        x: 0.0,
        ..Window::default()
    });
    let right = LAND.placement(Window {
        x: 1.0,
        ..Window::default()
    });
    let shown = 1080.0 * LAND.cover();
    let room = (shown - 1080.0) / 2.0 / 1080.0;
    assert!(
        left.offset_x > 0.0,
        "the picture moves right to show its left"
    );
    assert!(close(left.offset_x, room, 1e-3));
    assert!(close(right.offset_x, -left.offset_x, 1e-9));
    // Further than the edge is the edge.
    let past = LAND.placement(Window {
        x: -3.0,
        ..Window::default()
    });
    assert_eq!(past.offset_x, left.offset_x);
    assert!(close(left.offset_y, 0.0, 1e-9));
}

#[test]
fn zoom_clamped() {
    let deep = LAND.placement(Window {
        zoom: 100.0,
        ..Window::default()
    });
    // The deepest is short of the document's 8: past it, reaching an edge
    // would need an offset beyond the document's 3 frames.
    assert!(close(deep.scale, LAND.most_scale(), 1e-9));
    assert!(LAND.most_scale() < 8.0 && LAND.most_scale() > 6.5, "{}", LAND.most_scale());
    let shallow = LAND.placement(Window {
        zoom: 0.2,
        ..Window::default()
    });
    assert!(close(shallow.scale, LAND.cover(), 1e-12));
    assert!(close(LAND.max_zoom(), LAND.most_scale() / LAND.cover(), 1e-12));
}

#[test]
fn round_trip() {
    for x in [0.2, 0.5, 0.8] {
        for y in [0.2, 0.5, 0.8] {
            for zoom in [1.0, 1.7] {
                let p = LAND.placement(Window { x, y, zoom });
                let w = LAND.window_of(p.scale, p.offset_x, p.offset_y).unwrap();
                // Held inside the picture: what is shown is what is read.
                let again = LAND.placement(w);
                assert!(close(again.offset_x, p.offset_x, 1e-9), "{x} {y} {zoom}");
                assert!(close(again.offset_y, p.offset_y, 1e-9), "{x} {y} {zoom}");
                assert!(close(w.zoom, zoom, 1e-9));
                // Across, deep enough that nothing is held: exactly as
                // asked. Down, a landscape picture has room only near the
                // middle.
                if zoom > 1.5 {
                    assert!(close(w.x, x, 1e-9), "{x} {y} {zoom}");
                }
                if y == 0.5 {
                    assert!(close(w.y, y, 1e-9), "{x} {y} {zoom}");
                }
            }
        }
    }
}

#[test]
fn tall_source_has_no_room() {
    let tall = Fit {
        source: (1080.0, 1920.0),
        frame: (1080.0, 1920.0),
    };
    assert!(close(tall.cover(), 1.0, 1e-3));
    let p = tall.placement(Window {
        x: 0.9,
        ..Window::default()
    });
    assert!(close(p.offset_x, 0.0, 1e-4));
    assert!(p.scale.is_finite() && p.offset_x.is_finite() && p.offset_y.is_finite());
    assert!(tall.max_zoom() >= 1.0);
    let read = tall.window_of(p.scale, p.offset_x, p.offset_y).unwrap();
    assert!(read.x.is_finite() && read.y.is_finite());
}

#[test]
fn not_covering_reads_none() {
    assert_eq!(LAND.window_of(1.0, 0.0, 0.0), None);
    assert_eq!(LAND.window_of(f64::NAN, 0.0, 0.0), None);
    // Covering, but pushed past an edge.
    assert_eq!(LAND.window_of(LAND.cover(), 1.5, 0.0), None);
}

#[test]
fn fit_of_respects_crop() {
    let mut h = portrait();
    let id = gameplay(&mut h, 0.0);
    let command = Command::UpdateClip {
        item: id,
        patch: ItemPatch {
            crop: Some(Some(Crop {
                left: 0.25,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            })),
            ..ItemPatch::default()
        },
    };
    apply(&mut h, command);
    let fit = fit_of(m(&h), id).unwrap();
    assert_eq!(fit.source, (1440.0, 1080.0));
    assert_eq!(fit.frame, (1080.0, 1920.0));
}

#[test]
fn agrees_with_renderer() {
    use concat_render::plan::{Geometry, PlannedLayer, detached_clip};
    let frame = Arc::new(concat_core::frame::Frame::black(16, 16));
    for fit in [
        LAND,
        Fit {
            source: (1280.0, 720.0),
            frame: (1080.0, 1920.0),
        },
        Fit {
            source: (2560.0, 1080.0),
            frame: (720.0, 1280.0),
        },
    ] {
        for window in [
            Window::default(),
            Window {
                x: 0.0,
                y: 0.0,
                zoom: 1.0,
            },
            Window {
                x: 1.0,
                y: 1.0,
                zoom: 1.0,
            },
            Window {
                x: 1.0,
                y: 0.0,
                zoom: fit.max_zoom(),
            },
            Window {
                x: 0.0,
                y: 1.0,
                zoom: 1.37,
            },
        ] {
            let p = fit.placement(window);
            let mut layer = PlannedLayer::picture(detached_clip(), Arc::clone(&frame));
            layer.transform.scale = p.scale;
            layer.transform.offset_x = p.offset_x;
            layer.transform.offset_y = p.offset_y;
            let (fw, fh) = (fit.frame.0 as u32, fit.frame.1 as u32);
            let g = Geometry::of(&layer, fit.source.0 as u32, fit.source.1 as u32, fw, fh);
            let half = (
                g.fitted.0 as f32 * g.scale.0 / 2.0,
                g.fitted.1 as f32 * g.scale.1 / 2.0,
            );
            let (left, right) = (g.centre.0 - half.0, g.centre.0 + half.0);
            let (top, bottom) = (g.centre.1 - half.1, g.centre.1 + half.1);
            assert!(
                left <= 0.0 && top <= 0.0 && right >= fw as f32 && bottom >= fh as f32,
                "{fit:?} {window:?}: drawn {left} {top} {right} {bottom}"
            );
        }
    }
}

// ----- milestone 2: layouts --------------------------------------------------

/// Two gameplay clips, a title, a sound, and a video of no known size.
fn mixed() -> (Hist, [ItemId; 5]) {
    let mut h = portrait();
    let a = gameplay(&mut h, 0.0);
    let b = gameplay(&mut h, 10.0);
    let title = created(&exec(
        &mut h,
        Command::AddTextClip {
            start: Tick::ZERO,
            len: Some(len(2.0)),
            lane: None,
            above: true,
            offset_y: None,
            title: None,
        },
    ));
    let sound = add(&mut h, file("voice.wav", MediaKind::Audio, None), 0.0);
    let sizeless = add(&mut h, file("odd.mp4", MediaKind::Video, None), 30.0);
    (h, [a, b, title, sound, sizeless])
}

#[test]
fn crop_on_many_is_one_batch() {
    let (mut h, [a, b, ..]) = mixed();
    let before = (clip(&h, a), clip(&h, b));
    let applied = layout(m(&h), &[a, b], &Layout::Crop(Window::default()));
    assert!(applied.skipped.is_empty());
    apply(&mut h, applied.command);
    let cover = fit_of(m(&h), a).unwrap().cover();
    assert!(close(clip(&h, a).picture.scale.value, cover, 1e-9));
    assert!(close(clip(&h, b).picture.scale.value, cover, 1e-9));
    h.undo().unwrap();
    assert_eq!((clip(&h, a), clip(&h, b)), before);
}

#[test]
fn skips_non_pictures() {
    let (mut h, [a, b, title, sound, sizeless]) = mixed();
    let applied = layout(
        m(&h),
        &[a, title, sound, sizeless, b],
        &Layout::Crop(Window::default()),
    );
    assert_eq!(
        applied.skipped,
        vec![
            (title, Skip::NotPicture),
            (sound, Skip::NotPicture),
            (sizeless, Skip::NoSize)
        ]
    );
    apply(&mut h, applied.command);
    assert!(matches!(read(m(&h), a, Tick::ZERO), Ok(Read::Crop(_))));
    assert!(matches!(
        read(m(&h), b, clip(&h, b).offset),
        Ok(Read::Crop(_))
    ));
    // A size is not needed to fit and blur.
    let blur = layout(
        m(&h),
        &[sizeless],
        &Layout::FitBlur {
            blur: 0.6,
            zoom: 1.0,
            shift_y: 0.0,
        },
    );
    assert!(blur.skipped.is_empty() && !blur.is_empty());
    // Nothing that takes it: nothing to do.
    assert!(layout(m(&h), &[title], &Layout::Off).is_empty());
}

#[test]
fn crop_resets_stretch_and_rotation() {
    let mut h = portrait();
    let id = gameplay(&mut h, 0.0);
    let command = Command::SetClipTransform {
        item: id,
        offset_x: None,
        offset_y: None,
        rotation: Some(10.0),
        scale: None,
        stretch_x: Some(1.3),
        stretch_y: None,
    };
    apply(&mut h, command);
    let command = Command::SetClipKey {
        item: id,
        property: KeyProperty::OffsetX,
        at: secs(1.0),
        value: 0.3,
        ease: Ease::LINEAR,
    };
    apply(&mut h, command);
    let command = layout(m(&h), &[id], &Layout::Crop(Window::default())).command;
    apply(&mut h, command);
    let c = clip(&h, id);
    assert_eq!(c.picture.stretch_x.value, 1.0);
    assert_eq!(c.picture.rotation.value, 0.0);
    assert!(c.picture.offset_x.keys.is_empty());
    assert!(matches!(read(m(&h), id, secs(1.0)), Ok(Read::Crop(_))));
}

#[test]
fn fit_blur_sets_background() {
    let mut h = portrait();
    let id = gameplay(&mut h, 0.0);
    let command = layout(
        m(&h),
        &[id],
        &Layout::FitBlur {
            blur: 0.6,
            zoom: 1.0,
            shift_y: -0.1,
        },
    )
    .command;
    apply(&mut h, command);
    assert_eq!(
        clip(&h, id).picture.background,
        Some(Background::Blur { amount: 0.6 })
    );
    match read(m(&h), id, Tick::ZERO).unwrap() {
        Read::FitBlur {
            blur,
            zoom,
            shift_y,
        } => {
            assert!(close(blur, 0.6, 1e-9) && close(zoom, 1.0, 1e-9) && close(shift_y, -0.1, 1e-9));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn off_restores_first_placement() {
    let mut h = portrait();
    let id = gameplay(&mut h, 0.0);
    assert_eq!(read(m(&h), id, Tick::ZERO), Ok(Read::Off));
    let command = layout(m(&h), &[id], &Layout::Crop(Window::default())).command;
    apply(&mut h, command);
    let command = layout(m(&h), &[id], &Layout::Off).command;
    apply(&mut h, command);
    assert_eq!(read(m(&h), id, Tick::ZERO), Ok(Read::Off));
}

#[test]
fn hand_placed_reads_custom() {
    let mut h = portrait();
    let id = gameplay(&mut h, 0.0);
    let command = Command::SetClipTransform {
        item: id,
        offset_x: Some(0.2),
        offset_y: None,
        rotation: None,
        scale: Some(0.5),
        stretch_x: None,
        stretch_y: None,
    };
    apply(&mut h, command);
    assert_eq!(read(m(&h), id, Tick::ZERO), Ok(Read::Custom));
}

#[test]
fn reading_a_sound_is_a_skip() {
    let (h, [_, _, title, sound, _]) = mixed();
    assert_eq!(read(m(&h), title, Tick::ZERO), Err(Skip::NotPicture));
    assert_eq!(read(m(&h), sound, Tick::ZERO), Err(Skip::NotPicture));
}

// ----- milestone 3: pans ----------------------------------------------------

/// A cropped gameplay clip on the timeline from 2 s to 12 s.
fn cropped() -> (Hist, ItemId) {
    let mut h = portrait();
    let id = gameplay(&mut h, 2.0);
    let trim = trim_to_ten(&h, id);
    apply(&mut h, trim);
    let command = layout(m(&h), &[id], &Layout::Crop(Window::default())).command;
    apply(&mut h, command);
    let c = clip(&h, id);
    assert_eq!(c.start, secs(2.0));
    assert_eq!(c.start + c.len, secs(12.0));
    (h, id)
}

fn trim_to_ten(h: &Hist, id: ItemId) -> Command {
    let c = clip(h, id);
    let now = TickDur::from(c.len);
    Command::TrimClip {
        item: id,
        edge: concat_doc::commands::Edge::Tail,
        delta: dur(10.0) - now,
        ripple: false,
    }
}

/// A move to `x` at `time`. At zoom 1 a 16:9 picture in a 9:16 frame
/// shows about a third of its width, so its centre reaches 0.16 to 0.84.
fn to(x: f64, time: f64, glide: f64) -> Move {
    Move {
        time: secs(time),
        window: Window {
            x,
            ..Window::default()
        },
        glide: dur(glide),
    }
}

#[test]
fn move_holds_before_and_arrives_at_time() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 7.0, 0.4)]).unwrap();
    apply(&mut h, command);
    assert!(close(window_at(&h, id, 6.5).x, 0.5, 1e-6));
    assert!(close(window_at(&h, id, 6.6).x, 0.5, 1e-6));
    assert!(close(window_at(&h, id, 7.0).x, 0.8, 1e-6));
    assert!(close(window_at(&h, id, 11.0).x, 0.8, 1e-6));
    let mid = window_at(&h, id, 6.8).x;
    assert!(mid > 0.5 && mid < 0.8, "gliding: {mid}");
}

#[test]
fn first_move_adds_start_hold() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 7.0, 0.4)]).unwrap();
    apply(&mut h, command);
    let c = clip(&h, id);
    let first = c.picture.offset_x.keys.first().unwrap();
    assert_eq!(first.at, c.offset);
    assert!(close(window_at(&h, id, 2.0).x, 0.5, 1e-6));
}

#[test]
fn zero_glide_cuts() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 7.0, 0.0)]).unwrap();
    apply(&mut h, command);
    let c = clip(&h, id);
    let keys = &c.picture.offset_x.keys;
    let at = c.offset + (secs(7.0) - c.start);
    let arrive = keys.iter().position(|k| k.at == at).unwrap();
    let gap = keys[arrive].at - keys[arrive - 1].at;
    assert!(
        gap.get() > HAIR.get() && gap.get() <= 2 * HAIR.get(),
        "{gap:?}"
    );
    assert!(close(window_at(&h, id, 7.0 - 0.003).x, 0.5, 1e-6));
    assert!(close(window_at(&h, id, 7.0).x, 0.8, 1e-6));
}

#[test]
fn pan_keys_use_smooth_ease() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 7.0, 0.4)]).unwrap();
    apply(&mut h, command);
    let c = clip(&h, id);
    let at = c.offset + (secs(7.0) - c.start);
    for number in [&c.picture.scale, &c.picture.offset_x, &c.picture.offset_y] {
        let key = number.keys.iter().find(|k| k.at == at).unwrap();
        assert_eq!(key.ease, PAN_EASE);
    }
}

#[test]
fn moves_out_of_order_and_crowded() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 9.0, 0.4), to(0.2, 8.8, 0.4)]).unwrap();
    apply(&mut h, command);
    let c = clip(&h, id);
    let keys: Vec<Tick> = c.picture.offset_x.keys.iter().map(|k| k.at).collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]), "{keys:?}");
    let content = |t: f64| c.offset + (secs(t) - c.start);
    // The 9 s move's hold is at 8.8 s, where the earlier move arrived.
    assert!(keys.contains(&content(8.8)));
    assert!(!keys.contains(&content(8.6)));
    assert!(close(window_at(&h, id, 8.8).x, 0.2, 1e-6));
    assert!(close(window_at(&h, id, 9.0).x, 0.8, 1e-6));
}

#[test]
fn edges_and_outside() {
    let (mut h, id) = cropped();
    let ok = pan(m(&h), id, &[to(0.2, 2.0, 0.4), to(0.8, 12.0, 0.4)]).unwrap();
    apply(&mut h, ok);
    assert!(close(window_at(&h, id, 12.0).x, 0.8, 1e-6));
    let refused = pan(m(&h), id, &[to(0.8, 12.001, 0.4)]).unwrap_err();
    assert!(refused.contains("2.00s to 12.00s"), "{refused}");
}

#[test]
fn panning_an_uncropped_clip_is_refused() {
    let mut h = portrait();
    let id = gameplay(&mut h, 0.0);
    let refused = pan(m(&h), id, &[to(0.8, 1.0, 0.4)]).unwrap_err();
    assert!(refused.contains("Crop"), "{refused}");
    let title = created(&exec(
        &mut h,
        Command::AddTextClip {
            start: Tick::ZERO,
            len: Some(len(2.0)),
            lane: None,
            above: true,
            offset_y: None,
            title: None,
        },
    ));
    assert!(pan(m(&h), title, &[to(0.8, 1.0, 0.4)]).is_err());
}

#[test]
fn a_second_pan_keeps_the_first() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 5.0, 0.4)]).unwrap();
    apply(&mut h, command);
    let command = pan(m(&h), id, &[to(0.2, 9.0, 0.4)]).unwrap();
    apply(&mut h, command);
    assert!(close(window_at(&h, id, 2.0).x, 0.5, 1e-6));
    assert!(close(window_at(&h, id, 7.0).x, 0.8, 1e-6));
    assert!(close(window_at(&h, id, 10.0).x, 0.2, 1e-6));
}

#[test]
fn key_window_edits_the_key_at_a_time() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 7.0, 0.4)]).unwrap();
    apply(&mut h, command);
    assert!(pans(&clip(&h, id)));
    let c = clip(&h, id);
    let at = c.offset + (secs(7.0) - c.start);
    let window = Window {
        x: 0.3,
        ..Window::default()
    };
    let command = key_window(m(&h), id, at, window).unwrap();
    apply(&mut h, command);
    assert!(close(window_at(&h, id, 7.0).x, 0.3, 1e-6));
    // The hold before it and the start are untouched.
    assert!(close(window_at(&h, id, 6.6).x, 0.5, 1e-6));
    assert!(close(window_at(&h, id, 2.0).x, 0.5, 1e-6));
}

#[test]
fn editing_an_earlier_stop_moves_its_holds_too() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.8, 5.0, 0.4), to(0.2, 9.0, 0.4)]).unwrap();
    apply(&mut h, command);
    let c = clip(&h, id);
    // The playhead between the stops: the window held there is the first's.
    let at = c.offset + (secs(7.0) - c.start);
    let window = Window {
        x: 0.3,
        ..Window::default()
    };
    let command = key_window(m(&h), id, at, window).unwrap();
    apply(&mut h, command);
    for t in [5.0, 7.0, 8.5] {
        assert!(close(window_at(&h, id, t).x, 0.3, 1e-6), "at {t}");
    }
    assert!(close(window_at(&h, id, 9.0).x, 0.2, 1e-6));
    assert!(close(window_at(&h, id, 3.0).x, 0.5, 1e-6));
}

#[test]
fn a_move_before_a_pan_holds_until_the_next() {
    let (mut h, id) = cropped();
    let command = pan(m(&h), id, &[to(0.2, 9.0, 0.4)]).unwrap();
    apply(&mut h, command);
    let command = pan(m(&h), id, &[to(0.8, 5.0, 0.4)]).unwrap();
    apply(&mut h, command);
    for (t, x) in [
        (4.0, 0.5),
        (5.0, 0.8),
        (7.0, 0.8),
        (8.6, 0.8),
        (9.0, 0.2),
        (11.0, 0.2),
    ] {
        assert!(close(window_at(&h, id, t).x, x, 1e-6), "at {t}");
    }
}

#[test]
fn hand_keyed_framing_is_not_written_over() {
    let (mut h, id) = cropped();
    let c = clip(&h, id);
    apply(
        &mut h,
        Command::SetClipKey {
            item: id,
            property: KeyProperty::OffsetX,
            at: c.offset,
            value: 0.1,
            ease: Ease::LINEAR,
        },
    );
    let error = pan(m(&h), id, &[to(0.8, 5.0, 0.4)]).unwrap_err();
    assert!(error.contains("by hand"), "{error}");
}

#[test]
fn no_moves_is_refused() {
    let (h, id) = cropped();
    assert!(pan(m(&h), id, &[]).is_err());
}

#[test]
fn deepest_zoom_reaches_the_edges_within_the_documents_offsets() {
    let zoom = LAND.max_zoom();
    for x in [0.0, 1.0] {
        let p = LAND.placement(Window { x, y: 0.5, zoom });
        assert!(p.offset_x.abs() <= 3.0 && p.offset_y.abs() <= 3.0, "{p:?}");
        let back = LAND.window_of(p.scale, p.offset_x, p.offset_y).unwrap();
        // Held at the picture's edge, not short of it: the window's
        // centre stops half its width in from the edge.
        let half = 0.5 / (LAND.cover() * zoom);
        assert!(((back.x - x).abs() - half).abs() <= 1e-3, "{back:?} for {x}");
    }
}

/// A landscape project: one 16:9 timeline.
fn landscape() -> Hist {
    let mut h = History::new(Document::new(), Budget::default());
    exec(&mut h, Command::AddTimeline);
    h.clear();
    h
}

#[test]
fn a_short_is_a_portrait_timeline_of_the_stretch_it_was_cut_from() {
    let mut h = landscape();
    let edit = m(&h).view.showing.unwrap();
    let game = gameplay(&mut h, 0.0);
    let title: ItemId = created(&exec(
        &mut h,
        Command::AddTextClip {
            start: secs(1.0),
            len: Some(len(2.0)),
            lane: None,
            above: true,
            offset_y: None,
            title: None,
        },
    ));
    let source = m(&h).sequences.get(edit).unwrap().frame.clone();
    let frame = short_frame(&source, None).unwrap();
    assert_eq!((frame.width.get(), frame.height.get()), SHORT_SIZE);
    assert_eq!(frame.rate, source.rate);
    let command = create(m(&h), edit, secs(10.0), secs(25.0), frame, None);
    let short: SequenceId = created(&exec(&mut h, command));
    let s = m(&h).sequences.get(short).unwrap();
    assert_eq!(s.name, "Short 1");
    assert_eq!(m(&h).view.showing, Some(short));
    assert_eq!(m(&h).end_of(short), secs(15.0));
    assert_eq!(next_name(m(&h)), "Short 2");

    // The title was before the stretch, so only the gameplay is a picture
    // to lay out; and laying it out does not touch the edit's own clip.
    let pictures = pictures_of(m(&h), short);
    assert_eq!(pictures.len(), 1);
    assert_ne!(pictures[0], game);
    let applied = layout(m(&h), &pictures, &Layout::Crop(Window::default()));
    assert!(applied.skipped.is_empty());
    let command = applied.command;
    exec(&mut h, command);
    let laid = clip(&h, pictures[0]);
    assert!(laid.picture.scale.value > 1.0, "the crop fills the frame");
    assert!(close(clip(&h, game).picture.scale.value, 1.0, 1e-12));
    assert_eq!(laid.offset, secs(10.0), "it shows from ten seconds in");
    let _ = title;
}

#[test]
fn a_short_needs_a_frame() {
    let h = landscape();
    let edit = m(&h).view.showing.unwrap();
    let source = m(&h).sequences.get(edit).unwrap().frame.clone();
    assert!(short_frame(&source, Some((0, 1920))).is_err());
}
