use protocol::{Request, Response};

use crate::store::Store;

pub fn handle(store: &Store, request: Request, restart: &mut dyn FnMut()) -> Response {
    let changed = match &request {
        Request::Info => {
            return Response::Info { version: env!("CARGO_PKG_VERSION").into() };
        }
        Request::Get => Ok(false),
        Request::Set(settings) => store.apply(settings),
        Request::Restore => store.restore(),
    };
    match changed.and_then(|changed| {
        if changed {
            restart();
        }
        store.read()
    }) {
        Ok(settings) => Response::Settings(settings),
        Err(error) => Response::Error(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use protocol::Settings;

    use super::*;

    fn fixture() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("campan_det.conf"), "[svc]\ngesture_det_en = 1\n").unwrap();
        fs::write(dir.path().join("camera.conf"), "[focus]\nfocus_enable = 1\n").unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    #[test]
    fn handle_get_returns_settings() {
        let (_dir, store) = fixture();
        let response = handle(&store, Request::Get, &mut || panic!("no restart"));
        let Response::Settings(settings) = response else { panic!("{response:?}") };
        assert_eq!(settings.gestures, Some(true));
    }

    #[test]
    fn handle_set_reports_new_settings() {
        let (_dir, store) = fixture();
        let off = Settings { gestures: Some(false), ..Settings::default() };
        let mut restarts = 0;
        let response = handle(&store, Request::Set(off.clone()), &mut || restarts += 1);
        handle(&store, Request::Set(off), &mut || restarts += 1);
        let Response::Settings(settings) = response else { panic!("{response:?}") };
        assert_eq!((settings.gestures, restarts), (Some(false), 1));
    }
}
