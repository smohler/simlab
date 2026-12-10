use simlab::distributions::{DistributionParams as P, DistributionType as T, TimingDistribution};

/// One point in a distribution-parameter sweep: a label (e.g. "alpha=5") and
/// the concrete distribution built for that value.
pub struct SweepPoint {
    pub label: String,
    pub dist: TimingDistribution,
}

/// Parse `name=kind:a|b|c,d,e`: one arg carries `|`-separated sweep values, the
/// rest are fixed. Returns the param name and one SweepPoint per swept value
/// (a single point when there is no `|`).
pub fn parse_sweep(spec: &str) -> Result<(String, Vec<SweepPoint>), String> {
    let (name, rest) = spec.split_once('=')
        .ok_or_else(|| format!("spec must be name=dist:args, got '{}'", spec))?;
    let (kind, args) = rest.split_once(':')
        .ok_or_else(|| format!("distribution must be type:args, got '{}'", rest))?;
    Ok((name.to_string(), expand_sweep(kind, args)?))
}

fn expand_sweep(kind: &str, args: &str) -> Result<Vec<SweepPoint>, String> {
    let cols: Vec<&str> = args.split(',').map(|s| s.trim()).collect();
    match find_swept_column(&cols)? {
        None => Ok(vec![build_point(kind, &cols, None)?]),
        Some(idx) => sweep_column(kind, &cols, idx),
    }
}

fn find_swept_column(cols: &[&str]) -> Result<Option<usize>, String> {
    let idxs: Vec<usize> = cols.iter().enumerate()
        .filter(|(_, c)| c.contains('|')).map(|(i, _)| i).collect();
    match idxs.as_slice() {
        [] => Ok(None),
        [i] => Ok(Some(*i)),
        _ => Err("only one distribution parameter may be swept with '|'".into()),
    }
}

fn sweep_column(kind: &str, cols: &[&str], idx: usize) -> Result<Vec<SweepPoint>, String> {
    cols[idx].split('|').map(|s| s.trim().to_string()).collect::<Vec<_>>()
        .iter()
        .map(|val| build_point(kind, cols, Some((idx, val))))
        .collect()
}

fn build_point(kind: &str, cols: &[&str], swept: Option<(usize, &str)>) -> Result<SweepPoint, String> {
    let nums = resolve_columns(cols, swept)?;
    let dist = build(kind, &nums)?;
    let label = match swept {
        Some((i, v)) => format!("{}={}", arg_name(kind, i), v),
        None => kind.to_string(),
    };
    Ok(SweepPoint { label, dist })
}

fn resolve_columns(cols: &[&str], swept: Option<(usize, &str)>) -> Result<Vec<f64>, String> {
    cols.iter().enumerate().map(|(i, c)| {
        let raw = match swept { Some((si, v)) if si == i => v, _ => c };
        raw.parse::<f64>().map_err(|_| format!("'{}' is not a number", raw))
    }).collect()
}

/// Parse a single (non-swept) inline distribution spec. Test-only convenience;
/// production goes through `parse_sweep`.
#[cfg(test)]
pub fn parse(spec: &str) -> Result<(String, TimingDistribution), String> {
    let (name, mut pts) = parse_sweep(spec)?;
    if pts.len() != 1 {
        return Err("expected a single distribution (no '|' sweep)".into());
    }
    Ok((name, pts.remove(0).dist))
}

/// Human name of a distribution's positional arg, for sweep labels.
fn arg_name(kind: &str, idx: usize) -> &'static str {
    let names: &[&str] = match kind {
        "constant" => &["value"],
        "exponential" => &["lambda"],
        "normal" => &["mean", "std_dev"],
        "lognormal" => &["mu", "sigma"],
        "uniform" => &["min", "max"],
        "gamma" => &["shape", "scale"],
        "beta" => &["alpha", "beta", "min", "max"],
        _ => &[],
    };
    names.get(idx).copied().unwrap_or("arg")
}

fn build(kind: &str, n: &[f64]) -> Result<TimingDistribution, String> {
    let (dist_type, params) = build_params(kind, n)?;
    Ok(TimingDistribution::Full { dist_type, params })
}

fn build_params(kind: &str, n: &[f64]) -> Result<(T, P), String> {
    match kind {
        "constant" => one(kind, n).map(|v| (T::Constant, P::Constant { value: v[0] })),
        "exponential" => one(kind, n).map(|v| (T::Exponential, P::Exponential { lambda: v[0] })),
        _ => build_multi(kind, n),
    }
}

fn build_multi(kind: &str, n: &[f64]) -> Result<(T, P), String> {
    match kind {
        "normal" => two(kind, n).map(|v| (T::Normal, P::Normal { mean: v[0], std_dev: v[1] })),
        "lognormal" => two(kind, n).map(|v| (T::LogNormal, P::LogNormal { mu: v[0], sigma: v[1] })),
        "uniform" => two(kind, n).map(|v| (T::Uniform, P::Uniform { min: v[0], max: v[1] })),
        "gamma" => two(kind, n).map(|v| (T::Gamma, P::Gamma { shape: v[0], scale: v[1] })),
        "beta" => build_beta(n),
        _ => Err(format!("unknown distribution '{}'", kind)),
    }
}

fn build_beta(n: &[f64]) -> Result<(T, P), String> {
    let v = exact("beta", n, 4)?;
    Ok((T::Beta, P::Beta { alpha: v[0], beta: v[1], min: v[2], max: v[3] }))
}

fn one<'a>(kind: &str, n: &'a [f64]) -> Result<&'a [f64], String> {
    exact(kind, n, 1)
}

fn two<'a>(kind: &str, n: &'a [f64]) -> Result<&'a [f64], String> {
    exact(kind, n, 2)
}

fn exact<'a>(kind: &str, n: &'a [f64], want: usize) -> Result<&'a [f64], String> {
    if n.len() == want {
        Ok(n)
    } else {
        Err(format!("{} expects {} args, got {}", kind, want, n.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--montecarlo name=kind:args` parses each distribution kind it advertises.
    #[test]
    fn a_spec_parses_each_distribution_kind() {
        let (name, dist) = parse("samples=beta:2,5,1,8").unwrap();
        assert_eq!(name, "samples");
        assert!(matches!(dist, TimingDistribution::Full { dist_type: T::Beta, .. }));
        let (_, dist) = parse("fail_rate=normal:0.05,0.01").unwrap();
        assert!(matches!(dist, TimingDistribution::Full { dist_type: T::Normal, .. }));
        let (_, dist) = parse("steps=uniform:1,6").unwrap();
        assert!(matches!(dist, TimingDistribution::Full { dist_type: T::Uniform, .. }));
    }

    #[test]
    fn a_malformed_spec_is_an_error() {
        for bad in ["samples=beta:2,5", "samples=weird:1,2", "samplesbeta:2,5,1,8"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse_sweep("samples=beta:2|5,1|9,1,8").is_err(), "two piped args");
    }

    /// One piped argument expands into one point per value, labelled by the parameter
    /// it varies; no pipe is a single point.
    #[test]
    fn a_sweep_expands_its_one_piped_argument() {
        let (name, pts) = parse_sweep("samples=beta:2|5|9,5,1,8").unwrap();
        assert_eq!((name.as_str(), pts.len()), ("samples", 3));
        assert_eq!((pts[0].label.as_str(), pts[2].label.as_str()), ("alpha=2", "alpha=9"));
        assert_eq!(parse_sweep("fail_rate=normal:0.05,0.01").unwrap().1.len(), 1);
        assert_eq!(parse_sweep("steps=uniform:1,6|8|10").unwrap().1[0].label, "max=6");
    }
}
