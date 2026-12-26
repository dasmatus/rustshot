//! Relay. Kinetic type, a copper solid, and a contact that lands on the beat.

use rustshot::{
    anticipation_riser, click, cubic_out, fill_circle, fill_rect, harmonic_tick, master,
    mix_on_beat, ms, quad_in, ramp, run_film, smoothstep, stroke_circle, tween, AudioBuffer,
    BeatGrid, Color, Face, FilmSpec, Fps, Frame, Instance, Material, Mesh, Params, Rect, Result,
    Scene, TextDraw, Timeline, Transform, Typefaces, Vec2, Vec3, World,
};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SAMPLE_RATE: u32 = 48_000;
const INK: Color = Color::rgb(16, 18, 21);
const DULL: Color = Color::rgb(71, 75, 80);
const WARM: Color = Color::rgb(255, 151, 76);
const PAPER: Color = Color::rgb(246, 240, 218);

struct Relay {
    spec: FilmSpec,
    params: Params,
    faces: Typefaces,
    timeline: Timeline,
    grid: BeatGrid,
}

impl Relay {
    fn new() -> Result<Self> {
        let grid = BeatGrid::new(120.0)?;
        let spec = FilmSpec {
            title: "Relay".to_string(),
            width: WIDTH,
            height: HEIGHT,
            fps: Fps::new(24)?,
            duration_ns: grid.duration_ns(5),
            sample_rate: SAMPLE_RATE,
        };
        spec.validate()?;
        let timeline = Timeline::new()
            .cue("Ready", grid.beat_ns(0))
            .cue("Release", grid.beat_ns(1))
            .cue("Contact", grid.beat_ns(3))
            .cue("Hold", grid.beat_ns(5));
        Ok(Self {
            spec,
            params: Params::new(),
            faces: Typefaces::bundled()?,
            timeline,
            grid,
        })
    }

    fn bpm(&self) -> Result<f64> {
        self.params.f64_or("bpm", self.grid.bpm())
    }

    fn cube_scale(&self) -> Result<f32> {
        self.params.f32_or("cube_scale", 0.72)
    }
}

impl Scene for Relay {
    fn spec(&self) -> &FilmSpec {
        &self.spec
    }

    fn params(&self) -> &Params {
        &self.params
    }

    fn apply_params(&mut self, params: &Params) -> Result<()> {
        self.params = params.clone();
        let bpm = self.bpm()?;
        self.grid = BeatGrid::new(bpm)?;
        self.spec.duration_ns = self.grid.duration_ns(5);
        Ok(())
    }

    fn frame(&mut self, t_ns: u64) -> Result<Frame> {
        let mut frame = Frame::filled(self.spec.width, self.spec.height, INK)?;
        let hit = self.timeline.cue_ns("Contact")?;
        let release = self.timeline.cue_ns("Release")?;
        let on = ramp(t_ns, hit, ms(64));
        let spark = ramp(t_ns, hit, ms(34)) * rustshot::flash(t_ns, hit, ms(450));

        draw_world(&mut frame, t_ns, self.cube_scale()?, hit)?;
        draw_relay(&mut frame, t_ns, release, hit, on, spark);
        draw_type(&mut self.faces, &mut frame, t_ns, hit, on);
        Ok(frame)
    }

    fn soundtrack(&mut self) -> Result<AudioBuffer> {
        let mut mix = AudioBuffer::silence(self.spec.duration_ns, self.spec.sample_rate)?;
        let tick_a = harmonic_tick(SAMPLE_RATE, 440.0, 0.36, 0.28)?;
        let tick_b = harmonic_tick(SAMPLE_RATE, 660.0, 0.36, 0.42)?;
        let riser = anticipation_riser(SAMPLE_RATE, 0.28, 220.0, 880.0, 0.18)?;
        let snap = click(SAMPLE_RATE, 0.08, 0.35)?;
        mix_on_beat(&mut mix, self.grid, 1, &tick_a)?;
        mix.mix_at(self.grid.beat_ns(3).saturating_sub(ms(280)), &riser)?;
        mix_on_beat(&mut mix, self.grid, 3, &tick_b)?;
        mix_on_beat(&mut mix, self.grid, 3, &snap)?;
        master(&mut mix, 0.89);
        Ok(mix)
    }
}

