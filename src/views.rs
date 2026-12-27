use super::*;
pub fn settings(p: &Painter, r: Rect) {
    let x = r.left();
    let y = r.top();
    let w = r.width();
    for (j, heading) in ["Résumé processing", "Workspace"].iter().enumerate() {
        let top = y + j as f32 * 257.;
        panel(p, area(x, top, w, 236.));
        strong(p, x + 24., top + 30., heading, 18., INK);
        for (i, (glyph, name, text, value)) in [
            [
                (
                    Icon::Monitor,
                    "Offline parsing",
                    "Save reviewed profiles and résumés under your Windows account.",
                    "On",
                ),
                (
                    Icon::Cloud,
                    "Cloud assistance",
                    "Optional in a future version. No documents are sent.",
                    "Off",
                ),
            ],
            [
                (
                    Icon::File,
                    "Profile storage",
                    "Protected under the current Windows account",
                    "Local",
                ),
                (
                    Icon::Clock,
                    "Time zone",
                    "Philippine Standard Time",
                    "UTC+8",
                ),
            ],
        ][j]
            .iter()
            .enumerate()
        {
            let cy = top + 101. + i as f32 * 88.;
            rule(p, x + 24., cy - 44., w - 48.);
            tile(
                p,
                x + 43.,
                cy,
                *glyph,
                if *value == "Off" { BLUE } else { TEAL },
            );
            strong(p, x + 78., cy - 11., name, 15.5, INK);
            label(p, x + 78., cy + 12., text, 14., DIM);
            if *value == "Off" {
                right(p, r.right() - 78., cy, value, 14., DIM);
                fill(
                    p,
                    area(r.right() - 65., cy - 11., 40., 22.),
                    11,
                    c(0xb6c5c2),
                );
                dot(p, r.right() - 54., cy, 8., PAPER);
            } else {
                right(p, r.right() - 25., cy, value, 14., GREEN);
            }
        }
    }
    label(
        p,
        x,
        y + 529.,
        concat!(
            "TugmaPH   ·   v",
            env!("CARGO_PKG_VERSION"),
            "   ·   Local applicant directory"
        ),
        13.,
        DIM,
    );
}
