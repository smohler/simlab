use super::histogram::Histogram;
use plotters::prelude::*;
use plotters::coord::types::RangedCoordf64;
use std::path::Path;

type Area<'a> = DrawingArea<SVGBackend<'a>, plotters::coord::Shift>;
type Chart2d<'a, DB> = ChartContext<'a, DB, Cartesian2d<RangedCoordf64, RangedCoordf64>>;

/// One swept value's distributions: the INPUT sampling shape and the two OUTPUT
/// metrics it produced, sharing a color so panels correspond.
pub struct Series {
    pub label: String,
    pub input: Histogram,
    pub exec: Histogram,
    pub util: Histogram,
}

/// Three-panel plot with one color-coded series per swept parameter value:
/// INPUT sampling distribution | OUTPUT execution efficiency | OUTPUT utilization.
pub fn plot_dual(name: &str, series: &[Series], path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if series.iter().all(|s| s.exec.max_count == 0) {
        return Err("No outcomes to plot".into());
    }
    let root = SVGBackend::new(path, (1500, 560)).into_drawing_area();
    root.fill(&WHITE)?;
    let panels = root.split_evenly((1, 3));
    draw_panel(&panels[0], series, Panel::Input, &format!("INPUT: {} sampling distribution", name), name)?;
    draw_panel(&panels[1], series, Panel::Exec, "OUTPUT: execution efficiency", "exec efficiency %")?;
    draw_panel(&panels[2], series, Panel::Util, "OUTPUT: facility utilization", "utilization %")?;
    root.present()?;
    Ok(())
}

#[derive(Clone, Copy)]
enum Panel { Input, Exec, Util }

impl Panel {
    fn hist<'a>(&self, s: &'a Series) -> &'a Histogram {
        match self { Panel::Input => &s.input, Panel::Exec => &s.exec, Panel::Util => &s.util }
    }
}

fn draw_panel(
    area: &Area,
    series: &[Series],
    panel: Panel,
    caption: &str,
    x_desc: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let (x_lo, x_hi) = panel_x_range(series, panel);
    let y_max = panel_y_max(series, panel);
    let mut chart = ChartBuilder::on(area)
        .caption(caption, ("sans-serif", 18))
        .margin(15).x_label_area_size(40).y_label_area_size(50)
        .build_cartesian_2d(x_lo..x_hi, 0f64..y_max)?;
    chart.configure_mesh().x_desc(x_desc).y_desc("Count").draw()?;
    for (i, s) in series.iter().enumerate() {
        draw_series_bars(&mut chart, panel.hist(s), &s.label, color(i))?;
    }
    chart.configure_series_labels().background_style(WHITE.mix(0.9)).border_style(BLACK).draw()?;
    Ok(())
}

fn panel_x_range(series: &[Series], panel: Panel) -> (f64, f64) {
    let lo = series.iter().map(|s| panel.hist(s).lo).fold(f64::INFINITY, f64::min);
    let hi = series.iter().map(|s| panel.hist(s).hi).fold(f64::NEG_INFINITY, f64::max);
    if lo.is_finite() && hi.is_finite() && hi > lo { (lo, hi) } else { (0.0, 1.0) }
}

fn panel_y_max(series: &[Series], panel: Panel) -> f64 {
    let m = series.iter().map(|s| panel.hist(s).max_count).max().unwrap_or(1);
    (m as f64 * 1.1).ceil().max(1.0)
}

fn draw_series_bars<DB: DrawingBackend>(
    chart: &mut Chart2d<DB>,
    hist: &Histogram,
    label: &str,
    c: RGBColor,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    let (lo, w) = (hist.lo, hist.bin_width);
    chart.draw_series(hist.bins.iter().enumerate().map(|(i, &n)| bar(lo, i, n, w, c)))?
        .label(label.to_string())
        .legend(move |(x, y)| Rectangle::new([(x, y - 5), (x + 12, y + 5)], c.mix(0.45).filled()));
    Ok(())
}

fn bar(lo: f64, i: usize, count: usize, width: f64, c: RGBColor) -> Rectangle<(f64, f64)> {
    let x0 = lo + i as f64 * width;
    Rectangle::new([(x0, 0.0), (x0 + width, count as f64)], c.mix(0.45).filled())
}

fn color(i: usize) -> RGBColor {
    let palette = [
        RGBColor(40, 110, 200), RGBColor(210, 90, 40), RGBColor(40, 160, 80),
        RGBColor(150, 80, 200), RGBColor(200, 160, 30), RGBColor(0, 165, 175),
    ];
    palette[i % palette.len()]
}

#[cfg(test)]
mod tests {
    use super::super::histogram;
    use super::*;

    fn series(label: &str, ins: &[f64], outs: &[f64]) -> Series {
        Series {
            label: label.into(),
            input: histogram::build_ranged(ins, 1.0, 8.0),
            exec: histogram::build_ranged(outs, 60.0, 95.0),
            util: histogram::build_ranged(outs, 40.0, 70.0),
        }
    }

    #[test]
    fn dual_writes_svg() {
        let s = vec![series("alpha=2", &[2.0, 3.0], &[88.0, 90.0]),
                     series("alpha=9", &[6.0, 7.0], &[70.0, 72.0])];
        let path = Path::new("/tmp/mc_dual_multi.svg");
        assert!(plot_dual("samples", &s, path).is_ok());
        assert!(path.exists());
    }

    #[test]
    fn dual_empty_errs() {
        let s = vec![series("alpha=2", &[2.0], &[])];
        assert!(plot_dual("samples", &s, Path::new("/tmp/mc_dual_multi_empty.svg")).is_err());
    }
}
