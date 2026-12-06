//! Sound on a TV: the page marks the output the sound really goes to. One test per process
//! file, as it points the audio route file at a temporary one.
mod common;

use slot::session::Session;

fn active_rows(session: &Session) -> Vec<String> {
    let menu = session.app().bluetooth.as_ref().expect("Sound is open");
    menu.rows()
        .into_iter()
        .filter(|row| row.starts_with("ACTIVE "))
        .collect()
}

// The headset monitor reports "no headset" every frame, which the page took as the internal
// speaker: the TV's row was marked for a single frame after choosing it.
#[test]
fn the_tv_stays_marked_while_its_speakers_play() {
    let d = common::tmp_root_with_carts(&["Alpha"]);
    let route = d.path().join("audio-route");
    std::env::set_var("SLOT_AUDIO_ROUTE", &route);
    let mut session = Session::boot(d.path().to_path_buf());
    session.app_mut().set_on_tv(true);
    let mut menu = slot::bluetooth::Manager::new(d.path().to_path_buf(), false);
    menu.tv = true;
    session.app_mut().bluetooth = Some(menu);

    std::fs::write(&route, format!("{}\n", slot::hdmi::HDMI_ROUTE)).unwrap();
    for _ in 0..3 {
        session.update(0.1);
        assert_eq!(active_rows(&session), vec!["ACTIVE HDMI_DEVICE TV (HDMI)"]);
    }

    // Back to the handheld's own speaker.
    std::fs::write(&route, "").unwrap();
    for _ in 0..3 {
        session.update(0.1);
        assert_eq!(
            active_rows(&session),
            vec!["ACTIVE SPEAKER_DEVICE Internal speaker"]
        );
    }
}
