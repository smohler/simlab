use super::curves::CurvePoint;
use plotters::coord::types::RangedCoordf64;
use plotters::prelude::*;
use std::path::Path;

type Curves<'a> = &'a [(f64, Vec<CurvePoint>)];
type Chart<'a, DB> = ChartContext<'a, DB, Cartesian2d<RangedCoordf64, RangedCoordf64>>;

pub fn plot_curves(curves: Curves, name: &str, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if curves.is_empty() { return Err("Empty data".into()); }
    let root = SVGBackend::new(path, (900, 600)).into_drawing_area();
    root.fill(&WHITE)?;
    render(&root, curves, name)?;
    root.present()?;
    Ok(())
}

fn render(
    root: &DrawingArea<SVGBackend, plotters::coord::Shift>,
    curves: Curves,
    name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let (x_min, x_max) = x_bounds(curves);
    let caption = format!("Efficiency & Utilization vs Instruments (varying {})", name);
    let mut chart = ChartBuilder::on(root)
        .caption(caption, ("sans-serif", 24))
        .margin(15).x_label_area_size(40).y_label_area_size(50)
        .build_cartesian_2d(x_min..x_max, 0f64..105f64)?;
    chart.configure_mesh().x_desc("Total Instruments").y_desc("Percentage (%)").draw()?;
    draw_all(&mut chart, curves, name)?;
    chart.configure_series_labels().background_style(WHITE.mix(0.9)).border_style(BLACK).draw()?;
    Ok(())
}

fn x_bounds(curves: Curves) -> (f64, f64) {
    let xs: Vec<f64> = curves.iter()
        .flat_map(|(_, c)| c.iter().map(|p| p.total_instruments as f64))
        .collect();
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (min, max)
}

fn draw_all<DB: DrawingBackend>(
    chart: &mut Chart<DB>,
    curves: Curves,
    name: &str,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    for (i, (val, curve)) in curves.iter().enumerate() {
        draw_pair(chart, curve, color(i), &label(name, *val))?;
    }
    Ok(())
}

fn draw_pair<'a, DB: DrawingBackend>(
    chart: &mut Chart<'a, DB>,
    curve: &[CurvePoint],
    c: RGBColor,
    lbl: &str,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    let exec: Vec<(f64, f64)> = curve.iter().map(|p| (p.total_instruments as f64, p.exec_eff)).collect();
    let util: Vec<(f64, f64)> = curve.iter().map(|p| (p.total_instruments as f64, p.fac_util)).collect();
    draw_solid(chart, exec, c, &format!("{} exec", lbl))?;
    draw_dashed(chart, util, c, &format!("{} util", lbl))?;
    Ok(())
}

fn draw_solid<'a, DB: DrawingBackend>(
    chart: &mut Chart<'a, DB>,
    pts: Vec<(f64, f64)>,
    c: RGBColor,
    lbl: &str,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    chart.draw_series(LineSeries::new(pts.clone(), c.stroke_width(3)))?
        .label(lbl).legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], c.stroke_width(3)));
    chart.draw_series(PointSeries::of_element(pts, 4, &c, &|p, s, st| Circle::new(p, s, st.filled())))?;
    Ok(())
}

fn draw_dashed<'a, DB: DrawingBackend>(
    chart: &mut Chart<'a, DB>,
    pts: Vec<(f64, f64)>,
    c: RGBColor,
    lbl: &str,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    for seg in pts.windows(2) {
        for dash in dash_segments(seg[0], seg[1]) {
            chart.draw_series(std::iter::once(PathElement::new(dash, c.stroke_width(2))))?;
        }
    }
    chart.draw_series(LineSeries::new(Vec::<(f64, f64)>::new(), c.stroke_width(2)))?
        .label(lbl).legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], c.stroke_width(2)));
    Ok(())
}

/// Split the line a→b into evenly spaced short dashes (on/off), so the curve
/// reads as dashed regardless of how far apart the data points are.
fn dash_segments(a: (f64, f64), b: (f64, f64)) -> Vec<Vec<(f64, f64)>> {
    const DASHES: usize = 8;
    (0..DASHES).step_by(2).map(|i| {
        let t0 = i as f64 / DASHES as f64;
        let t1 = (i + 1) as f64 / DASHES as f64;
        vec![lerp(a, b, t0), lerp(a, b, t1)]
    }).collect()
}

fn lerp(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn label(name: &str, val: f64) -> String {
    format!("{}={:.2}", name, val)
}

fn color(i: usize) -> RGBColor {
    let palette = [
        RGBColor(0, 0, 255), RGBColor(255, 0, 0), RGBColor(0, 200, 0),
        RGBColor(255, 128, 0), RGBColor(128, 0, 255), RGBColor(0, 200, 200),
    ];
    palette[i % palette.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<(f64, Vec<CurvePoint>)> {
        vec![(1.0, vec![
            CurvePoint { total_instruments: 50, exec_eff: 80.0, fac_util: 60.0 },
            CurvePoint { total_instruments: 100, exec_eff: 85.0, fac_util: 55.0 },
        ])]
    }

    #[test]
    fn empty_is_err() {
        let path = Path::new("/tmp/curves_empty_test.svg");
        assert!(plot_curves(&[], "x", path).is_err());
    }

    #[test]
    fn x_bounds_spans_data() {
        let (lo, hi) = x_bounds(&sample());
        assert_eq!(lo, 50.0);
        assert_eq!(hi, 100.0);
    }

    #[test]
    fn colors_differ() {
        assert_ne!(color(0), color(1));
    }

    #[test]
    fn writes_svg() {
        let path = Path::new("/tmp/curves_write_test.svg");
        assert!(plot_curves(&sample(), "samples", path).is_ok());
        assert!(path.exists());
    }
}
