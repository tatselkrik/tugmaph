//! Offscreen egui frames from the application itself, using the fictional directory.
use super::*;
#[test]
#[ignore = "Copy this preview test beside the reader to render the illustrated guide"]
fn release_frames() {
    std::fs::create_dir_all("work/frames").unwrap();
    for (page, mode) in [
        (Overview, "overview"),
        (Applicants, "applicants"),
        (Applicants, "archive"),
        (Applicants, "compact-archive"),
        (Applicants, "hidden"),
        (Applicants, "compact-zoom"),
        (Applicants, "filters"),
        (Applicants, "compare"),
        (Applicants, "compact-filters"),
        (Applicants, "compact-compare"),
        (Parser, "resume"),
        (Parser, "duplicate"),
        (Parser, "compact-duplicate"),
        (Pipeline, "pipeline"),
        (Pipeline, "screening"),
        (Interviews, "interviews"),
        (Reports, "reports"),
        (Settings, "settings"),
        (Settings, "compact-settings"),
        (Overview, "practice"),
        (Settings, "compact-practice"),
        (Pipeline, "compact-screening"),
        (Parser, "compact-parser"),
    ] {
        let (width, height) = if mode.starts_with("compact") {
            (820, 760)
        } else {
            (1280, 840)
        };
        let ctx = Context::default();
        fonts(&ctx);
        ctx.set_theme(Theme::Light);
        let mut app = TugmaPh {
            page,
            ..Default::default()
        };
        if mode.ends_with("practice") {
            app.enter_practice().unwrap();
            app.page = page;
        } else {
            app.review.preview(&mut app.directory, page);
            app.hiring
                .preview(&mut app.directory, mode.ends_with("screening"));
            app.schedule.preview(&mut app.directory);
            if page == Applicants {
                app.directory.preview_directory(mode);
            }
            if mode.ends_with("duplicate") {
                app.review.preview_duplicate(&ctx, &mut app.directory);
            }
        }
        app.hidden = mode == "hidden";
        if mode == "compact-zoom" {
            ctx.set_zoom_factor(1.25);
        }
        let mut textures = std::collections::HashMap::new();
        for pass in 0..3 {
            let scale = ctx.zoom_factor();
            let input = RawInput {
                // Allow egui dialogs to finish fading in before capture.
                time: Some(pass as f64 * 0.5),
                screen_rect: Some(area(0., 0., width as f32 / scale, height as f32 / scale)),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| app.draw(ui));
            let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
            for (id, deltas) in output.textures_delta.set.clone() {
                for delta in deltas {
                    let ImageData::Color(tex) = delta.image;
                    if let Some([x, y]) = delta.pos {
                        let target: &mut ColorImage = textures.get_mut(&id).unwrap();
                        for i in 0..tex.height() {
                            for j in 0..tex.width() {
                                target[(x + j, y + i)] = tex[(j, i)]
                            }
                        }
                    } else {
                        textures.insert(id, (*tex).clone());
                    }
                }
            }
            if pass < 2 {
                continue;
            }
            let mut pixels = vec![255u8; width * height * 3];
            for item in primitives {
                let epaint::Primitive::Mesh(mut m) = item.primitive else {
                    continue;
                };
                let scale = output.pixels_per_point;
                for vertex in &mut m.vertices {
                    vertex.pos *= scale;
                }
                let tex = &textures[&m.texture_id];
                for indices in m.indices.chunks_exact(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| m.vertices[indices[i] as usize]);
                    let ab = b.pos - a.pos;
                    let ac = c.pos - a.pos;
                    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
                    let det = cross(ab, ac);
                    if det.abs() < 0.00001 {
                        continue;
                    }
                    let bounds = Rect::from_two_pos(a.pos, b.pos)
                        .union(Rect::from_two_pos(a.pos, c.pos))
                        .intersect(Rect::from_min_max(
                            item.clip_rect.min * scale,
                            item.clip_rect.max * scale,
                        ))
                        .intersect(area(0., 0., width as f32, height as f32));
                    for y in bounds.top() as usize..bounds.bottom().ceil() as usize {
                        for x in bounds.left() as usize..bounds.right().ceil() as usize {
                            let d = pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                            let u = cross(d, ac) / det;
                            let v = cross(ab, d) / det;
                            if u < 0. || v < 0. || u + v > 1. {
                                continue;
                            }
                            let uv = a.uv + (b.uv - a.uv) * u + (c.uv - a.uv) * v;
                            let t = tex[(
                                ((uv.x * tex.width() as f32) as usize).min(tex.width() - 1),
                                ((uv.y * tex.height() as f32) as usize).min(tex.height() - 1),
                            )];
                            let channel = |i: usize| {
                                t[i] as f32
                                    * ((1. - u - v) * a.color[i] as f32
                                        + u * b.color[i] as f32
                                        + v * c.color[i] as f32)
                                    / 255.
                            };
                            let base = (y * width + x) * 3;
                            for i in 0..3 {
                                pixels[base + i] = (channel(i)
                                    + pixels[base + i] as f32 * (1. - channel(3) / 255.))
                                    as u8;
                            }
                        }
                    }
                }
            }
            let file = std::fs::File::create(format!("work/frames/{mode}.png")).unwrap();
            let mut encoder = png::Encoder::new(file, width as u32, height as u32);
            encoder.set_color(png::ColorType::Rgb);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&pixels)
                .unwrap();
        }
    }
}
