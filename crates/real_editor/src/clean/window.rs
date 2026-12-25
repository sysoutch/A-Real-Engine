//! The window that cleans up a model or objects. It works on the result while
//! one chooses, so the numbers are there before anything is changed.

use egui::{vec2, Align, Color32, DragValue, Layout, Rect, RichText, Sense, Stroke, Ui};
use real_engine::clean::{Amount, CleanUp, Report};

use super::plan::Plan;
use super::{grouped, reasons, Cleaning, Target};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

const LARGEST: egui::Vec2 = vec2(860.0, 510.0);
const AROUND: egui::Vec2 = vec2(72.0, 84.0);
/// Below this width, everything is in one column.
const SIDE_BY_SIDE: f32 = 640.0;

const LIGHT: &str =
    "Looks the same with few triangles. Parts are cut and joined where they meet, unless \
     that needs many more triangles.";
const EXACT: &str =
    "Every cut is made, however small, and only the outside is left, without gaps. For 3D \
     printing, for melting, and for work in other programs. It often has more triangles.";

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace, cleaning: &mut Cleaning) -> bool {
    cleaning.follow(&workspace.live.app.world);
    if !cleaning.is_settled() {
        ui.ctx().request_repaint();
    }
    let room = ui.ctx().content_rect().size() - AROUND;
    let size = room.min(LARGEST).max(vec2(260.0, 200.0));
    ui.set_width(size.x);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut open = true;
    let inside = egui::UiBuilder::new().max_rect(rect);
    ui.scope_builder(inside, |ui| {
        ui.set_clip_rect(rect.expand(4.0));
        open = page(ui, workspace, cleaning);
    });
    open
}

fn page(ui: &mut Ui, workspace: &mut Workspace, cleaning: &mut Cleaning) -> bool {
    let mut open = head(ui, cleaning);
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
        if let Err(problem) = &cleaning.plan {
            widgets::nothing(ui, icons::BROOM, problem);
            return;
        }
        if narrow {
            scroll("clean up").show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                result(ui, cleaning);
                ui.add_space(14.0);
                choices(ui, workspace, cleaning);
            });
            return;
        }
        let (left, right) = above.split_left_right_at_fraction(0.5);
        ui.scope_builder(inside(left.with_max_x(left.right() - 12.0)), |ui| {
            scroll("choices").show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                choices(ui, workspace, cleaning);
            });
        });
        ui.scope_builder(inside(right.with_min_x(right.left() + 12.0)), |ui| {
            scroll("result").show(ui, |ui| result(ui, cleaning));
        });
    });
    ui.scope_builder(inside(below.with_min_y(below.top() + 12.0)), |ui| {
        open &= foot(ui, workspace, cleaning);
    });
    open
}

fn head(ui: &mut Ui, cleaning: &Cleaning) -> bool {
    let mut open = true;
    ui.horizontal(|ui| {
        widgets::badge(ui, icons::BROOM, CYAN, 34.0);
        let width = ui.available_width() - 40.0;
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(widgets::line(ui, "Clean up", medium(18.0), width));
            let what = match &cleaning.subject.target {
                Target::File(name) => name.clone(),
                Target::Objects(ids) if ids.len() > 1 => {
                    format!("{} objects, which become one", ids.len())
                }
                Target::Objects(_) => format!("The object {}", cleaning.subject.name),
            };
            let what = RichText::new(what).font(font(11.5)).color(WEAK);
            ui.add(egui::Label::new(what).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            open = !Tool::new(icons::X, "Close").color(WEAK).show(ui).clicked();
        });
    });
    open
}

// ------------------------------------------------------------------- the choices

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(medium(BODY)));
    ui.add_space(3.0);
}

fn quiet(ui: &mut Ui, text: &str) {
    let text = RichText::new(text).size(SMALL).color(WEAK);
    ui.add(egui::Label::new(text).wrap());
}

/// A hint that fits into small windows too.
fn explain(response: egui::Response, hint: &str) {
    response.on_hover_ui(|ui| {
        ui.set_max_width(260.0);
        ui.add(egui::Label::new(hint).wrap());
    });
}

/// Whether these are the choices for what a preset is for.
fn looks_like(options: &CleanUp, preset: &CleanUp) -> bool {
    let what = |of: &CleanUp| (of.cut, of.edges, of.spare);
    what(options) == what(preset)
}

