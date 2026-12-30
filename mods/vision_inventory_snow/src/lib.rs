//! Snow over your inventory and menus. A port of REDACTION's (Polyfrost, GPL-3.0), without the parts
//! that follow the cursor.
use mod_api::{ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, ScreenRenderPostEvent, SettingChangedEvent};
use vision_config::{Category, Colour, Opt, Page, clock, settings};

settings! {
    pub struct Snow in SNOW = ("vision_inventory_snow", "Inventory Snow", "", Category::Render) {
        amount: f32 = 100.0 => Opt::slider("Snow amount", 20.0, 500.0).step(10.0).about("How many flakes are on the screen."),
        colour: Colour = Colour::new(0xC0FF_FFFF) => Opt::colour("Snow colour"),
        size: f32 = 1.5 => Opt::slider("Size", 0.5, 5.0).step(0.25),
        fall: f32 = 1.0 => Opt::slider("Falling speed", 0.0, 5.0).step(0.1),
        drift: f32 = 1.0 => Opt::slider("Drift", 0.0, 5.0).step(0.1).about("How much it sways to the sides."),
        lines: bool = true => Opt::switch("Draw lines").about("Joins flakes that are near each other."),
        distance: f32 = 40.0 => Opt::slider("Line distance", 10.0, 100.0).step(5.0).only_with("lines"),
    }
}
static PAGE: Page = Page::new(&SNOW);

/// Something between 0 and 1 that is always the same for `n` and `what`.
fn chance(n: u32, what: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ what.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Where flake `n` is after `seconds`, and how big it is, on a screen of `size`.
fn flake(n: u32, seconds: f32, size: [f32; 2], set: &Snow) -> [f32; 3] {
    let far = 0.4 + 0.6 * chance(n, 3);
    let around = |v: f32, room: f32| v.rem_euclid(room + 10.0) - 5.0;
    let sway = (seconds * (0.3 + 0.5 * chance(n, 4)) + 6.3 * chance(n, 5)).sin() * 12.0 * set.drift;
    let x = around(chance(n, 1) * size[0] + sway, size[0]);
    let y = around(chance(n, 2) * size[1] + seconds * 14.0 * set.fall * far, size[1]);
    [x, y, set.size * far]
}

/// `argb` at a part of its strength.
fn fainter(argb: u32, by: f32) -> u32 {
    (((argb >> 24) as f32 * by.clamp(0.0, 1.0)) as u32) << 24 | argb & 0xFF_FFFF
}

#[derive(Default)]
pub struct Mod {
    since: std::sync::OnceLock<clock::Instant>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.local_player().is_none() {
            return;
        }
        let set = SNOW.get();
        let seconds = self.since.get_or_init(clock::Instant::now).elapsed().as_secs_f32();
        let room = event.draw.size();
        let ink = set.colour.now();
        let flakes: Vec<_> = (0..set.amount as u32).map(|n| flake(n, seconds, room, &set)).collect();
        if set.lines {
            for (i, a) in flakes.iter().enumerate() {
                for b in &flakes[i + 1..] {
                    let by = [b[0] - a[0], b[1] - a[1]];
                    let long = by[0].hypot(by[1]);
                    if long >= set.distance || long < 0.01 {
                        continue;
                    }
                    // A line half a pixel wide.
                    let side = [-by[1] / long * 0.25, by[0] / long * 0.25];
                    let at = |p: &[f32; 3], s: f32| [p[0] + side[0] * s, p[1] + side[1] * s];
                    let faint = fainter(ink, (1.0 - long / set.distance) * 0.5);
                    event.draw.quad([at(a, 1.0), at(a, -1.0), at(b, -1.0), at(b, 1.0)], faint);
                }
            }
        }
        for [x, y, r] in flakes {
            event.draw.quad([[x - r, y], [x, y + r], [x + r, y], [x, y - r]], ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flakes_stay_on_the_screen_and_fall() {
        let set = Snow::default();
        for n in 0..200 {
            for seconds in [0.0, 3.0, 5000.0] {
                let [x, y, _] = flake(n, seconds, [480.0, 270.0], &set);
                assert!((-5.0..=485.0).contains(&x) && (-5.0..=275.0).contains(&y));
            }
        }
        assert!(flake(1, 1.0, [480.0, 1e6], &set)[1] > flake(1, 0.0, [480.0, 1e6], &set)[1]);
        assert_eq!(fainter(0x80FF_FFFF, 0.5), 0x40FF_FFFF);
    }
}
