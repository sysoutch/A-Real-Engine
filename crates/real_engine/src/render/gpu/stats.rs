//! Counts what a picture costs, for the counters of games and the editor.

use super::*;

/// What the shadow of something is drawn with. Its own look may never be shown and
/// never be made: glass has the shadow of a solid thing, and others are behind the
/// camera.
fn cast_with(draw: &Draw) -> Pipeline {
    match draw.pipeline {
        Pipeline::Mesh(look) => look.shadow().unwrap_or(draw.pipeline),
        other => other,
    }
}

impl Renderer {
    /// Whether the picture has it, or it is left out because something is not ready.
    fn is_there(&self, draw: &Draw, pipeline: Pipeline) -> bool {
        self.is_ready(pipeline) && self.group(draw, pipeline).is_some()
    }

    pub(super) fn count(&mut self, views: &[View]) -> FrameStats {
        let extra = std::mem::take(&mut self.around_stats);
        let mut stats = FrameStats {
            hidden: self.hidden.found,
            missing: self.arriving.as_ref().map_or(0, Arriving::count) as u32 + self.lacks as u32,
            preparing: self.to_warm.len() as u32 + self.pipelines.is_making_things() as u32,
            ..extra
        };
        for view in views {
            for draw in view.opaque.iter().chain(&view.blended) {
                let mesh = draw.mesh.and_then(|mesh| self.meshes.get(&mesh));
                let triangles = mesh.map_or(2, |mesh| mesh.triangles(&draw.ranges)) as u64;
                stats.in_view += triangles * draw.instances.len() as u64;
            }
            // Solid things are drawn once for the picture and once more for
            // the scene depth, and those that mirror once more. Shadows have a
            // list of their own.
            let times = 1 + view.depth as u32;
            let twice = view.shiny_twice;
            for (draw, times, shown_with) in view
                .opaque
                .iter()
                .map(|draw| (draw, times + (twice && draw.late) as u32, draw.pipeline))
                .chain(view.blended.iter().map(|draw| (draw, 1, draw.pipeline)))
                .chain(
                    view.shadow_passes
                        .iter()
                        .flat_map(|pass| &pass.casters)
                        .map(|draw| (draw, 1, cast_with(draw))),
                )
            {
                let count = draw.instances.len() as u32;
                if !self.is_there(draw, shown_with) {
                    stats.missing += count;
                }
                let mesh = draw.mesh.and_then(|mesh| self.meshes.get(&mesh));
                let triangles = mesh.map_or(2, |mesh| mesh.triangles(&draw.ranges));
                stats.draws += times * draw.ranges.len().max(1) as u32;
                stats.objects += count * times;
                stats.triangles += (triangles * count * times) as u64;
            }
            let steps = match (view.split, view.water || view.seams || view.glass) {
                (false, _) => 1 + view.seams as u32,
                (true, true) if view.opaque.iter().any(|draw| draw.late) => 3,
                (true, _) => 2,
            };
            stats.passes += steps + view.shadow_passes.len() as u32 + view.depth as u32;
            stats.draws += view
                .shadow_passes
                .iter()
                .filter(|pass| pass.from_kept)
                .count() as u32;
            stats.passes += 2 * view.occlusion as u32;
        }
        // Simpler versions share the points of the full mesh.
        stats.mesh_memory = self
            .meshes
            .iter()
            .map(|(number, mesh)| {
                let more = [&mesh.outline, &mesh.skin, &mesh.heat];
                let extras = mesh.extras.as_ref().map(|(buffer, _)| buffer);
                let more = more.into_iter().flatten().chain(extras);
                let more = more.map(wgpu::Buffer::size);
                let full = number & FULL_MESH;
                let is_step = *number != full && *number != plants_of(full);
                let points = mesh.vertices.size() + more.sum::<u64>();
                mesh.indices.bytes() + if is_step { 0 } else { points }
            })
            .sum();
        let textures = || self.images.values().map(|image| image.view.texture());
        stats.image_memory = textures().map(memory_of).sum();
        let exact: u64 = textures().map(exact_memory_of).sum();
        stats.image_memory_saved = exact.saturating_sub(stats.image_memory);
        stats
    }
}
