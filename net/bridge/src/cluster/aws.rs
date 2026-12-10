//! Floci and the two AWS services the fleet uses from it: RDS (postgres for the state
//! service) and EKS (the k3s the pods run in).
//!
//! Every call goes through the `aws` CLI pointed at Floci with fixed test credentials.
//! `AWS_PROFILE` is REMOVED, not just overridden: the spike saw the host's profile leak
//! into a Floci call. `--output json` always, so the pure parsers below see one shape.

use super::{
    CLUSTER, DB_INSTANCE, DB_NAME, DB_PASSWORD, DB_USER, DEFAULT_ENDPOINT, ENDPOINT_ENV, FLOCI,
    FLOCI_IMAGE, FLOCI_VOLUME, K3S, ROLE, SUBNETS, AWS_ENV, docker_cmd, exec, kubectl, remove,
    running, until,
};
use std::process::Command;
use std::time::Duration;

/// Each bring-up wait, bounded (contract section 6, step 2..4).
pub const FLOCI_TIMEOUT: Duration = Duration::from_secs(30);
pub const RDS_TIMEOUT: Duration = Duration::from_secs(60);
pub const EKS_TIMEOUT: Duration = Duration::from_secs(90);
pub const NODE_TIMEOUT: Duration = Duration::from_secs(60);
/// Each teardown wait.
pub const GONE_TIMEOUT: Duration = Duration::from_secs(60);

fn aws(args: &[&str]) -> Result<String, String> {
    let bin = std::env::var(AWS_ENV).unwrap_or_else(|_| "aws".to_string());
    let endpoint = std::env::var(ENDPOINT_ENV).unwrap_or_else(|_| DEFAULT_ENDPOINT.to_string());
    let mut cmd = Command::new(bin);
    cmd.args(args).args(["--output", "json"]).env_remove("AWS_PROFILE");
    // NOT A SECRET: `test`/`test` are the dummy credentials every local AWS emulator accepts.
    // The default endpoint is Floci on loopback; they open no real AWS account anywhere.
    cmd.env("AWS_ACCESS_KEY_ID", "test").env("AWS_SECRET_ACCESS_KEY", "test");
    cmd.env("AWS_DEFAULT_REGION", "us-east-1").env("AWS_ENDPOINT_URL", endpoint);
    exec(cmd.env("AWS_PAGER", ""))
}

/// Floci running and answering. A stopped container of that name is removed first:
/// its in-memory state is gone, so restarting it would only resurrect a stale name.
pub fn floci_up() -> Result<(), String> {
    if !running(FLOCI) {
        remove(FLOCI)?;
        start_floci()?;
    }
    until(FLOCI_TIMEOUT, "floci", || aws(&["eks", "list-clusters"]).map(|_| true))
}

/// The contract's `docker run`, verbatim: the socket so Floci can spawn k3s and postgres,
/// and a NAMED data volume so the teardown knows what to remove.
fn start_floci() -> Result<String, String> {
    let volume = format!("{FLOCI_VOLUME}:/app/data");
    exec(&mut docker_cmd(&[
        "run", "-d", "--name", FLOCI, "-p", "127.0.0.1:4566:4566", "-u", "root",
        "-v", "/var/run/docker.sock:/var/run/docker.sock", "-v", &volume, FLOCI_IMAGE,
    ]))
}

const DESCRIBE_DB: [&str; 4] = ["rds", "describe-db-instances", "--db-instance-identifier", DB_INSTANCE];

/// The RDS instance, created if absent and waited to `available`: its `POSTGRES_URL`.
pub fn rds_up() -> Result<String, String> {
    if aws(&DESCRIBE_DB).is_err() {
        aws(&create_db())?;
    }
    let mut url = None;
    until(RDS_TIMEOUT, "rds simlab-pg", || {
        url = available(&db_state(&aws(&DESCRIBE_DB)?)?);
        Ok(url.is_some())
    })?;
    url.ok_or_else(|| "rds simlab-pg has no endpoint".to_string())
}

/// The URL, once the instance is `available` and has an endpoint.
fn available(state: &(String, Option<(String, u16)>)) -> Option<String> {
    let (status, endpoint) = state;
    let (addr, port) = endpoint.as_ref().filter(|_| status == "available")?;
    Some(postgres_url(addr, *port))
}

