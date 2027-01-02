use super::*;

const SIZE: u32 = 48;

/// The simple way that all others have to come out like: each pixel for itself.
fn slowly(target: &mut Target, cover: &Cover, brush: &Brush, alpha: f32) {
    let Some(area) = cover.area.within(target.shown) else {
        return;
    };
    for y in area.top..area.bottom {
        for x in area.left..area.right {
            let share = f32::from(cover.at(x, y)) / 255.0 * alpha;
            let clip = target.clip_at(x, y);
            if share > 0.0 && clip > 0.0 {
                target.mix(x, y, brush.at(x, y).map(|part| part * share), clip);
            }
        }
    }
}

/// Pixels of every kind, whose colors are never above their opacity.
fn speckled(width: u32, height: u32) -> Vec<u8> {
    let pixels = (0..width * height).flat_map(|i| {
        let all = i.wrapping_mul(2_654_435_761).to_le_bytes();
        let share = [0, 255, all[3]][(i % 3) as usize];
        [
            all[0].min(share),
            all[1].min(share),
            all[2].min(share),
            share,
        ]
    });
    pixels.collect()
}

fn brushes() -> Vec<Brush> {
    let shades = shades(&[
        0.0, 1.0, 0.2, 0.0, 1.0, 0.6, 0.0, 0.4, 1.0, 0.3, 1.0, 1.0, 1.0, 1.0, 1.0,
    ]);
    let line = |back: Affine2, to: Vec2| Brush::Line {
        back,
        from: Vec2::new(3.0, 5.0),
        way: to / to.length_squared(),
        shades: shades.clone(),
    };
    let picture = |back: Affine2, repeats: Beyond, smooth: bool| Brush::Picture {
        back,
        rgba: Rc::new(speckled(40, 40)),
        width: 40,
        part: Area::of(40, 40),
        repeats: [repeats; 2],
        smooth,
        samples: [1, 1],
    };
    let moved = |x, y| Affine2::from_translation(Vec2::new(x, y));
    let wide = Affine2::from_scale_angle_translation(Vec2::new(0.7, 0.45), 0.0, Vec2::ONE);
    let turned = Affine2::from_angle_translation(0.4, Vec2::new(9.0, 2.0));
    vec![
        Brush::Plain([0.2, 0.4, 0.6, 1.0]),
        Brush::Plain([0.1, 0.2, 0.0, 0.5]),
        line(Affine2::IDENTITY, Vec2::new(0.0, 30.0)),
        line(Affine2::IDENTITY, Vec2::new(30.0, 0.0)),
        line(turned, Vec2::new(20.0, 11.0)),
        picture(moved(-2.0, -3.0), Beyond::Edge, true),
        picture(moved(-2.4, -3.6), Beyond::Edge, true),
        picture(moved(-2.4, -3.6), Beyond::Edge, false),
        picture(moved(7.0, 11.0), Beyond::Again, true),
        picture(moved(7.0, 11.0), Beyond::Nothing, true),
        picture(wide, Beyond::Edge, true),
        picture(wide, Beyond::Again, true),
        picture(wide, Beyond::Nothing, true),
        picture(turned, Beyond::Edge, true),
    ]
}

