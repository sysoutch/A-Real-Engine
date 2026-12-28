//! The window that turns the scene into fake 3D: what is in it and what each thing
//! becomes, how the pictures look, and what it costs to draw the scene before and after.

use egui::{pos2, vec2, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, Ui};
use real_runtime::{AssetKind, SPRITE_END};

use super::{Choice, Cost, FakeLook, Group, Sharpness, HEAVY};
use crate::clean::grouped;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

const LARGEST: egui::Vec2 = vec2(980.0, 620.0);
const AROUND: egui::Vec2 = vec2(72.0, 84.0);
/// Below this width, everything is in one column.
const SIDE_BY_SIDE: f32 = 700.0;
const ROW: f32 = 56.0;
const PICTURE: f32 = 42.0;
/// With fewer kinds of things, nobody has to search.
const MANY: usize = 7;

fn choice_icon(choice: Choice) -> &'static str {
    match choice {
        Choice::Around => icons::ARROWS_CLOCKWISE,
        Choice::Flat => icons::IMAGE,
        Choice::Stay => icons::CUBE,
    }
}

fn choice_hint(choice: Choice) -> &'static str {
    match choice {
        Choice::Around => "Fake 3D: pictures from all around",
        Choice::Flat => "Flat picture: a single one that turns to the camera, for far things",
        Choice::Stay => "Stays 3D",
    }
}

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    if workspace.fake_scene().is_none() {
        return false;
    }
    // Pictures arrive, and the costs settle.
    ui.ctx().request_repaint();
    let room = ui.ctx().content_rect().size() - AROUND;
    let size = room.min(LARGEST).max(vec2(260.0, 200.0));
    ui.set_width(size.x);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut open = true;
    let inside = egui::UiBuilder::new().max_rect(rect);
    ui.scope_builder(inside, |ui| {
        ui.set_clip_rect(rect.expand(4.0));
        open = page(ui, workspace);
    });
    open
}

fn page(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    let mut open = head(ui, workspace);
    ui.add_space(10.0);
    let whole = ui.available_rect_before_wrap();
    let narrow = whole.width() < SIDE_BY_SIDE;
    let (above, below) = whole.split_top_bottom_at_y(whole.bottom() - 46.0);
    let inside = |rect: Rect| egui::UiBuilder::new().max_rect(rect);
    let scroll = |name: &str| {
        egui::ScrollArea::vertical()
            .id_salt(name)
            .auto_shrink(false)
    };
    ui.scope_builder(inside(above), |ui| {
        if workspace.fake_scene().is_none_or(|w| w.groups.is_empty()) {
            let text = "There is nothing in this scene yet that could become fake 3D.";
            widgets::nothing(ui, icons::CARDS, text);
            return;
        }
        if narrow {
            scroll("fake scene").show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                options(ui, workspace);
                ui.add_space(14.0);
                things(ui, workspace);
            });
            return;
        }
        let (left, right) = above.split_left_right_at_fraction(0.6);
        ui.scope_builder(inside(left.with_max_x(left.right() - 12.0)), |ui| {
            tools(ui, workspace);
            scroll("things").show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                list(ui, workspace);
            });
        });
        ui.scope_builder(inside(right.with_min_x(right.left() + 12.0)), |ui| {
            scroll("options").show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                options(ui, workspace);
            });
        });
    });
    ui.scope_builder(inside(below.with_min_y(below.top() + 12.0)), |ui| {
        open &= foot(ui, workspace, narrow);
    });
    open
}

fn head(ui: &mut Ui, workspace: &Workspace) -> bool {
    let mut open = true;
    ui.horizontal(|ui| {
        widgets::badge(ui, icons::CARDS, PINK, 34.0);
        let width = ui.available_width() - 40.0;
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(widgets::line(ui, "Scene to fake 3D", medium(18.0), width));
            let (fake, stay) = workspace.fake_scene().map_or((0, 0), |w| w.counts());
            let text = format!(
                "{}: {fake} become sprites, {stay} stay 3D",
                file_label(&workspace.scene_name)
            );
            let text = RichText::new(text).font(font(11.5)).color(WEAK);
            ui.add(egui::Label::new(text).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            open = !Tool::new(icons::X, "Close").color(WEAK).show(ui).clicked();
        });
    });
    open
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(medium(BODY)));
    ui.add_space(3.0);
}

fn quiet(ui: &mut Ui, text: &str) {
    let text = RichText::new(text).size(SMALL).color(WEAK);
    ui.add(egui::Label::new(text).wrap());
}

// ---------------------------------------------------------------------- the things

fn things(ui: &mut Ui, workspace: &mut Workspace) {
    tools(ui, workspace);
    list(ui, workspace);
}

