pub mod defaults;
pub mod facility;
pub mod types;
mod daybatch;
mod builder;
mod caps;
mod deprecated;
mod derived;
mod hours;
mod plan;
mod serde;

#[cfg(test)]
mod tests;

pub use caps::*;
pub use defaults::*;
pub use facility::FacilitySize;
pub use hours::Hours;
pub use plan::PLAN_OBJECTIVES;
pub use types::*;

impl Default for Parameters {
    fn default() -> Self {
        let groups = builder::default_parameter_groups();
        builder::build_parameters_from_groups(groups)
    }
}