/// All brushes, in ways to mix them, covers and clips, look as they always did.
#[test]
fn rows_look_like_single_pixels() {
    let square = |x: f32, y: f32, to: f32| {
        [
            Command::MoveTo(Point::new(x, y)),
            Command::LineTo(Point::new(to, y)),
            Command::LineTo(Point::new(to, to)),
            Command::LineTo(Point::new(x, to)),
            Command::Close,
        ]
    };
    let slanted = [
        Command::MoveTo(Point::new(4.0, 6.0)),
        Command::LineTo(Point::new(44.0, 12.0)),
        Command::LineTo(Point::new(20.0, 46.0)),
        Command::Close,
    ];
    let canvas = Area::of(SIZE, SIZE);
    let covers = [
        cover(&square(4.0, 5.0, 40.0), Fill::NonZero, canvas),
        cover(&square(3.3, 5.6, 38.2), Fill::NonZero, canvas),
        cover(&slanted, Fill::NonZero, canvas),
    ]
    .map(|cover| cover.expect("it lies within"));
    let clip = cover(&square(10.5, 8.0, 33.0), Fill::NonZero, canvas).expect("it lies within");
    let modes = [Mode::Over, Mode::UnderOut, Mode::Multiply, Mode::Atop];
    for (number, brush) in brushes().iter().enumerate() {
        for (mode, alpha) in modes
            .into_iter()
            .flat_map(|mode| [(mode, 1.0), (mode, 0.4)])
        {
            for (cover, clip) in covers.iter().flat_map(|c| [(c, None), (c, Some(&clip))]) {
                let [quick, slow] = [true, false].map(|is_quick| {
                    let mut rgba = speckled(SIZE, SIZE);
                    let mut target = Target {
                        width: SIZE as usize,
                        rgba: &mut rgba,
                        clip,
                        shown: clip.map_or(canvas, |clip| clip.area),
                        mode,
                    };
                    match is_quick {
                        true => target.shape(cover, brush, alpha),
                        false => slowly(&mut target, cover, brush, alpha),
                    }
                    rgba
                });
                let most = quick.iter().zip(&slow).map(|(a, b)| a.abs_diff(*b)).max();
                // Places in gradients are added up in another order.
                assert!(
                    most <= Some(1),
                    "brush {number}, {mode:?}, {alpha}: {most:?}"
                );
            }
        }
    }
}

/// The shadow blurs only its opacity, which has to come out like blurred colors.
#[test]
fn blurred_shares_are_like_blurred_colors() {
    for size in [0.8, 1.7, 3.0, 9.5] {
        let pixels = speckled(SIZE, SIZE);
        let shares = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| f32::from(p[3]) / 255.0);
        let mut shares: Vec<f32> = shares.collect();
        let mut colors: Vec<Color> = shares.iter().map(|share| [*share; 4]).collect();
        for blur in blurs(size) {
            blur_lines::<_, f32>(&mut shares, SIZE as usize, SIZE as usize, &blur);
            blur_lines::<_, Vec4>(&mut colors, SIZE as usize, SIZE as usize, &blur);
        }
        for (share, color) in shares.iter().zip(&colors) {
            assert!((share - color[0]).abs() < 1e-5, "{size}: {share} {color:?}");
        }
    }
}

/// A picture drawn much smaller looks as if all of its pixels were mixed each time, also
/// after somebody drew into it.
#[test]
fn small_pictures_come_from_halves() {
    const WIDE: u32 = 128;
    let mut studio = Studio::default();
    studio.sheets.insert(1, Sheet::new(WIDE, WIDE));
    let turned = Affine2::from_scale_angle_translation(Vec2::splat(0.27), 0.5, Vec2::splat(8.0));
    let mut head = [0.0; HEAD];
    (head[3], head[22], head[23]) = (1.0, 4.0, 1.0);
    head[4..10].copy_from_slice(&turned.to_cols_array());
    let head = Head::read(&head).unwrap();
    let wide = WIDE as f32;
    let about = [
        1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, wide, wide,
    ];
    for shift in [0, 90] {
        let sheet = studio.sheets.get_mut(&1).unwrap();
        for (i, pixel) in Rc::make_mut(&mut sheet.rgba)
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let (x, y) = (i as u32 % WIDE, i as u32 / WIDE);
            pixel.copy_from_slice(&[(x + shift) as u8, (y * 2) as u8, (x / 16 * 20) as u8, 255]);
        }
        let all = Brush::Picture {
            back: turned.inverse(),
            rgba: sheet.rgba.clone(),
            width: WIDE as i32,
            part: Area::of(WIDE, WIDE),
            repeats: [Beyond::Edge; 2],
            smooth: true,
            samples: [4, 4],
        };
        let brush = Brush::read(&mut studio, &head, &about).unwrap();
        assert!(matches!(
            &brush,
            Brush::Picture {
                width: 32,
                samples: [1, 1],
                ..
            }
        ));
        for (x, y) in [(9, 12), (20, 22), (14, 30), (3, 35)] {
            let (one, other) = (Vec4::from(brush.at(x, y)), Vec4::from(all.at(x, y)));
            assert!((one - other).abs().max_element() < 0.03, "{one} {other}");
        }
    }
}
