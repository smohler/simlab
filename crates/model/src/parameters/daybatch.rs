//! A day batch (issue #75, `Parameters::day_batch`): the generated work submitted at one minute,
//! nothing arriving after. When the lab first opens, and what a batch cannot be combined with.

use super::Parameters;

impl Parameters {
    /// The lab's first opening, in minutes: 480 under the default hours (08:00 to 18:00), 0 round
    /// the clock or when the first day opens before midnight's spell ends. Where `--day-batch`
    /// with no minute submits the batch, so it does not sit waiting for the lab to open.
    pub fn first_opening(&self) -> f64 {
        self.hours().next_open(0.0)
    }

    /// A batch is submitted inside the run's window, and nothing recurs after it: periodic
    /// streams re-arrive over the whole window, so they and a batch are refused together rather
    /// than one of them quietly dropped.
    pub fn check_day_batch(&self) -> Result<(), String> {
        let Some(at) = self.day_batch else { return Ok(()) };
        let end = self.duration();
        if !(at >= 0.0 && at < end) {
            return Err(format!("day_batch = {at} is not a minute of the run; give one from 0 to before {end}"));
        }
        if self.periodic_experiments > 0 {
            return Err(format!(
                "day_batch submits every experiment at minute {at}, but periodic_experiments = {} re-arrive over the \
                 whole run; set periodic_experiments to 0 or leave day_batch off",
                self.periodic_experiments
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(at: f64) -> Parameters {
        Parameters { day_batch: Some(at), ..Parameters::default() }
    }

    #[test]
    fn the_first_opening_follows_the_hours() {
        assert_eq!(Parameters::default().first_opening(), 480.0);
        assert_eq!(Parameters { open_hour: 0.0, close_hour: 24.0, ..Parameters::default() }.first_opening(), 0.0);
        assert_eq!(Parameters { open_hour: 22.0, close_hour: 6.0, ..Parameters::default() }.first_opening(), 0.0);
        assert_eq!(Parameters { open_hour: 9.5, ..Parameters::default() }.first_opening(), 570.0);
    }

    #[test]
    fn a_minute_outside_the_run_or_a_recurring_stream_is_refused() {
        assert!(batch(0.0).check_day_batch().is_ok() && Parameters::default().check_day_batch().is_ok());
        for at in [-1.0, f64::NAN, 10_080.0] {
            assert!(batch(at).check_day_batch().unwrap_err().contains("day_batch = "), "{at}");
        }
        let periodic = Parameters { periodic_experiments: 2, ..batch(480.0) };
        assert!(periodic.check_day_batch().unwrap_err().contains("periodic_experiments = 2"));
        assert!(Parameters { periodic_experiments: 2, ..Parameters::default() }.check_day_batch().is_ok());
        assert!(periodic.validate().is_err(), "every door refuses it");
    }
}