fn choices(ui: &mut Ui, workspace: &mut Workspace, cleaning: &mut Cleaning) {
    ui.spacing_mut().item_spacing.y = 3.0;
    let options = &mut cleaning.choices.options;
    heading(ui, "What is it for?");
    let half = (ui.available_width() - 4.0) * 0.5 - 2.0;
    widgets::group(ui, |ui| {
        for (preset, icon, text) in [
            (CleanUp::light(), icons::GAME_CONTROLLER, "A game"),
            (CleanUp::exact(), icons::CUBE, "One closed shape"),
        ] {
            let on = looks_like(options, &preset);
            let button = Tool::new(icon, text).text(text).wide(half).on(on).show(ui);
            workspace.spots.push((text.to_lowercase(), button.rect));
            if button.clicked() {
                (options.cut, options.edges) = (preset.cut, preset.edges);
                options.spare = preset.spare;
                options.inner |= preset.cut;
            }
        }
    });
    ui.add_space(4.0);
    if looks_like(options, &CleanUp::light()) {
        quiet(ui, LIGHT);
    } else if looks_like(options, &CleanUp::exact()) {
        quiet(ui, EXACT);
    } else {
        quiet(ui, "Chosen by hand below.");
    }
    ui.add_space(14.0);
    heading(ui, "What to do");
    for (name, on, text, hint) in [
        (
            "inner",
            &mut options.inner,
            "Take out what nobody can see",
            "Faces inside of other parts. Those that only end inside get shorter. What shows \
             through glass, holes and open sides stays.",
        ),
        (
            "join",
            &mut options.join,
            "One mesh for each material",
            "Each mesh is one call to the graphics card, so fewer are quicker.",
        ),
        (
            "plain",
            &mut options.plain,
            "Share more corners",
            "Forgets where a picture would lie on parts that have none. Leave it off if you want \
             to put a texture on them later.",
        ),
        (
            "cut",
            &mut options.cut,
            "Cut where parts cross",
            "Faces end where they meet, and join there. Without it they only get shorter, which \
             needs the fewest triangles.",
        ),
        (
            "edges",
            &mut options.edges,
            "Close gaps along edges",
            "Where a corner of one part lies on an edge of another, tiny gaps can flicker.",
        ),
        (
            "turn",
            &mut options.turn,
            "Turn what is inside out",
            "Closed parts whose faces look inwards, so that they seem hollow.",
        ),
    ] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let check = widgets::check(ui, on);
            let words = egui::Label::new(text)
                .sense(Sense::click())
                .selectable(false);
            let words = ui.add(words);
            if words.clicked() {
                *on = !*on;
            }
            workspace.spots.push((name.into(), check.rect));
            explain(check.union(words), hint);
        });
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // In millimeters, because sensible values are that small.
        let mut weld = options.weld * 1000.0;
        let field = DragValue::new(&mut weld)
            .speed(0.05)
            .range(0.0..=1000.0)
            .max_decimals(2)
            .custom_formatter(|value, _| match value {
                0.0 => "Automatic".into(),
                value => format!("{value:.2} mm"),
            })
            .custom_parser(|text| text.trim().trim_end_matches("mm").trim().parse().ok());
        let hint = "Corners this close to each other become one. Zero finds a distance that suits \
                    the size of the model.";
        explain(ui.label("Join corners closer than"), hint);
        let field = ui.add_sized(vec2(96.0, 26.0), field);
        workspace.spots.push(("weld".into(), field.rect));
        if field.changed() {
            options.weld = weld / 1000.0;
        }
    });
    ui.add_space(14.0);
    let uses = match &cleaning.subject.target {
        Target::File(name) => Some((name.clone(), workspace.made_from(name).len())),
        Target::Objects(_) => None,
    };
    let (text, below) = match &uses {
        None => (
            "Keep the original as a prefab".to_string(),
            "Undo brings the objects back too.".to_string(),
        ),
        Some((name, count)) => {
            let objects = match count {
                1 => "1 object of this scene is made from it.".into(),
                count => format!("{count} objects of this scene are made from it."),
            };
            (
                "Use the clean version in this scene".into(),
                format!("{objects} {} stays as it is.", file_label(name)),
            )
        }
    };
    heading(ui, "Afterwards");
    if matches!(uses, Some((_, 0))) {
        quiet(
            ui,
            "You find the clean version among the prefabs. The model itself stays as it is.",
        );
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let also = &mut cleaning.choices.also;
        let check = widgets::check(ui, also);
        workspace.spots.push(("also".into(), check.rect));
        let words = egui::Label::new(text)
            .sense(Sense::click())
            .selectable(false);
        if ui.add(words).clicked() {
            *also = !*also;
        }
    });
    quiet(ui, &below);
}