/// The search, and the way back to what is suggested.
fn tools(ui: &mut Ui, workspace: &mut Workspace) {
    let Some(whole) = workspace.fake_scene_mut() else {
        return;
    };
    let is_changed = whole.groups.iter().any(|group| group.choice != group.usual);
    let many = whole.groups.len() > MANY;
    let mut reset = None;
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.label(RichText::new("What is in the scene").font(medium(BODY)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if is_changed {
                let hint = "Choose what the editor suggests for everything again";
                let button = Tool::new(icons::ARROW_COUNTER_CLOCKWISE, hint)
                    .color(WEAK)
                    .show(ui);
                reset = Some(button.rect);
                if button.clicked() {
                    for group in &mut whole.groups {
                        group.choice = group.usual;
                    }
                }
            }
            if many {
                let width = ui.available_width().min(200.0);
                widgets::search(ui, &mut whole.search, "Search", width);
            }
        });
    });
    ui.add_space(4.0);
    if let Some(rect) = reset {
        workspace.spots.push(("as suggested".into(), rect));
    }
}

fn list(ui: &mut Ui, workspace: &mut Workspace) {
    let Some(whole) = workspace.fake_scene() else {
        return;
    };
    let wanted = whole.search.trim().to_lowercase();
    let is_wanted = |group: &Group| group.name.to_lowercase().contains(&wanted);
    let shown: Vec<usize> = (0..whole.groups.len())
        .filter(|index| is_wanted(&whole.groups[*index]))
        .collect();
    if shown.is_empty() {
        quiet(ui, "Nothing in the scene is called like that.");
        return;
    }
    ui.spacing_mut().item_spacing.y = 4.0;
    for index in shown {
        row(ui, workspace, index);
    }
}

fn row(ui: &mut Ui, workspace: &mut Workspace, index: usize) {
    let Some(whole) = workspace.fake_scene() else {
        return;
    };
    let group = whole.groups[index].clone();
    let working = whole.is_working();
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter().rect_filled(rect, RADIUS, SIDEBAR);
    let place = Rect::from_center_size(
        rect.left_center() + vec2(8.0 + PICTURE * 0.5, 0.0),
        vec2(PICTURE, PICTURE),
    );
    picture(ui, workspace, &group, place);

    // The buttons come first, because the words get what is left.
    let buttons = Rect::from_min_max(
        pos2(rect.right() - 118.0, rect.top()),
        rect.right_bottom() - vec2(8.0, 0.0),
    );
    let layout = Layout::right_to_left(Align::Center);
    let inside = egui::UiBuilder::new().max_rect(buttons).layout(layout);
    let mut choice = group.choice;
    let mut spots = Vec::new();
    let left = ui.scope_builder(inside, |ui| {
        ui.add_enabled_ui(!working, |ui| {
            widgets::group(ui, |ui| {
                // From right to left.
                for other in Choice::ALL.into_iter().rev() {
                    let button = Tool::new(choice_icon(other), choice_hint(other));
                    let button = button.on(choice == other).enabled(!working).show(ui);
                    spots.push((format!("{} {}", group.name, other.label()), button.rect));
                    if button.clicked() {
                        choice = other;
                    }
                }
            });
        });
        ui.min_rect().left()
    });
    workspace.spots.extend(spots);
    if let Some(whole) = workspace.fake_scene_mut() {
        whole.groups[index].choice = choice;
    }

    let start = place.right() + 10.0;
    let room = left.inner - 8.0 - start;
    let name = match group.things.len() {
        1 => group.name.clone(),
        count => format!("{} × {count}", group.name),
    };
    let size = match group.meters {
        size if size < 10.0 => format!("{size:.1} m"),
        size => format!("{size:.0} m"),
    };
    let numbers = format!("{size}, {} triangles", grouped(group.triangles));
    let about = match (choice == group.usual, group.why) {
        (true, Some(why)) => why.to_string(),
        _ => numbers.clone(),
    };
    let name_line = widgets::line(ui, &name, medium(BODY), room);
    let about_line = widgets::line(ui, &about, font(SMALL), room);
    let top = rect.center().y - (name_line.size().y + about_line.size().y + 1.0) * 0.5;
    let under = top + name_line.size().y + 1.0;
    ui.painter().galley(pos2(start, top), name_line, TEXT);
    ui.painter().galley(pos2(start, under), about_line, WEAK);
    let words = Rect::from_min_max(rect.min, pos2(left.inner, rect.bottom()));
    let hint = ui.interact(words, response.id.with("words"), Sense::hover());
    hint.on_hover_ui(|ui| {
        ui.set_max_width(280.0);
        ui.label(RichText::new(name).font(medium(BODY)));
        quiet(ui, &numbers);
        if let Some(why) = group.why {
            quiet(ui, &format!("{why}."));
        }
    });
}