fn create_db() -> [&'static str; 18] {
    [
        "rds", "create-db-instance", "--db-instance-identifier", DB_INSTANCE,
        "--engine", "postgres", "--engine-version", "16", "--db-instance-class", "db.t3.micro",
        "--master-username", DB_USER, "--master-user-password", DB_PASSWORD,
        "--db-name", DB_NAME, "--allocated-storage", "20",
    ]
}

const DESCRIBE_CLUSTER: [&str; 4] = ["eks", "describe-cluster", "--name", CLUSTER];

/// The EKS cluster ACTIVE, its API answering `ok`, and every node Ready.
pub fn eks_up() -> Result<(), String> {
    ensure_cluster()?;
    until(EKS_TIMEOUT, "eks simlab", || Ok(cluster_status(&aws(&DESCRIBE_CLUSTER)?)? == "ACTIVE"))?;
    until(NODE_TIMEOUT, "k3s api", kubectl::api_ready)?;
    let wait = ["wait", "--for=condition=Ready", "node", "--all", "--timeout=60s"];
    until(NODE_TIMEOUT, "k3s node", || kubectl::kubectl(&wait, None).map(|_| true))
}

fn ensure_cluster() -> Result<(), String> {
    if aws(&DESCRIBE_CLUSTER).is_ok() {
        return Ok(());
    }
    let vpc = format!("subnetIds={SUBNETS}");
    aws(&["eks", "create-cluster", "--name", CLUSTER, "--role-arn", ROLE, "--resources-vpc-config", &vpc])
        .map(|_| ())
}

/// Delete the cluster and the database, waiting for each to be GONE. Best effort: the
/// reasons anything failed, for the caller to warn with. Nothing to do when Floci is down.
pub fn teardown() -> Vec<String> {
    if !running(FLOCI) {
        return Vec::new();
    }
    let cluster = aws(&["eks", "delete-cluster", "--name", CLUSTER]).and_then(|_| {
        until(GONE_TIMEOUT, "k3s removal", || Ok(exec(&mut docker_cmd(&["inspect", K3S])).is_err()))
    });
    let skip = "--skip-final-snapshot";
    let db = aws(&["rds", "delete-db-instance", "--db-instance-identifier", DB_INSTANCE, skip])
        .and_then(|_| until(GONE_TIMEOUT, "rds removal", db_gone));
    [cluster, db].into_iter().filter_map(Result::err).collect()
}

/// Gone when RDS says so, or when Floci itself is: a second `--down` racing this one (the
/// host's signal watcher and its drop guard both send one on Ctrl-C) removes Floci, and
/// every describe after that is a refused connection that used to be polled for 60 s.
fn db_gone() -> Result<bool, String> {
    match aws(&DESCRIBE_DB) {
        Err(why) if why.contains("DBInstanceNotFound") => Ok(true),
        Err(_) if !running(FLOCI) => Ok(true),
        Err(why) => Err(why),
        Ok(_) => Ok(false),
    }
}

/// `cluster.status` out of `describe-cluster` (CREATING, ACTIVE, DELETING, ...).
pub fn cluster_status(json: &str) -> Result<String, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("eks describe-cluster: {e}"))?;
    let status = v.pointer("/cluster/status").and_then(|s| s.as_str());
    status.map(str::to_string).ok_or_else(|| format!("eks describe-cluster: no cluster.status: {json}"))
}

/// The first instance's status and, once it has one, its endpoint.
pub fn db_state(json: &str) -> Result<(String, Option<(String, u16)>), String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("rds describe-db-instances: {e}"))?;
    let db = v.pointer("/DBInstances/0").ok_or("rds describe-db-instances: no DBInstances")?;
    let status = db.get("DBInstanceStatus").and_then(|s| s.as_str()).unwrap_or_default();
    let addr = db.pointer("/Endpoint/Address").and_then(|a| a.as_str());
    let port = db.pointer("/Endpoint/Port").and_then(|p| p.as_u64()).and_then(|p| u16::try_from(p).ok());
    Ok((status.to_string(), addr.zip(port).map(|(a, p)| (a.to_string(), p))))
}

/// The state service's `POSTGRES_URL` for the instance at `addr:port`.
pub fn postgres_url(addr: &str, port: u16) -> String {
    format!("postgres://{DB_USER}:{DB_PASSWORD}@{addr}:{port}/{DB_NAME}")
}
