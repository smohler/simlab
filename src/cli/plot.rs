use crate::engine;
use plotters::prelude::*;
use plotters::coord::types::RangedCoordf64;
use std::path::Path;

fn get_data_range(data: &[f64]) -> (f64, f64) {
    let min = *data.iter().min_by(|a, b| a.partial_cmp(b).unwrap()).unwrap();
    let max = *data.iter().max_by(|a, b| a.partial_cmp(b).unwrap()).unwrap();
    (min, max)
}

fn draw_all_series<DB: DrawingBackend>(
    chart: &mut ChartContext<DB, Cartesian2d<RangedCoordf64, RangedCoordf64>>,
    x: &[f64],
    exec: &[f64],
    util: &[f64],
    sys: &[f64],
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    draw_line_with_points(chart, x, exec, &BLUE, "Exec Efficiency", 3, 5)?;
    draw_line_with_points(chart, x, util, &RED, "Fac Utilization", 3, 5)?;
    draw_line_series(chart, x, sys, &GREEN, "System Efficiency", 2)?;
    Ok(())
}

fn draw_line_with_points<'a, DB: DrawingBackend>(
    chart: &mut ChartContext<'a, DB, Cartesian2d<RangedCoordf64, RangedCoordf64>>,
    x: &[f64],
    y: &[f64],
    color: &'a RGBColor,
    label: &str,
    line_width: u32,
    point_size: u32,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    chart.draw_series(LineSeries::new(x.iter().zip(y.iter()).map(|(a, b)| (*a, *b)), color.stroke_width(line_width)))?
        .label(label).legend(move |(a, b)| PathElement::new(vec![(a, b), (a + 20, b)], color.stroke_width(line_width)));
    chart.draw_series(PointSeries::of_element(x.iter().zip(y.iter()).map(|(a, b)| (*a, *b)), point_size, color, &|c, s, st| Circle::new(c, s, st.filled())))?;
    Ok(())
}

fn draw_line_series<'a, DB: DrawingBackend>(
    chart: &mut ChartContext<'a, DB, Cartesian2d<RangedCoordf64, RangedCoordf64>>,
    x: &[f64],
    y: &[f64],
    color: &'a RGBColor,
    label: &str,
    width: u32,
) -> Result<(), Box<dyn std::error::Error>> where DB::ErrorType: 'static {
    chart.draw_series(LineSeries::new(x.iter().zip(y.iter()).map(|(a, b)| (*a, *b)), color.stroke_width(width)))?
        .label(label).legend(move |(a, b)| PathElement::new(vec![(a, b), (a + 20, b)], color.stroke_width(width)));
    Ok(())
}

pub fn plot_to_file(
    grid: &[Vec<(String, f64)>],
    results: &[engine::Results],
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if grid.is_empty() || results.is_empty() { return Err("Empty data".into()); }
    render_scaling_plot(grid, results, path)
}

fn render_scaling_plot(
    grid: &[Vec<(String, f64)>],
    results: &[engine::Results],
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = SVGBackend::new(path, (800, 600)).into_drawing_area();
    root.fill(&WHITE)?;
    let (param_name, x, exec, util, sys) = extract_grid_data(grid, results);
    let (x_min, x_max) = get_data_range(&x);
    let data = (&x[..], &exec[..], &util[..], &sys[..]);
    build_and_render_scaling(&root, data, x_min, x_max, &param_name)?;
    root.present()?;
    Ok(())
}

fn build_and_render_scaling(
    root: &DrawingArea<SVGBackend, plotters::coord::Shift>,
    data: (&[f64], &[f64], &[f64], &[f64]),
    x_min: f64, x_max: f64, param_name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let (x, exec, util, sys) = data;
    let x_label = get_x_axis_label(param_name);
    let mut chart = ChartBuilder::on(root)
        .caption(format!("Scaling Analysis: {}", param_name), ("sans-serif", 30))
        .margin(10).x_label_area_size(40).y_label_area_size(50)
        .build_cartesian_2d(x_min..x_max, 0f64..105f64)?;
    chart.configure_mesh().x_desc(&x_label).y_desc("Percentage (%)").draw()?;
    draw_all_series(&mut chart, x, exec, util, sys)?;
    chart.configure_series_labels().background_style(WHITE.mix(0.8)).border_style(BLACK).draw()?;
    Ok(())
}

fn get_x_axis_label(param_name: &str) -> String {
    match param_name {
        "bpa_num" | "ipb_num" => "Total Instruments".to_string(),
        _ => param_name.to_string()
    }
}

fn extract_grid_data(grid: &[Vec<(String, f64)>], results: &[engine::Results]) -> (String, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let name = grid[0][0].0.clone();
    let x = grid.iter().enumerate().map(|(i, c)| {
        extract_x_value(&name, c[0].1, &results[i])
    }).collect();
    let exec = results.iter().map(|r| r.execution_efficiency).collect();
    let util = results.iter().map(|r| r.facility_utilization).collect();
    let sys = results.iter().map(|r| r.system_efficiency).collect();
    (name, x, exec, util, sys)
}

fn extract_x_value(param_name: &str, param_val: f64, result: &engine::Results) -> f64 {
    match param_name {
        "bpa_num" | "ipb_num" => result.total_instruments as f64,
        _ => param_val
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_data_range_basic() {
        let (lo, hi) = get_data_range(&[3.0, 1.0, 2.0]);
        assert_eq!(lo, 1.0);
        assert_eq!(hi, 3.0);
    }

    #[test]
    fn x_axis_label_maps_counts() {
        assert_eq!(get_x_axis_label("bpa_num"), "Total Instruments");
        assert_eq!(get_x_axis_label("fail_rate"), "fail_rate");
    }

    #[test]
    fn plot_to_file_empty_is_err() {
        let path = Path::new("/tmp/plot_empty_test.svg");
        assert!(plot_to_file(&[], &[], path).is_err());
    }
}