// ----------------------------------------------------------------- what comes out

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

fn result(ui: &mut Ui, cleaning: &Cleaning) {
    let Ok(plan) = &cleaning.plan else {
        return;
    };
    // While the next result is on its way, the last one stays, but paler.
    let fresh = cleaning.result();
    let last = cleaning.ready.as_ref().map(|(_, result)| result);
    match fresh.or(last) {
        Some(Err(problem)) => {
            card(ui, |ui| {
                ui.label(widgets::label(icons::WARNING, ERROR, "This does not work"));
                quiet(ui, problem);
            });
            return;
        }
        Some(Ok(cleaned)) => {
            card(ui, |ui| {
                if fresh.is_none() {
                    ui.multiply_opacity(0.45);
                }
                table(ui, "The model", &cleaned.full);
                if let Some(low) = &cleaned.low {
                    ui.add_space(12.0);
                    table(ui, "Its low-poly version", low);
                }
            });
            ui.add_space(8.0);
            if fresh.is_some() {
                notes(ui, cleaning.choices.options, &cleaned.full, plan);
            } else {
                working(ui);
            }
        }
        None => working(ui),
    }
    if plan.stays.is_empty() {
        return;
    }
    ui.add_space(8.0);
    card(ui, |ui| {
        let title = "These stay objects of their own";
        ui.label(widgets::label(icons::PUSH_PIN, ACCENT, title));
        for (why, names) in reasons(&plan.stays) {
            ui.add_space(4.0);
            let more = names.len().saturating_sub(6);
            let mut text = names[..names.len() - more].join(", ");
            if more > 0 {
                text += &format!(" and {more} more");
            }
            ui.add(egui::Label::new(RichText::new(text).size(SMALL)).wrap());
            let each = if names.len() > 1 { "each " } else { "" };
            quiet(ui, &format!("{each}because {why}"));
        }
    });
}

fn working(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(RichText::new("Working out what can go…").color(WEAK));
    });
}

fn table(ui: &mut Ui, title: &str, report: &Report) {
    let width = ui.available_width();
    // The name, before, after, and how much that is.
    let columns = [0.0, 0.56, 0.80, 1.0].map(|part| part * width);
    let mut row = |cells: [(&str, Color32, egui::FontId); 4], height: f32| {
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        for (index, (text, color, font)) in cells.into_iter().enumerate() {
            let at = egui::pos2(rect.left() + columns[index], rect.center().y);
            let align = match index {
                0 => egui::Align2::LEFT_CENTER,
                _ => egui::Align2::RIGHT_CENTER,
            };
            ui.painter().text(at, align, text, font, color);
        }
        rect
    };
    let small = || font(SMALL);
    let head = row(
        [
            (title, TEXT, medium(BODY)),
            ("Before", WEAK, small()),
            ("After", WEAK, small()),
            ("", WEAK, small()),
        ],
        24.0,
    );
    let numbers = |amount: Amount| [amount.triangles, amount.vertices, amount.draws];
    let (before, after) = (numbers(report.before), numbers(report.after));
    for (index, name) in ["Triangles", "Vertices", "Draw calls"]
        .into_iter()
        .enumerate()
    {
        let (was, is) = (before[index], after[index]);
        let (part, color) = change(was, is);
        let line = [
            (name, WEAK, font(BODY)),
            (&*grouped(was), WEAK, font(BODY)),
            (&*grouped(is), TEXT, medium(BODY)),
            (&*part, color, medium(SMALL)),
        ];
        row(line, 25.0);
    }
    let line = Stroke::new(1.0, LINE);
    ui.painter().hline(head.x_range(), head.bottom(), line);
}

/// How much less or more it is.
fn change(was: usize, is: usize) -> (String, Color32) {
    if was == is {
        return ("same".into(), FAINT);
    }
    let part = (is as f64 / was.max(1) as f64 - 1.0) * 100.0;
    let text = match part.abs() {
        part if part < 1.0 => "<1 %".into(),
        _ => format!("{part:+.0} %").replace('-', "\u{2212}"),
    };
    (text, if is < was { GOOD } else { WARN })
}

