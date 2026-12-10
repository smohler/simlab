use rand::Rng;
use tokio::time::{Duration, Instant, sleep};
use tracing::{info, warn};

pub struct DisconnectSimulation {
    next_disconnect_check: Instant,
}

impl DisconnectSimulation {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        Self {
            next_disconnect_check: Instant::now() + Duration::from_secs(rng.gen_range(10..=30)),
        }
    }

    pub async fn check_and_maybe_disconnect(
        &mut self,
        client_id: &str,
        disconnect_probability: f64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if Instant::now() < self.next_disconnect_check {
            return Ok(());
        }
        let mut rng = rand::thread_rng();
        if rng.r#gen::<f64>() < disconnect_probability {
            let disconnect_duration = rng.gen_range(5..=15);
            return Self::disconnect(client_id, disconnect_duration).await;
        }
        self.next_disconnect_check = Instant::now() + Duration::from_secs(rng.gen_range(10..=30));
        Ok(())
    }

    async fn disconnect(
        client_id: &str,
        disconnect_duration: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        warn!(
            "🔌 {} network disconnect for {}s",
            client_id, disconnect_duration
        );

        sleep(Duration::from_secs(disconnect_duration)).await;
        info!("🔌 {} reconnecting after network blip", client_id);
        Err("Network disconnection".into())
    }
}

impl Default for DisconnectSimulation {
    fn default() -> Self {
        Self::new()
    }
}
