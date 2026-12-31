use super::*;

const RATE: f64 = 48000.0;

/// Rows of commands, filled up with zeros.
fn run(context: &Context, rows: &[&[f64]]) {
    let all = rows.iter().flat_map(|row| {
        let mut full = [0.0; COMMAND];
        full[..row.len()].copy_from_slice(row);
        full
    });
    context.run(&all.collect::<Vec<_>>());
}

fn loudest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |most, value| most.max(value.abs()))
}

#[test]
fn a_tone_starts_fades_and_ends() {
    let context = Context::new(RATE);
    run(
        &context,
        &[
            &[1.0, 2.0, 2.0],                 // oscillator
            &[1.0, 3.0, 0.0],                 // gain
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0], // connected
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0], // to what is heard
            &[4.0, 2.0, 0.0, 1000.0],         // frequency
            &[5.0, 3.0, 0.0, 0.0, 0.5, 0.0],  // volume
            &[5.0, 3.0, 0.0, 1.0, 0.0, 0.2],  // fades until 0.2
            &[11.0, 2.0, 0.05, 0.0, -1.0],    // starts
            &[12.0, 2.0, 0.15],               // stops
        ],
    );
    let sound = &context.render(1, 9600)[0];
    assert_eq!(loudest(&sound[..2400]), 0.0);
    let (early, late) = (loudest(&sound[2400..2900]), loudest(&sound[6700..7200]));
    assert!((early - 0.375).abs() < 0.01, "{early}");
    assert!((late - 0.151).abs() < 0.01, "{late}");
    assert_eq!(loudest(&sound[7200..]), 0.0);
    assert_eq!(context.take_ended(), [2]);
    // A thousand turns per second cross 0 upwards a hundred times in 0.1 s.
    let turns = sound
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0);
    assert!((98..=100).contains(&turns.count()));
}

#[test]
fn what_a_page_forgets_goes_when_it_is_silent() {
    let context = Context::new(RATE);
    run(
        &context,
        &[
            &[1.0, 2.0, 2.0],
            &[1.0, 3.0, 5.0],
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0],
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0],
            &[11.0, 2.0, 0.0, 0.0, -1.0],
            &[12.0, 2.0, 0.1],
            &[13.0, 2.0],
            &[13.0, 3.0],
        ],
    );
    let nodes = || lock(&context.shared.renderer).places.len();
    assert!(loudest(&context.render(2, 2400)[1]) > 0.1);
    assert_eq!(nodes(), 4);
    context.render(2, 9600);
    assert_eq!(nodes(), 2);
}

#[test]
fn echoes_are_what_the_long_way_gives() {
    let answer: Vec<f32> = (0..700)
        .map(|k| (k as f32 * 0.7).sin() / (1.0 + k as f32))
        .collect();
    let sound: Vec<f32> = (0..500).map(|k| (k as f32 * 0.31).cos()).collect();
    let context = Context::new(RATE);
    let samples = |list: &[f32]| Samples::new(RATE, vec![list.to_vec()]);
    context.keep(1, samples(&answer));
    context.keep(2, samples(&sound));
    run(
        &context,
        &[
            &[1.0, 2.0, 3.0],
            &[1.0, 3.0, 9.0],
            &[8.0, 2.0, 2.0],
            &[10.0, 3.0, 1.0, 0.0],
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0],
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0],
            &[11.0, 2.0, 0.0, 0.0, -1.0],
        ],
    );
    let heard = &context.render(1, 1300)[0];
    for (k, heard) in heard.iter().enumerate() {
        let part = (0..answer.len()).filter(|&at| at <= k && k - at < sound.len());
        let wanted: f32 = part.map(|at| answer[at] * sound[k - at]).sum();
        assert!(
            (heard - wanted).abs() < 1e-3,
            "{k}: {heard} and not {wanted}"
        );
    }
}

#[test]
fn a_device_plays_it_until_it_is_closed() {
    use crate::{device::Device, AudioSettings};
    use kira::backend::mock::{MockBackend, MockBackendSettings};
    use kira::AudioManager;

    // Another rate than the page's.
    let settings = MockBackendSettings { sample_rate: 44100 };
    let mut device = Device::open::<MockBackend>(settings, &AudioSettings::default()).unwrap();
    let context = Context::new(RATE);
    device.play_graph(context.clone()).unwrap();
    let mut advance = |blocks: usize| {
        for _ in 0..blocks {
            let manager = device.manager.downcast_mut::<AudioManager<MockBackend>>();
            let backend = manager.unwrap().backend_mut();
            backend.on_start_processing();
            backend.process();
        }
        device.sounds_playing()
    };
    assert_eq!(advance(345), 1);
    assert!((context.time() - 1.0).abs() < 0.01, "{}", context.time());
    context.close();
    assert_eq!(advance(20), 0);
}