fn notes(ui: &mut Ui, options: CleanUp, report: &Report, plan: &Plan) {
    let mut note = |icon: &str, color: Color32, text: String| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            // In the middle of the first line, however many there are.
            let line = ui.fonts_mut(|fonts| fonts.row_height(&font(SMALL)));
            let (place, _) = ui.allocate_exact_size(vec2(16.0, line), Sense::hover());
            let middle = egui::Align2::CENTER_CENTER;
            ui.painter()
                .text(place.center(), middle, icon, solid(16.0), color);
            ui.add(egui::Label::new(RichText::new(text).size(SMALL)).wrap());
        });
    };
    let Report { before, after, .. } = *report;
    let same = after.triangles >= before.triangles
        && after.vertices >= before.vertices
        && after.draws >= before.draws;
    if same && !options.cut {
        let text = "It is clean already: nothing gets less.";
        note(icons::INFO, ACCENT, text.into());
    } else if !options.cut
        && after.draws == before.draws
        && after.triangles * 50 > before.triangles * 49
        && after.vertices * 50 > before.vertices * 49
    {
        let text = "It is almost clean already, so there is little to gain.";
        note(icons::INFO, ACCENT, text.into());
    }
    if report.buried > 0 {
        let text = format!("{} triangles were inside", grouped(report.buried));
        note(icons::EYE_SLASH, GOOD, text);
    }
    if report.shortened > 0 {
        let text = format!(
            "{} triangles got shorter, because they went on inside",
            grouped(report.shortened)
        );
        note(icons::SCISSORS, GOOD, text);
    }
    if report.left_whole {
        let text = "Some faces stay whole, because cutting needs many more triangles. \
                    \u{201c}One closed shape\u{201d} cuts them.";
        note(icons::INFO, ACCENT, text.into());
    }
    if report.useless > 0 {
        let text = format!(
            "{} triangles were doubled, empty or loose crumbs",
            grouped(report.useless)
        );
        note(icons::TRASH, GOOD, text);
    }
    if report.turned > 0 {
        let text = format!("{} parts were inside out", grouped(report.turned));
        note(icons::ARROWS_CLOCKWISE, GOOD, text);
    }
    if options.cut || options.edges {
        // For a game, only what is seen counts.
        let is_exact = options.spare == 0.0;
        match report.open_edges {
            0 => note(icons::CHECK_CIRCLE, GOOD, "The shape is closed".into()),
            open if is_exact => {
                let text = format!(
                    "{} edges are open. That is right for a sheet such as a leaf or a flag, and \
                     else a hole that was there before.",
                    grouped(open)
                );
                note(icons::WARNING, WARN, text);
            }
            _ => {}
        }
    }
    if plan.solid > 0 {
        let text = match plan.solid {
            1 => "1 object stays without a mesh, to be as solid as before".into(),
            solid => format!("{solid} objects stay without a mesh, to be as solid as before"),
        };
        note(icons::BOUNDING_BOX, GREEN, text);
    }
    if plan.copies && options.join {
        let text =
            "These are mostly copies of the same mesh, which are drawn together already. As \
                    one mesh they take more memory. A single copy, cleaned up and used often, is \
                    better.";
        note(icons::WARNING, WARN, text.into());
    }
}

// -------------------------------------------------------------------- the buttons

fn foot(ui: &mut Ui, workspace: &mut Workspace, cleaning: &mut Cleaning) -> bool {
    let mut open = true;
    if cleaning.plan.is_err() {
        return !widgets::secondary(ui, "", "Close").clicked();
    }
    ui.horizontal(|ui| {
        let ready = matches!(cleaning.result(), Some(Ok(_)));
        let button = widgets::primary(ui, icons::BROOM, "Clean up", ready);
        workspace.spots.push(("clean up now".into(), button.rect));
        if widgets::secondary(ui, "", "Cancel").clicked() {
            open = false;
        }
        if let Some(problem) = &cleaning.problem {
            widgets::status(ui, icons::WARNING, ERROR, problem, problem);
        }
        if !button.clicked() {
            return;
        }
        let (Ok(plan), Some(Ok(cleaned))) = (&cleaning.plan, cleaning.result()) else {
            return;
        };
        let (plan, cleaned) = (plan.clone(), cleaned.clone());
        let also = cleaning.choices.also;
        match workspace.use_cleaned(&cleaning.subject, &plan, &cleaned, also) {
            Ok(_) => open = false,
            Err(problem) => {
                log::error!("could not clean up: {problem}");
                cleaning.problem = Some(problem);
            }
        }
    });
    open
}