/// What a group looks like: its sprite, its model, or only an icon.
fn picture(ui: &mut Ui, workspace: &mut Workspace, group: &Group, place: Rect) {
    let sprite = workspace.group_file(group);
    let sprite = sprite.map(|name| format!("{}/{name}{SPRITE_END}", super::super::FOLDER));
    let asset = match (sprite, &group.same) {
        (Some(sprite), _) => Some((AssetKind::Sprite, sprite)),
        (None, Some(same)) => AssetKind::of(same).map(|kind| (kind, same.clone())),
        _ => None,
    };
    let texture = asset.and_then(|(kind, name)| workspace.thumb(ui.ctx(), kind, &name));
    let node = group.things.first();
    let node = node.and_then(|thing| workspace.document.get(thing.id));
    let (icon, color) = node.map_or((icons::CUBE, WEAK), |node| icons::of_node(node));
    let painter = ui.painter();
    painter.rect_filled(place, 7.0, CARD);
    match texture {
        Some(texture) => {
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture, place.shrink(2.0), all, Color32::WHITE);
        }
        None => {
            painter.text(
                place.center(),
                Align2::CENTER_CENTER,
                icon,
                solid(PICTURE * 0.55),
                color,
            );
        }
    }
}

// --------------------------------------------------------------------- the options

fn options(ui: &mut Ui, workspace: &mut Workspace) {
    ui.spacing_mut().item_spacing.y = 3.0;
    let mut spots = Vec::new();
    let Some(whole) = workspace.fake_scene_mut() else {
        return;
    };
    let working = whole.is_working();
    ui.add_enabled_ui(!working, |ui| {
        let third = (ui.available_width() - 4.0) / 3.0 - 3.0;
        heading(ui, "How it looks");
        widgets::group(ui, |ui| {
            for look in FakeLook::ALL {
                let text = look.label();
                let button = Tool::new("", "").text(text).wide(third);
                let button = button.enabled(!working).on(whole.look() == look).show(ui);
                spots.push((text.to_lowercase(), button.rect));
                if button.clicked() {
                    whole.set_look(look);
                }
            }
        });
        ui.add_space(3.0);
        quiet(
            ui,
            match whole.look() {
                FakeLook::Smooth => {
                    "Goes softly from side to side. Games that change to pixel art while they \
                     run have pictures for it too."
                }
                FakeLook::PixelArt => "Few colors and large pixels, from all around.",
                FakeLook::OldGames => {
                    "Pixel art from few sides. It changes at once and gets larger in steps, as in \
                     games before there were 3D models."
                }
            },
        );
        ui.add_space(12.0);
        heading(ui, "Size of the pictures");
        widgets::group(ui, |ui| {
            for sharpness in Sharpness::ALL {
                let text = sharpness.label();
                let button = Tool::new("", "").text(text).wide(third);
                let on = whole.sharpness == sharpness;
                let button = button.enabled(!working).on(on).show(ui);
                spots.push((format!("size {}", text.to_lowercase()), button.rect));
                if button.clicked() {
                    whole.sharpness = sharpness;
                }
            }
        });
        ui.add_space(3.0);
        quiet(
            ui,
            match whole.sharpness {
                Sharpness::Small => "For small or far things. Takes the least memory.",
                Sharpness::Medium => "Sharp enough for most games.",
                Sharpness::Large => "For things that come close to the camera.",
            },
        );
    });
    ui.add_space(14.0);
    let (cost, problems) = (whole.cost, whole.problems.clone());
    let expected = whole.expected();
    workspace.spots.extend(spots);
    costs(ui, workspace, cost, expected);
    if !problems.is_empty() {
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.label(widgets::label(
                icons::WARNING,
                WARN,
                "Not everything worked",
            ));
            for problem in &problems {
                quiet(ui, problem);
            }
        });
    }
    ui.add_space(8.0);
    quiet(
        ui,
        "The objects stay in the scene with their scripts, physics and animations. Only what one \
         sees changes, so you can go back at any time.",
    );
}

fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::new()
        .fill(SIDEBAR)
        .corner_radius(RADIUS)
        .inner_margin(12);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        content(ui);
    });
}

