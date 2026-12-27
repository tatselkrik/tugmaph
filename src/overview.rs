use super::{directory::cell, hiring::STAGES, shell::link, *};

fn metrics(p: &Painter, r: Rect, app: &TugmaPh, counts: &[usize; 5]) {
    let w = (r.width() - 45.) / 4.;
    let n = app.directory.rows.iter().filter(|a| !a.archived).count();
    let openings = app.hiring.jobs.iter().filter(|j| !j.closed).count();
    for (i, (title, value, glyph, tone, note)) in [
        ("Open roles", openings, Icon::Bag, TEAL, "Recruiting"),
        ("Applicants", n, Icon::People, BLUE, "Active"),
        ("Interview", counts[2], Icon::Calendar, PURPLE, "In stage"),
        ("Offers", counts[3], Icon::Mail, GOLD, "In stage"),
    ]
    .iter()
    .enumerate()
    {
        let x = r.left() + i as f32 * (w + 15.);
        let y = r.top();
        panel(p, area(x, y, w, 112.));
        tile(p, x + 33., y + 33., *glyph, *tone);
        strong(p, x + 60., y + 32., title, 14.5, BODY);
        strong(p, x + 18., y + 78., &value.to_string(), 33., INK);
        if w > 180. && *value < 10000 {
            pill(p, x + w - 111., y + 78., note, *tone);
        }
    }
}
// Each strip joins adjacent stage heights with a smooth transition.
fn funnel(p: &Painter, r: Rect, counts: &[usize; 5]) {
    let w = r.width() / 5.;
    let height =
        |i: usize| 7. + 34. * counts[i] as f32 / (*counts.iter().max().unwrap()).max(1) as f32;
    for (i, (title, t)) in STAGES[..5].iter().enumerate() {
        let n = counts[i];
        let x = r.left() + w * i as f32;
        let cy = r.bottom() - 44.;
        let mut mesh = Mesh::default();
        for j in 0..=48 {
            let u = j as f32 / 48.;
            let f = (u - 0.5) * std::f32::consts::PI;
            let next = if u < 0.5 {
                i.saturating_sub(1)
            } else {
                (i + 1).min(4)
            };
            let h = height(i) + (height(next) - height(i)) * (1. - f.cos()) * 0.5;
            let a = x + 1.5 + u * (w - 3.);
            mesh.colored_vertex(pos2(a, cy - h), t.2);
            mesh.colored_vertex(pos2(a, cy + h), t.2.gamma_multiply(0.55));
            let b = j * 2;
            if j > 0 {
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b, b - 1, b + 1);
            }
        }
        p.add(Shape::mesh(mesh));
        let center = x + w / 2.;
        mid(p, center, r.top() + 12., title, 13., DIM);
        mid(p, center, r.top() + 40., &n.to_string(), 23., INK);
        if i != 4 {
            line(
                p,
                pos2(x + w, r.top() + 6.),
                pos2(x + w, r.top() + 52.),
                EDGE,
            );
        }
    }
}

