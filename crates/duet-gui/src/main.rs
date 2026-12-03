mod app;
mod autostart;
mod backend;
mod icons;
mod notify;
mod theme;
mod tray;
mod view;
mod widgets;

use std::{
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    process::ExitCode,
    thread,
};

use duet_core::Settings;

use crate::{
    app::App,
    backend::{Backend, Event},
    tray::TrayHandle,
};

fn main() -> ExitCode {
    let tray_only = std::env::args().skip(1).any(|arg| arg == "--tray");
    let socket = socket_path();

    if UnixStream::connect(&socket)
        .and_then(|mut stream| stream.write_all(b"show"))
        .is_ok()
    {
        return ExitCode::SUCCESS;
    }

    let settings = Settings::load().unwrap_or_else(|error| {
        eprintln!("duet-gui: {error}; using default settings");
        Settings::default()
    });
    let backend = Backend::init(settings);

    listen_for_instances(socket);

    let tray = TrayHandle::spawn();
    let has_tray = tray.is_some();
    if let Some(tray) = tray {
        backend.set_tray(tray);
    } else {
        eprintln!("duet-gui: no system tray available");
    }

    let result = iced::daemon(
        move || App::boot(!tray_only || !has_tray, has_tray),
        App::update,
        App::view,
    )
    .title(App::title)
    .theme(App::theme)
    .subscription(App::subscription)
    .default_font(theme::FONT)
    .antialiasing(true)
    .run();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("duet-gui: {error}");
            ExitCode::FAILURE
        }
    }
}

fn socket_path() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("duet-gui.sock")
}

fn listen_for_instances(socket: PathBuf) {
    let _ = std::fs::remove_file(&socket);
    let Ok(listener) = UnixListener::bind(&socket) else {
        return;
    };

    thread::Builder::new()
        .name("duet-instance".into())
        .spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = [0; 4];
                if stream.read_exact(&mut request).is_ok() && &request == b"show" {
                    Backend::get().send(Event::OpenWindow);
                }
            }
        })
        .expect("spawning the instance listener thread");
}
