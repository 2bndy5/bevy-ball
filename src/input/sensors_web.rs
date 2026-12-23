//! The browser's side of phone tilt: motion-sensor events, fullscreen + landscape lock, and
//! keeping the screen awake. Only built for the web (`target_family = "wasm"`).
//!
//! ## How browser events reach Bevy
//!
//! The browser calls JavaScript callbacks whenever it likes; Bevy runs its systems once a
//! frame. So each callback (a Rust closure handed to JavaScript through `wasm-bindgen`) only
//! writes the latest value into a `thread_local!` slot, and a system copies it into a Bevy
//! resource at the start of the frame. (The web build is single-threaded, so a thread-local is
//! simply "global to the page".)
//!
//! ## Why some calls go through `js_sys::Reflect`
//!
//! `web-sys` hides newer APIs (the Screen Wake Lock) behind an unstable build flag, and its
//! `Promise` types are heavy to use for "try this, ignore failures". Looking functions up by
//! name with `Reflect` and calling them keeps those few calls simple.
use std::cell::{Cell, RefCell};

use bevy::prelude::*;
use js_sys::{Function, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{DeviceOrientationEvent, OrientationLockType};

use super::{InputSource, MotionChoice, MotionReading, Player, apply_motion_choice, motion_wanted};
use crate::{
    ball::BallSpawned,
    menu::PlayLevel,
    minigames::{
        original::{NextLevel, RetryLevel},
        putt::{NextHole, PlayAgain, TakeTurn},
    },
    motion::reading_from_event,
    state::AppState,
};

thread_local! {
    /// The latest real reading (device-frame gravity) and the screen's rotation at the time,
    /// written by the `deviceorientation` callback.
    static LATEST: Cell<Option<(Vec3, f32)>> = const { Cell::new(None) };
    /// The screen wake lock we hold (a `WakeLockSentinel`), if any.
    static WAKE_LOCK: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    /// Set when the page becomes visible again (the browser drops wake locks while hidden).
    static BECAME_VISIBLE: Cell<bool> = const { Cell::new(false) };
    /// True from a run's first ball until the menu opens: while it's false, a wake lock that
    /// arrives late is let go at once, and none is retaken.
    static IN_RUN: Cell<bool> = const { Cell::new(false) };
}

pub(super) struct WebSensorsPlugin;

impl Plugin for WebSensorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, listen)
            .add_systems(
                PreUpdate,
                update_motion_reading
                    .after(bevy::input::InputSystems)
                    .before(apply_motion_choice),
            )
            .add_systems(
                Update,
                relock_when_visible.run_if(in_state(AppState::Playing)),
            )
            .add_systems(OnEnter(AppState::Menu), leave_run)
            // Play, Retry and Next are all taps, so each may ask (Retry and Next matter when the
            // player left fullscreen on the results screen).
            .add_observer(fullscreen_on_tap::<PlayLevel>)
            .add_observer(fullscreen_on_tap::<RetryLevel>)
            .add_observer(fullscreen_on_tap::<NextLevel>)
            // (Starting a putt course triggers `PlayLevel` too.)
            .add_observer(fullscreen_on_tap::<TakeTurn>)
            .add_observer(fullscreen_on_tap::<NextHole>)
            .add_observer(fullscreen_on_tap::<PlayAgain>)
            .add_observer(wake_lock_on_ball_spawn);
    }
}

/// Starts listening for motion and visibility changes, and notes whether this is a touch
/// screen.
fn listen(mut reading: ResMut<MotionReading>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    // `(pointer: coarse)`: the main pointer is a finger, not a mouse (phones and tablets).
    reading.touch_screen = window
        .match_media("(pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches());

    let on_orientation =
        Closure::<dyn FnMut(DeviceOrientationEvent)>::new(|event: DeviceOrientationEvent| {
            // Note the screen's rotation with each reading: it can change between events.
            let angle = web_sys::window()
                .and_then(|window| window.screen().ok())
                .and_then(|screen| screen.orientation().angle().ok())
                .unwrap_or(0);
            if let Some(gravity) = reading_from_event(event.beta(), event.gamma()) {
                LATEST.set(Some((gravity, f32::from(angle))));
            }
        });
    if let Err(error) = window.add_event_listener_with_callback(
        "deviceorientation",
        on_orientation.as_ref().unchecked_ref(),
    ) {
        warn!("Can't listen for motion sensors: {error:?}");
    }
    // The browser keeps calling this for as long as the page is open, so the closure must
    // never be freed: `forget` hands it over to JavaScript for good.
    on_orientation.forget();

    let on_visibility = Closure::<dyn FnMut()>::new(|| {
        let visible = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| !document.hidden());
        if visible {
            BECAME_VISIBLE.set(true);
        }
    });
    if let Some(document) = window.document() {
        let _ = document.add_event_listener_with_callback(
            "visibilitychange",
            on_visibility.as_ref().unchecked_ref(),
        );
    }
    on_visibility.forget();
}

/// Copies the latest reading into [`MotionReading`] for this frame.
fn update_motion_reading(mut reading: ResMut<MotionReading>) {
    if let Some((gravity, screen_angle)) = LATEST.get() {
        let updated = MotionReading {
            gravity: Some(gravity),
            screen_angle,
            available: true,
            ..*reading
        };
        // Only write on change, so `is_changed` stays meaningful.
        reading.set_if_neq(updated);
    }
}