/// A sound that fades in does not begin with a click, wherever in a block it
/// starts.
#[test]
fn nothing_is_heard_before_a_planned_change() {
    for start in [0.01, 0.1234, 0.25, 0.5, 0.77, 0.9] {
        let context = Context::new(48000.0);
        let (one, gain, filter) = (2.0, 3.0, 4.0);
        #[rustfmt::skip]
        context.run(&[
            1.0, one, 4.0, 0.0, -1.0, 0.0, 0.0, // a constant source
            1.0, gain, 0.0, 0.0, -1.0, 0.0, 0.0,
            1.0, filter, 5.0, 0.0, -1.0, 0.0, 0.0,
            7.0, filter, 0.0, 1.0, 0.0, 0.0, 0.0, // high pass
            5.0, filter, 0.0, 0.0, 3100.0, start, 0.0,
            5.0, gain, 0.0, 0.0, 0.0, start, 0.0,
            5.0, gain, 0.0, 1.0, 0.2, start + 0.003, 0.0,
            2.0, one, filter, 0.0, 0.0, -1.0, 0.0,
            2.0, filter, gain, 0.0, 0.0, -1.0, 0.0,
            2.0, gain, 0.0, 0.0, 0.0, -1.0, 0.0,
            11.0, one, start, 0.0, -1.0, 0.0, 0.0,
        ]);
        let sound = context.render(1, 48000);
        let most = sound[0]
            .iter()
            .fold(0.0f32, |most, value| most.max(value.abs()));
        assert!(most > 0.0 && most < 0.01, "{most} at {start}");
    }
}

/// One short tone that goes through a filter and a gain, as games make them by the thousand.
fn short_tone(context: &Context, first: f64) {
    let (tone, filter, gain) = (first, first + 1.0, first + 2.0);
    let now = context.time();
    run(
        context,
        &[
            &[1.0, tone, 2.0],
            &[1.0, filter, 5.0],
            &[1.0, gain, 0.0],
            &[2.0, tone, filter, 0.0, 0.0, -1.0],
            &[2.0, filter, gain, 0.0, 0.0, -1.0],
            &[2.0, gain, 0.0, 0.0, 0.0, -1.0],
            &[11.0, tone, now, 0.0, -1.0],
            &[12.0, tone, now + 0.01],
        ],
    );
}

#[test]
fn finished_sounds_cost_nothing_and_go_bit_by_bit() {
    const SOUNDS: usize = 3000;
    let context = Context::new(RATE);
    for sound in 0..SOUNDS {
        short_tone(&context, 2.0 + 3.0 * sound as f64);
        context.render(2, BLOCK);
    }
    let counts = || {
        let all = lock(&context.shared.renderer);
        (all.places.len(), all.order.len())
    };
    // The page did not say that it forgot them, so they are still there, asleep.
    let (all, awake) = counts();
    assert_eq!(all, 2 + 3 * SOUNDS);
    assert!(awake < 200, "{awake} are awake");
    context.render(2, 48000);
    assert_eq!(counts().1, 0);

    let forgotten: Vec<_> = (0..3 * SOUNDS).map(|id| [13.0, 2.0 + id as f64]).collect();
    let rows: Vec<&[f64]> = forgotten.iter().map(|row| &row[..]).collect();
    run(&context, &rows);
    context.render(2, BLOCK);
    assert!(counts().0 > 2 * SOUNDS, "too many at once");
    context.render(2, 3 * SOUNDS * BLOCK / 16);
    assert_eq!(counts().0, 2);

    // Places in the list are used again.
    short_tone(&context, 50000.0);
    assert!(loudest(&context.render(2, 960)[0]) > 0.1);
}

#[test]
fn what_sleeps_is_heard_again_once_something_plays() {
    let context = Context::new(RATE);
    run(
        &context,
        &[
            &[1.0, 2.0, 0.0],
            &[1.0, 3.0, 0.0],
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0],
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0],
            // Nothing reaches the second gain any more, but a source that was not started does.
            &[1.0, 4.0, 4.0],
            &[2.0, 4.0, 2.0, 0.0, 0.0, -1.0],
            &[13.0, 2.0],
            &[13.0, 3.0],
        ],
    );
    assert_eq!(loudest(&context.render(1, 4800)[0]), 0.0);
    assert_eq!(lock(&context.shared.renderer).order.len(), 0);
    let now = context.time();
    run(&context, &[&[11.0, 4.0, now, 0.0, -1.0]]);
    assert_eq!(loudest(&context.render(1, 480)[0]), 1.0);
    // Cut off, all of them are silent, and those that were forgotten go.
    run(&context, &[&[3.0, 4.0, -1.0, -1.0]]);
    assert_eq!(loudest(&context.render(1, 480)[0]), 0.0);
    assert_eq!(lock(&context.shared.renderer).places.len(), 3);
}
