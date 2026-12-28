//! Talks to the camera from a thread of its own, so that the window never waits.

pub mod config;
pub mod desktop;
pub mod editor;
pub mod i18n;
pub mod movement;
pub mod update;

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use eeasy::Camera;
use protocol::{Placement, Position, Request, Response, Settings};

// Picks up what the remote and the gestures change.
const POLL: Duration = Duration::from_secs(1);

/// Joins neighbouring changes of settings: a dragged slider asks for many.
pub fn coalesce(requests: Vec<Request>) -> Vec<Request> {
    let mut joined: Vec<Request> = Vec::new();
    for request in requests {
        match (joined.last_mut(), request) {
            (Some(Request::Set(older)), Request::Set(newer)) => merge(older, newer),
            // A newer movement replaces the one the motors would still be doing.
            (Some(older @ Request::Move { .. }), newer @ Request::Move { .. }) => *older = newer,
            (_, request) => joined.push(request),
        }
    }
    joined
}

fn merge(older: &mut Settings, newer: Settings) {
    older.brightness = newer.brightness.or(older.brightness);
    older.contrast = newer.contrast.or(older.contrast);
    older.saturation = newer.saturation.or(older.saturation);
    older.hue = newer.hue.or(older.hue);
    older.sharpness = newer.sharpness.or(older.sharpness);
    older.power_line = newer.power_line.or(older.power_line);
    older.white_balance = newer.white_balance.or(older.white_balance);
    older.white_balance_auto = newer.white_balance_auto.or(older.white_balance_auto);
    older.mirror = newer.mirror.or(older.mirror);
    older.flip = newer.flip.or(older.flip);
    older.tracking = newer.tracking.or(older.tracking);
    older.privacy = newer.privacy.or(older.privacy);
    older.gestures = newer.gestures.or(older.gestures);
    older.zoom = newer.zoom.or(older.zoom);
    older.text = newer.text.or(older.text.take());
    older.show_text = newer.show_text.or(older.show_text);
    older.show_clock = newer.show_clock.or(older.show_clock);
    older.step = newer.step.or(older.step);
    older.actions = newer.actions.or(older.actions);
}

pub enum Job {
    Request(Request),
    Picture {
        slot: u8,
        png: Vec<u8>,
        placement: Placement,
    },
}

pub enum Update {
    /// The values in use.
    Settings(Settings),
    Positions(Vec<Option<Position>>),
    Looks(Vec<String>),
    Pictures(Vec<Option<Placement>>),
    Connected,
    /// The camera did not accept a request.
    Refused(String),
    /// The camera cannot be reached.
    Failed(String),
}

pub struct Link {
    pub requests: Sender<Job>,
    pub updates: Receiver<Update>,
}

/// `wake` is called whenever there is something new to show.
pub fn start(wake: impl Fn() + Send + 'static) -> Link {
    let (requests, waiting) = mpsc::channel();
    let (sender, updates) = mpsc::channel();
    thread::spawn(move || {
        let mut camera = None;
        let report = |update| {
            let gone = sender.send(update).is_err();
            wake();
            !gone
        };
        let mut queue = vec![Job::Request(Request::Get)];
        loop {
            let jobs = std::mem::take(&mut queue);
            if !run(&mut camera, jobs, &report) {
                return;
            }
            match waiting.recv_timeout(POLL) {
                Ok(first) => {
                    queue.push(first);
                    queue.extend(waiting.try_iter());
                }
                Err(RecvTimeoutError::Timeout) => queue.push(Job::Request(Request::Get)),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    Link { requests, updates }
}

/// False once nothing is listening any more.
fn run(camera: &mut Option<Camera>, jobs: Vec<Job>, report: &impl Fn(Update) -> bool) -> bool {
    let mut requests = Vec::new();
    let mut pictures = Vec::new();
    for job in jobs {
        match job {
            Job::Request(request) => requests.push(request),
            Job::Picture {
                slot,
                png,
                placement,
            } => pictures.push((slot, png, placement)),
        }
    }
    if camera.is_none() {
        match Camera::open() {
            Ok(opened) => *camera = Some(opened),
            Err(error) => return report(Update::Failed(error.to_string())),
        }
        requests.extend([Request::Positions, Request::Looks, Request::Pictures]);
    }
    for request in coalesce(requests) {
        let saved = matches!(request, Request::Save(_));
        if !report(serve(camera, &request)) {
            return false;
        }
        if saved && !report(serve(camera, &Request::Positions)) {
            return false;
        }
    }
    for (slot, png, placement) in pictures {
        if let Some(open) = camera {
            let request = Request::StorePicture {
                slot,
                length: png.len() as u32,
                placement,
            };
            let update = match open.upload(&png) {
                Ok(()) => serve(camera, &request),
                Err(error) => Update::Refused(error.to_string()),
            };
            if !report(update) {
                return false;
            }
        }
    }
    true
}

/// The camera is dropped on errors, so that it is found again after being unplugged.
fn serve(camera: &mut Option<Camera>, request: &Request) -> Update {
    let Some(open) = camera else {
        return Update::Failed("camera not found".to_string());
    };
    match open.request(request) {
        Ok(Response::Settings(settings)) => Update::Settings(settings),
        Ok(Response::Positions(positions)) => Update::Positions(positions),
        Ok(Response::Looks(looks)) => Update::Looks(looks),
        Ok(Response::Pictures(pictures)) => Update::Pictures(pictures),
        Ok(Response::Error(error)) => Update::Refused(error),
        Ok(Response::Done | Response::Info { .. }) => Update::Connected,
        Err(error) => {
            *camera = None;
            Update::Failed(error.to_string())
        }
    }
}
