#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::executor::failure::{FailureConfig, Injector};
    use async_trait::async_trait;
    use shared::{ClientCommunication, CommunicationResult, Message};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    #[derive(Clone)]
    struct MockTransport {
        sent_messages: Arc<Mutex<Vec<Message>>>,
    }

    impl MockTransport {
        fn new() -> Self {
            Self {
                sent_messages: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn get_sent_messages(&self) -> Vec<Message> {
            self.sent_messages.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl ClientCommunication for MockTransport {
        async fn connect(&self, _addr: &str, _client_id: String) -> CommunicationResult<()> {
            Ok(())
        }

        async fn receive(&self) -> CommunicationResult<Message> {
            Ok(Message::TaskAssignment {
                task_id: "task-1".to_string(),
                workflow_id: "workflow-1".to_string(),
                task_type: "test".to_string(),
                priority: 5,
                payload: None,
            })
        }

        async fn send(&self, message: Message) -> CommunicationResult<()> {
            self.sent_messages.lock().unwrap().push(message);
            Ok(())
        }

        fn is_connected(&self) -> bool {
            true
        }
    }

    /// One assigned task; the two slots S-116 separated are the arguments that vary.
    fn assignment(task_id: &str, task_type: &str, payload: Option<&str>) -> Assignment {
        Assignment {
            task_id: task_id.to_string(),
            workflow_id: "wf-1".to_string(),
            task_type: task_type.to_string(),
            priority: 0,
            payload: payload.map(str::to_string),
        }
    }

    /// A runner with nothing ambient about it: the rates, the stream and the clock are all
    /// arguments (S-159). Every test here whose subject is not the env loader takes this, so
    /// `FAIL_RATE`/`SEED`/`DOWNTIME`/`TIME_FACTOR` are values another test can be mutating
    /// while this one runs and it does not matter.
    fn runner(factor: f64, failures: FailureConfig, downtime: Option<Duration>) -> TaskRunner {
        use rand::SeedableRng;
        TaskRunner {
            failures: Injector::new(failures, rand::rngs::StdRng::seed_from_u64(1)),
            downtime,
            factor,
        }
    }

    #[tokio::test]
    async fn test_task_runner_creates_successfully() {
        // Holds the env lock because `new()` is the loader: it reads FAIL_RATE, SEED,
        // DOWNTIME and TIME_FACTOR, and this is the claim that it can do so at all.
        let _env = super::super::envlock::acquire();
        let runner = TaskRunner::new(None);
        // The rates themselves are pinned in `failure_test.rs`; here it is only that a
        // runner can be built from a container's environment at all.
        assert!(runner.failures.rates().failure_rate >= 0.0);
    }

    /// S-116: the QUEUE path's shape — `task_type` is the operation name the validator
    /// gates on, and the duration rides in `payload`. Before the payload had a slot of its
    /// own, this task slept for nothing at all: `assigned_minutes` was handed `"transfer"`,
    /// failed to parse it as JSON, and the container executed a 60-minute operation in
    /// under a millisecond.
    #[tokio::test]
    async fn a_queued_task_spends_the_minutes_in_its_payload_not_its_operation_name() {
        let transport = MockTransport::new();
        let runner = runner(1.0, FailureConfig::default(), None);
        let start = std::time::Instant::now();
        runner
            .execute_task(
                &transport,
                "sim-device-3",
                assignment("task-1", "transfer", Some(r#"{"duration_min":60}"#)),
            )
            .await
            .expect("the mock accepts");
        let elapsed = start.elapsed();
        assert!(elapsed >= std::time::Duration::from_millis(55), "{elapsed:?} is too fast");
        assert!(elapsed < std::time::Duration::from_secs(2), "{elapsed:?} is a drawn delay");
    }

    /// End to end through `execute_task`: the assigned 40 minutes at 1 ms per minute is
    /// a 40 ms visit, and the result still reaches the transport. This is the PUSH path's
    /// shape — no payload, the assignment in the `task_type` slot — which is what
    /// `payload.unwrap_or(task_type)` keeps working (S-116).
    #[tokio::test]
    async fn execute_task_spends_the_time_it_was_assigned() {
        let transport = MockTransport::new();
        let runner = runner(1.0, FailureConfig::default(), None);
        let start = std::time::Instant::now();
        runner
            .execute_task(
                &transport,
                "sim-device-3",
                assignment("task-1", r#"{"duration_min":40}"#, None),
            )
            .await
            .expect("the mock accepts");
        let elapsed = start.elapsed();
        assert!(elapsed >= std::time::Duration::from_millis(35), "{elapsed:?} is too fast");
        assert!(elapsed < std::time::Duration::from_secs(2), "{elapsed:?} is a drawn delay");
        assert_eq!(transport.get_sent_messages().len(), 1);
    }

    /// A runner that fails every task and stays down for `window`, built without env so the
    /// async tests have nothing to race on.
    fn always_failing(window: Duration) -> TaskRunner {
        let certain = FailureConfig { failure_rate: 1.0, ..FailureConfig::default() };
        runner(1.0, certain, Some(window))
    }

    async fn fail_one_task(runner: &TaskRunner, transport: &MockTransport) {
        runner
            .execute_task(transport, "sim-device-1", assignment("t-1", "{}", None))
            .await
            .expect("the mock accepts");
    }

    /// S-58's check line, in milliseconds rather than the 500 simulated minutes the task
    /// names: a failed device is out of service for the window the host booked, so it holds
    /// the poll loop that long instead of taking the next task at once. And the failure is
    /// reported BEFORE the wait — the host reroutes on that report, so a device that sat on
    /// it would inflate the very discovery cost this transport exists to measure.
    #[tokio::test]
    async fn a_failed_device_stays_out_of_service_for_its_downtime() {
        let transport = MockTransport::new();
        let probe = transport.clone();
        let runner = always_failing(Duration::from_millis(300));
        let start = std::time::Instant::now();
        // `join!` rather than `spawn`: `execute_task` returns a boxed error that is not
        // `Send`, and the claim is about ordering on one task anyway.
        let watch = async {
            tokio::time::sleep(Duration::from_millis(60)).await;
            probe.get_sent_messages().len()
        };
        let (_, seen) = tokio::join!(fail_one_task(&runner, &transport), watch);

        assert_eq!(seen, 1, "the failure was reported late, after the downtime");
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(290), "{elapsed:?}: back in service early");
    }

    /// No `DOWNTIME` means the behaviour every fleet had before S-57: straight back into
    /// service. A default window would put waits into a run nobody configured.
    #[tokio::test]
    async fn without_a_downtime_a_failed_device_comes_straight_back() {
        let mut runner = always_failing(Duration::from_millis(300));
        runner.downtime = None;
        let start = std::time::Instant::now();
        fail_one_task(&runner, &MockTransport::new()).await;
        assert!(start.elapsed() < Duration::from_millis(100), "an unasked-for wait");
    }

    /// `Default` is `new()`, so the two must agree on everything the environment decides. The
    /// env lock is what makes that assertable: both calls are loads of the same four ambient
    /// variables, and S-159 measured this test failing 0.29411766 against 0.0 because a sibling
    /// set `FAIL_RATE` between them.
    #[tokio::test]
    async fn test_default_trait() {
        let _env = super::super::envlock::acquire();
        let default = TaskRunner::default();
        let new = TaskRunner::new(None);
        assert_eq!(default.failures.rates().failure_rate, new.failures.rates().failure_rate);
        assert_eq!(
            default.failures.rates().disconnect_rate,
            new.failures.rates().disconnect_rate
        );
        assert_eq!(default.failures.rates().timeout_rate, new.failures.rates().timeout_rate);
        assert_eq!(default.factor, new.factor);
        assert_eq!(default.downtime, new.downtime);
    }
}