fn costs(ui: &mut Ui, workspace: &mut Workspace, cost: [Option<Cost>; 2], expected: u64) {
    let has_fakes = workspace.has_fakes();
    card(ui, |ui| {
        table(ui, cost, expected);
        if expected > HEAVY {
            ui.add_space(3.0);
            quiet(
                ui,
                "The pictures are a lot for phones and browsers. Smaller ones, or fewer kinds of \
                 things, take less memory.",
            );
        }
        ui.add_space(6.0);
        if !has_fakes {
            quiet(ui, "For the picture that the scene view shows now.");
            return;
        }
        let shown = workspace.shows_fake_3d();
        let half = (ui.available_width() - 4.0) * 0.5 - 2.0;
        widgets::group(ui, |ui| {
            for (on, text) in [(false, "3D"), (true, "Fake 3D")] {
                let hint = "Shows the scene behind this window like this";
                let button = Tool::new("", hint).text(text).wide(half).on(shown == on);
                let button = button.show(ui);
                workspace.spots.push((format!("show {text}"), button.rect));
                if button.clicked() {
                    workspace.show_fake_3d(on);
                }
            }
        });
        if cost.iter().any(Option::is_none) {
            ui.add_space(3.0);
            quiet(ui, "Show both once to compare them.");
        }
    });
}

fn table(ui: &mut Ui, cost: [Option<Cost>; 2], expected: u64) {
    let width = ui.available_width();
    let columns = [0.0, 0.66, 1.0].map(|part| part * width);
    let mut row = |cells: [(&str, Color32, egui::FontId); 3], height: f32| {
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        for (index, (text, color, font)) in cells.into_iter().enumerate() {
            let at = pos2(rect.left() + columns[index], rect.center().y);
            let align = match index {
                0 => Align2::LEFT_CENTER,
                _ => Align2::RIGHT_CENTER,
            };
            ui.painter().text(at, align, text, font, color);
        }
        rect
    };
    let head = row(
        [
            ("Cost to draw", TEXT, medium(BODY)),
            ("3D", WEAK, font(SMALL)),
            ("Fake 3D", WEAK, font(SMALL)),
        ],
        24.0,
    );
    type Read = fn(&Cost) -> String;
    let lines: [(&str, Read); 3] = [
        ("Triangles", |cost| grouped(cost.triangles as usize)),
        ("Draw calls", |cost| grouped(cost.draws as usize)),
        ("Images", |cost| {
            format!("{:.1} MB", cost.images as f64 / (1024.0 * 1024.0))
        }),
    ];
    for (name, read) in lines {
        let [before, mut after] = cost.map(|cost| cost.as_ref().map_or("–".into(), read));
        if let ("Images", [Some(now), None]) = (name, cost) {
            after = format!("about {} MB", (now.images + expected).div_ceil(1024 * 1024));
        }
        row(
            [
                (name, WEAK, font(BODY)),
                (&before, TEXT, font(BODY)),
                (&after, TEXT, medium(BODY)),
            ],
            25.0,
        );
    }
    let line = Stroke::new(1.0, LINE);
    ui.painter().hline(head.x_range(), head.bottom(), line);
}

// --------------------------------------------------------------------- the buttons

fn foot(ui: &mut Ui, workspace: &mut Workspace, narrow: bool) -> bool {
    let mut open = true;
    let Some(whole) = workspace.fake_scene() else {
        return false;
    };
    let (working, (done, all)) = (whole.is_working(), whole.progress());
    let has_fakes = workspace.has_fakes();
    ui.horizontal(|ui| {
        if working {
            let stop = widgets::secondary(ui, icons::STOP, "Stop");
            workspace.spots.push(("stop".into(), stop.rect));
            if stop.clicked() {
                workspace.stop_fake_scene();
            }
            let part = workspace.sprites.progress();
            let part = part.map_or(0.0, |(done, all)| done as f32 / all.max(1) as f32);
            let whole = (done as f32 + part) / all.max(1) as f32;
            let text = format!("Taking pictures: {} of {all}", (done + 1).min(all));
            let bar = egui::ProgressBar::new(whole)
                .text(text)
                .desired_width(ui.available_width());
            ui.add(bar);
            return;
        }
        let text = match has_fakes {
            true => "Make again",
            false => "Turn into fake 3D",
        };
        let button = widgets::primary(ui, icons::CARDS, text, all > 0);
        workspace.spots.push(("make".into(), button.rect));
        if button.clicked() {
            if let Err(problem) = workspace.start_fake_scene() {
                workspace.say(problem);
            }
        }
        if has_fakes {
            let back = widgets::side_button(ui, icons::CUBE, "Back to 3D", narrow);
            workspace.spots.push(("back".into(), back.rect));
            if back.clicked() {
                let count = workspace.remove_fakes();
                workspace.say(match count {
                    1 => "1 object is 3D again".into(),
                    count => format!("{count} objects are 3D again"),
                });
            }
        }
        if widgets::secondary(ui, "", "Close").clicked() {
            open = false;
        }
    });
    open
}