fn draw_world(frame: &mut Frame, t_ns: u64, scale: f32, hit: u64) -> Result<()> {
    let mut world = World::new();
    world.camera.eye = Vec3::new(0.15, 0.55, 3.6);
    world.camera.target = Vec3::new(0.0, 0.05, 0.0);
    let turn = t_ns as f32 / 1_000_000_000.0;
    let pulse = 1.0 + 0.08 * ramp(t_ns, hit, ms(80)) * rustshot::flash(t_ns, hit, ms(280));
    world.push(Instance {
        mesh: Mesh::octahedron(),
        transform: Transform {
            translation: Vec3::new(0.0, 0.12, 0.0),
            rotation: Vec3::new(0.45, turn * 1.4, 0.2),
            scale: Vec3::new(scale * pulse, scale * pulse, scale * pulse),
        },
        material: Material::matte(WARM),
    });
    world.push(Instance {
        mesh: Mesh::cube(),
        transform: Transform {
            translation: Vec3::new(0.0, -1.15, 0.0),
            rotation: Vec3::ZERO,
            scale: Vec3::new(2.4, 0.04, 2.4),
        },
        material: Material::matte(Color::rgb(32, 34, 38)),
    });
    world.render(frame)
}

fn draw_relay(frame: &mut Frame, t_ns: u64, release: u64, hit: u64, on: f32, spark: f32) {
    let y = 268.0;
    let a = 118.0;
    let b = 522.0;
    fill_rect(frame, Rect::new(a, y - 1.0, b - a, 2.0), DULL);
    (1..10).for_each(|i| {
        let x = a + (b - a) * i as f32 / 10.0;
        let h = if i == 5 { 12.0 } else { 6.0 };
        fill_rect(frame, Rect::new(x - 0.5, y - 22.0 - h, 1.0, h), DULL);
    });

    fill_circle(frame, Vec2::new(a, y), 22.0, PAPER);
    fill_circle(frame, Vec2::new(a, y), 16.0, INK);
    let metal = DULL.mix(WARM, on);
    stroke_circle(frame, Vec2::new(b, y), 22.0, 3.0, metal.mix(PAPER, spark));
    fill_circle(frame, Vec2::new(b, y), 8.0, DULL.mix(PAPER, on));

    let travel = {
        let span = hit.saturating_sub(release).max(1);
        quad_in(ramp(t_ns, release, span))
    };
    let from = a + 28.0;
    let to = b - 28.0;
    let pin_x = from + (to - from) * travel;
    fill_circle(frame, Vec2::new(pin_x, y), 9.0, WARM);
}

fn draw_type(faces: &mut Typefaces, frame: &mut Frame, t_ns: u64, hit: u64, on: f32) {
    let title = "RUSTSHOT";
    let px = 42.0;
    let width = faces.measure(title, px, Face::Bold);
    let start_x = (WIDTH as f32 - width) * 0.5;
    title.chars().enumerate().for_each(|(i, ch)| {
        let cue = ms(70) * i as u64;
        let u = cubic_out(ramp(t_ns.saturating_add(ms(90)), cue, ms(280)));
        let y = tween(78.0, 52.0, u, linear_id);
        let alpha = smoothstep(u);
        let prefix: String = title.chars().take(i).collect();
        let x = start_x + faces.measure(&prefix, px, Face::Bold);
        faces.draw(
            frame,
            &ch.to_string(),
            TextDraw {
                x,
                y,
                px,
                face: Face::Bold,
                color: PAPER.with_alpha_f(alpha),
            },
        );
    });

    let caption = if t_ns >= hit { "CONTACT" } else { "RELAY" };
    let cap_w = faces.measure(caption, 16.0, Face::Regular);
    faces.draw(
        frame,
        caption,
        TextDraw {
            x: (WIDTH as f32 - cap_w) * 0.5,
            y: 332.0,
            px: 16.0,
            face: Face::Regular,
            color: PAPER.mix(WARM, on).with_alpha_f(0.9),
        },
    );
}

fn linear_id(t: f32) -> f32 {
    t
}

fn main() {
    let mut film = match Relay::new() {
        Ok(film) => film,
        Err(err) => rustshot::runtime::report(err),
    };
    if let Err(err) = run_film(&mut film) {
        rustshot::runtime::report(err);
    }
}