/// Calls `promise.then(on_ok, on_error)`, for promises whose results we mostly ignore.
fn then(promise: &JsValue, on_ok: impl FnOnce(JsValue) + 'static, on_error: &'static str) {
    let Ok(then) = Reflect::get(promise, &"then".into()).and_then(|f| f.dyn_into::<Function>())
    else {
        return;
    };
    let ok = Closure::once_into_js(on_ok);
    let error = Closure::once_into_js(move |reason: JsValue| {
        // Refusals are normal (desktop browsers, a missed tap window): note them, carry on.
        info!("{on_error}: {reason:?}");
    });
    let _ = then.call2(promise, &ok, &error);
}

/// Calls `target.name(args...)` if that method exists, returning what it returned.
fn call(target: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    let method = Reflect::get(target, &name.into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let args: js_sys::Array = args.iter().collect();
    method.apply(target, &args).ok()
}

/// Starting a level (or retrying, or going to the next) with motion on: go fullscreen and lock the screen in landscape, so tilting
/// the phone hard doesn't rotate the picture.
///
/// Browsers only allow fullscreen just after a tap. Bevy handles the tap a frame or two after
/// the browser saw it, which is still inside that window (a few seconds in Chrome and
/// Firefox). If it's refused anyway, the controls still follow the screen's rotation (see
/// [`crate::motion::to_screen_frame`]), so the game stays playable.
/// Runs [`ask_fullscreen_landscape`] for a tap on a button that triggers `E`. (One generic
/// function serves several event types: each `fullscreen_on_tap::<E>` is its own observer.)
fn fullscreen_on_tap<E: Event>(
    _tap: On<E>,
    choice: Res<MotionChoice>,
    reading: Res<MotionReading>,
) {
    ask_fullscreen_landscape(*choice, &reading);
}

fn ask_fullscreen_landscape(choice: MotionChoice, reading: &MotionReading) {
    if !motion_wanted(choice, reading) {
        return;
    }
    info!("Motion play: asking for fullscreen and landscape");
    let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
    else {
        return;
    };
    // Already fullscreen (a second level): just make sure of the lock.
    let fullscreen = web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.fullscreen_element().is_some());
    if fullscreen {
        lock_landscape();
        return;
    }
    // `requestFullscreen()` returns a promise; the lock only works once it has resolved.
    match call(&element, "requestFullscreen", &[]) {
        Some(promise) => then(&promise, |_| lock_landscape(), "Fullscreen refused"),
        None => info!("Fullscreen isn't available"),
    }
}

fn lock_landscape() {
    let Some(screen) = web_sys::window().and_then(|window| window.screen().ok()) else {
        return;
    };
    match screen.orientation().lock(OrientationLockType::Landscape) {
        Ok(promise) => then(&promise, |_| {}, "Landscape lock refused"),
        Err(error) => info!("Landscape lock refused: {error:?}"),
    }
}

/// Phones dim and lock their screen after a while without touches, and a tilt player never
/// touches it. A Screen Wake Lock keeps it on.
fn request_wake_lock() {
    let Some(navigator) = web_sys::window().map(|window| window.navigator()) else {
        return;
    };
    let Ok(wake_lock) = Reflect::get(&navigator, &"wakeLock".into()) else {
        return;
    };
    if wake_lock.is_undefined() {
        return;
    }
    if let Some(promise) = call(&wake_lock, "request", &["screen".into()]) {
        then(
            &promise,
            |sentinel| {
                // The request can resolve after the run ended (the player went to the menu
                // while the browser was still deciding): let that lock go straight away.
                if !IN_RUN.get() {
                    call(&sentinel, "release", &[]);
                    return;
                }
                // Drop any older lock before keeping the new one.
                release_wake_lock();
                WAKE_LOCK.with_borrow_mut(|held| *held = Some(sentinel));
            },
            "Wake lock refused",
        );
    }
}

fn release_wake_lock() {
    if let Some(sentinel) = WAKE_LOCK.with_borrow_mut(Option::take) {
        call(&sentinel, "release", &[]);
    }
}

/// The menu opened: the run is over, so the screen may sleep again.
fn leave_run() {
    IN_RUN.set(false);
    release_wake_lock();
}

/// Each attempt by a motion player keeps the screen on, through to its results screen. (It's
/// released when the menu opens.)
fn wake_lock_on_ball_spawn(spawned: On<BallSpawned>, sources: Query<&InputSource>) {
    IN_RUN.set(true);
    if sources.get(spawned.player) == Ok(&InputSource::MotionSensor) {
        request_wake_lock();
    }
}

/// The browser drops the wake lock while the page is hidden (another app, the phone locked);
/// take it again when the player comes back mid-run.
fn relock_when_visible(players: Query<(&Player, &InputSource)>) {
    if !BECAME_VISIBLE.replace(false) || !IN_RUN.get() {
        return;
    }
    let motion = players
        .iter()
        .any(|(player, source)| player.index == 0 && *source == InputSource::MotionSensor);
    if motion {
        request_wake_lock();
    }
}