impl TugmaPh {
    fn section(&mut self, ui: &Ui, r: Rect, title: &str, target: Page) {
        let p = ui.painter();
        panel(p, r);
        strong(p, r.left() + 21., r.top() + 27., title, 17.5, INK);
        let b = area(r.right() - 95., r.top() + 12., 80., 30.);
        let resp = link(ui, b, ("view", target), target.title());
        if resp.hovered() {
            fill(p, b, 6, TEAL.1)
        }
        if resp.clicked() {
            self.page = target;
        }
        right(p, r.right() - 41., b.center().y, "View all", 13., GREEN);
        icon(
            p,
            Icon::Arrow,
            r.right() - 26.,
            b.center().y + 1.,
            15.,
            GREEN,
        );
    }
    pub fn dashboard(&mut self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        let x = r.left();
        let y = r.top();
        let w = r.width();

        if let Some(e) = self.hiring.error {
            label(p, x, y + 40., e, 14., ROSE.0);
            if resume::button(ui, area(x, y + 78., 120., 40.), "Retry", true) {
                self.hiring.refresh(&mut self.directory)
            }
            return;
        }
        let counts =
            std::array::from_fn(|i| self.hiring.apps.iter().filter(|a| a.stage == i).count());
        metrics(p, r, self, &counts);
        let split = (w * 0.35).max(270.);
        let left = area(x, y + 129., w - 17. - split, 224.);
        let side = area(r.right() - split, left.top(), split, left.height());
        self.section(ui, left, "Hiring pipeline", Pipeline);
        if counts.iter().sum::<usize>() == 0 {
            mid(
                p,
                left.center().x,
                left.center().y,
                "No current applications",
                15.,
                DIM,
            );
        } else {
            funnel(
                p,
                area(x + 18., left.top() + 55., left.width() - 36., 150.),
                &counts,
            );
        }
        self.section(ui, side, "Open roles", Jobs);
        let mut jobs = self.hiring.jobs.iter().filter(|j| !j.closed).peekable();
        if jobs.peek().is_none() {
            mid(
                p,
                side.center().x,
                side.center().y,
                "No open jobs",
                15.,
                DIM,
            );
        }
        for (i, j) in jobs.take(3).enumerate() {
            let cy = side.top() + 76. + 55. * i as f32;
            let n = self
                .hiring
                .apps
                .iter()
                .filter(|a| a.job == j.key.id)
                .count();
            fill(
                p,
                area(side.left() + 21., cy - 17., 4., 34.),
                2,
                [TEAL, BLUE, PURPLE][i].2,
            );
            cell(
                p,
                side.left() + 39.,
                cy - 11.,
                split - 96.,
                &j.details.title,
                true,
            );
            cell(
                p,
                side.left() + 39.,
                cy + 11.,
                split - 96.,
                &j.details.location,
                false,
            );
            right(p, side.right() - 22., cy, &n.to_string(), 15., GREEN);
        }
        let recent = area(x, y + 370., w, 278.);
        self.section(ui, recent, "Recent applicants", Applicants);
        let cols = [22., w * 0.30, w * 0.55, w * 0.75, w - 112.];
        fill(p, area(x + 1., recent.top() + 54., w - 2., 34.), 0, BG);
        for (i, title) in ["Applicant", "Latest role", "Stage", "Résumé", "Updated"]
            .iter()
            .enumerate()
        {
            strong(p, x + cols[i], recent.top() + 70., title, 13., DIM);
        }
        if self.directory.rows.iter().all(|e| e.archived) {
            mid(
                p,
                recent.center().x,
                recent.top() + 170.,
                "Import a résumé and save the profile to get started.",
                15.,
                DIM,
            );
        }
        for (i, row) in self
            .directory
            .rows
            .iter()
            .filter(|e| !e.archived)
            .take(4)
            .enumerate()
        {
            let y = recent.top() + 111. + i as f32 * 46.;
            let a = self.hiring.apps.iter().find(|a| a.person == row.key.id);
            let name = &row.profile.values[0];
            let initials: String = name
                .split_whitespace()
                .take(2)
                .filter_map(|s| s.chars().next())
                .collect();
            avatar(p, x + 39., y, &initials, [TEAL, BLUE, PURPLE, GOLD][i]);
            cell(p, x + 68., y, cols[1] - 80., name, true);
            let title = a
                .and_then(|ap| self.hiring.jobs.iter().find(|j| j.key.id == ap.job))
                .map_or("Unassigned", |j| j.details.title.as_str());
            cell(p, x + cols[1], y, cols[2] - cols[1] - 12., title, false);
            if let Some(a) = a {
                let (title, t) = STAGES[a.stage];
                pill(p, x + cols[2], y, title, t);
            } else {
                label(p, x + cols[2], y, "—", 14., DIM)
            }
            label(
                p,
                x + cols[3],
                y,
                &row.profile.ext.to_uppercase(),
                14.,
                BODY,
            );
            label(p, x + cols[4], y, &row.updated, 13., DIM);
            if i < 3 {
                rule(p, x + 22., y + 23., w - 44.)
            }
        }
    }
}
