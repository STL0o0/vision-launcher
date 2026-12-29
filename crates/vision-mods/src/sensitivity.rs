//! The sensitivity that feels like one from a Minecraft without Raw Input, where the speed of the
//! Windows pointer counted too. A port of PolyPlus' converter (Polyfrost, GPL-3.0).

/// How much faster than its middle each of the pointer's twenty speeds is.
const SPEEDS: [f64; 20] = [
    0.03125, 0.0625, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0, 1.25, 1.5, 1.75, 2.0, 2.25,
    2.5, 2.75, 3.0, 3.25, 3.5,
];

/// The sensitivity in percent for the old one's `percent` with the pointer at `speed`, 1 to 20.
pub fn convert(percent: f64, speed: usize) -> f64 {
    let turn = percent / 200.0 * 0.6 + 0.2;
    let faster = SPEEDS[speed.clamp(1, 20) - 1];
    (turn * faster.cbrt() - 0.2) / 0.6 * 200.0
}

/// The pointer's speed, and whether Windows changes it with how fast the mouse moves.
pub fn pointer() -> Option<(usize, bool)> {
    let mut ask = std::process::Command::new("reg");
    ask.args(["query", r"HKCU\Control Panel\Mouse"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No window of its own.
        ask.creation_flags(0x0800_0000);
    }
    read(&String::from_utf8_lossy(&ask.output().ok()?.stdout))
}

fn read(said: &str) -> Option<(usize, bool)> {
    let value = |name: &str| {
        let line = said
            .lines()
            .find_map(|l| l.trim().strip_prefix(name)?.split_once("REG_SZ"))?;
        line.1.trim().parse::<usize>().ok()
    };
    let speed = value("MouseSensitivity")?.clamp(1, 20);
    Some((speed, value("MouseSpeed").unwrap_or(0) != 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_speed_changes_nothing_and_a_slower_one_does() {
        assert!((convert(100.0, 10) - 100.0).abs() < 1e-9);
        assert!((convert(100.0, 6) - 65.6).abs() < 0.1);
        assert!(convert(100.0, 14) > 100.0);
    }

    #[test]
    fn windows_answer_is_read() {
        let said = "\r\nHKEY_CURRENT_USER\\Control Panel\\Mouse\r\n    MouseSensitivity    REG_SZ    6\r\n    MouseSpeed    REG_SZ    1\r\n";
        assert_eq!(read(said), Some((6, true)));
        assert_eq!(read("nothing"), None);
    }
}
