//! Prints whether something plays, without saying what.
fn main() {
    for _ in 0..8 {
        if let Some(now) = vision_media::now() {
            let p = &now.playing;
            println!(
                "{} title {} artist {} playing {} at {:.0} of {:.0}, {:?}, cover {:?}",
                p.source,
                p.title.chars().count(),
                p.artist.chars().count(),
                p.playing,
                now.position,
                p.length,
                p.can,
                p.art.as_ref().map(|a| a.bytes.len()),
            );
        } else {
            println!("nothing");
        }
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
}
