mod request;
mod response;

use clap::Clap;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::stream::StreamExt;
use tokio::sync::{Mutex, RwLock};
use tokio::time::{delay_for, Duration};

/// Contains information parsed from the command-line invocation of balancebeam. The Clap macros
/// provide a fancy way to automatically construct a command-line argument parser.
#[derive(Clap, Debug)]
#[clap(about = "Fun with load balancing")]
struct CmdOptions {
    #[clap(
        short,
        long,
        about = "IP/port to bind to",
        default_value = "0.0.0.0:1100"
    )]
    bind: String,
    #[clap(short, long, about = "Upstream host to forward requests to")]
    upstream: Vec<String>,
    #[clap(
        long,
        about = "Perform active health checks on this interval (in seconds)",
        default_value = "10"
    )]
    active_health_check_interval: usize,
    #[clap(
        long,
        about = "Path to send request to for active health checks",
        default_value = "/"
    )]
    active_health_check_path: String,
    #[clap(
        long,
        about = "Maximum number of requests to accept per IP per minute (0 = unlimited)",
        default_value = "0"
    )]
    max_requests_per_minute: usize,
}

/// Contains information about the state of balancebeam (e.g. what servers we are currently proxying
/// to, what servers have failed, rate limiting counts, etc.)
struct ProxyState {
    /// How frequently we check whether upstream servers are alive (Milestone 4)
    active_health_check_interval: usize,
    /// Where we should send requests when doing active health checks (Milestone 4)
    active_health_check_path: String,
    /// Maximum number of requests an individual IP can make in a minute (Milestone 5)
    max_requests_per_minute: usize,
    /// Addresses of all upstream servers (never mutated after startup)
    upstream_addresses: Vec<String>,
    /// Indices (into upstream_addresses) of upstreams currently believed to be alive. Guarded by
    /// an RwLock so many request handlers can read concurrently while the health checker
    /// occasionally takes a write lock to update the set.
    live_upstreams: RwLock<Vec<usize>>,
    /// Per-client-IP request counts for the current rate-limiting window (Milestone 5). Guarded by
    /// a Mutex because every request both reads and increments it.
    rate_limit_counts: Mutex<HashMap<String, usize>>,
}

#[tokio::main]
async fn main() {
    // Initialize the logging library. You can print log messages using the `log` macros:
    // https://docs.rs/log/0.4.8/log/ You are welcome to continue using print! statements; this
    // just looks a little prettier.
    if let Err(_) = std::env::var("RUST_LOG") {
        std::env::set_var("RUST_LOG", "debug");
    }
    pretty_env_logger::init();

    // Parse the command line arguments passed to this program
    let options = CmdOptions::parse();
    if options.upstream.len() < 1 {
        log::error!("At least one upstream server must be specified using the --upstream option.");
        std::process::exit(1);
    }

    // Start listening for connections
    let mut listener = match TcpListener::bind(&options.bind).await {
        Ok(listener) => listener,
        Err(err) => {
            log::error!("Could not bind to {}: {}", options.bind, err);
            std::process::exit(1);
        }
    };
    log::info!("Listening for requests on {}", options.bind);

    // Build shared proxy state. Initially every upstream is assumed to be alive.
    let num_upstreams = options.upstream.len();
    let state = Arc::new(ProxyState {
        active_health_check_interval: options.active_health_check_interval,
        active_health_check_path: options.active_health_check_path,
        max_requests_per_minute: options.max_requests_per_minute,
        upstream_addresses: options.upstream,
        live_upstreams: RwLock::new((0..num_upstreams).collect()),
        rate_limit_counts: Mutex::new(HashMap::new()),
    });

    // Milestone 4: spawn a background task that periodically probes each upstream over HTTP and
    // updates the set of live upstreams.
    {
        let state = state.clone();
        tokio::spawn(async move {
            active_health_check_loop(state).await;
        });
    }

    // Milestone 5: if rate limiting is enabled, spawn a task that clears the per-IP counters once
    // per minute so each client gets a fresh budget every window.
    if state.max_requests_per_minute > 0 {
        let state = state.clone();
        tokio::spawn(async move {
            loop {
                delay_for(Duration::from_secs(60)).await;
                state.rate_limit_counts.lock().await.clear();
            }
        });
    }

    // Handle incoming connections. Each connection is handled in its own task so that slow clients
    // don't block others.
    let mut incoming = listener.incoming();
    while let Some(stream) = incoming.next().await {
        if let Ok(stream) = stream {
            let state = state.clone();
            tokio::spawn(async move {
                handle_connection(stream, &state).await;
            });
        }
    }
}

/// Periodically performs active health checks on every upstream, marking servers alive/dead based
/// on whether they return an HTTP 200 to a GET on the configured health-check path.
async fn active_health_check_loop(state: Arc<ProxyState>) {
    loop {
        delay_for(Duration::from_secs(
            state.active_health_check_interval as u64,
        ))
        .await;

        let mut new_live = Vec::new();
        for (idx, upstream) in state.upstream_addresses.iter().enumerate() {
            if check_upstream_health(upstream, &state.active_health_check_path).await {
                new_live.push(idx);
            } else {
                log::info!("Active health check: upstream {} is down", upstream);
            }
        }
        *state.live_upstreams.write().await = new_live;
    }
}

/// Sends a single health-check request to `upstream` and returns true iff it responds with HTTP
/// 200. A dead connection or any non-200 status counts as unhealthy.
async fn check_upstream_health(upstream: &str, path: &str) -> bool {
    let mut conn = match TcpStream::connect(upstream).await {
        Ok(conn) => conn,
        Err(_) => return false,
    };
    let request = http::Request::builder()
        .method(http::Method::GET)
        .uri(path)
        .header("Host", upstream)
        .body(Vec::new())
        .unwrap();
    if request::write_to_stream(&request, &mut conn).await.is_err() {
        return false;
    }
    match response::read_from_stream(&mut conn, &http::Method::GET).await {
        Ok(response) => response.status().as_u16() == 200,
        Err(_) => false,
    }
}

/// Attempts to connect to a randomly-selected live upstream. If a chosen upstream can't be reached,
/// it is dropped from the live set (passive health check / Milestone 3) and another is tried, until
/// one succeeds or no live upstreams remain.
async fn connect_to_upstream(state: &ProxyState) -> Result<TcpStream, std::io::Error> {
    let mut rng = rand::rngs::StdRng::from_entropy();
    loop {
        // Snapshot the current live upstreams.
        let candidates: Vec<usize> = state.live_upstreams.read().await.clone();
        if candidates.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "All upstreams are down",
            ));
        }
        let choice = candidates[rng.gen_range(0, candidates.len())];
        let upstream_ip = &state.upstream_addresses[choice];
        match TcpStream::connect(upstream_ip).await {
            Ok(stream) => return Ok(stream),
            Err(err) => {
                log::error!("Failed to connect to upstream {}: {}", upstream_ip, err);
                // Passive failover: remove this upstream from the live set and try another.
                let mut live = state.live_upstreams.write().await;
                live.retain(|&idx| idx != choice);
                // (loop continues to try the remaining live upstreams)
            }
        }
    }
}

async fn send_response(client_conn: &mut TcpStream, response: &http::Response<Vec<u8>>) {
    let client_ip = client_conn.peer_addr().unwrap().ip().to_string();
    log::info!("{} <- {}", client_ip, response::format_response_line(&response));
    if let Err(error) = response::write_to_stream(&response, client_conn).await {
        log::warn!("Failed to send response to client: {}", error);
        return;
    }
}

/// Milestone 5: checks whether `client_ip` has exceeded its per-minute request budget. Returns true
/// (rate-limited) if this request pushes the count over the configured maximum. Counting the
/// request happens here, so this must be called exactly once per request.
async fn is_rate_limited(state: &ProxyState, client_ip: &str) -> bool {
    if state.max_requests_per_minute == 0 {
        return false;
    }
    let mut counts = state.rate_limit_counts.lock().await;
    let count = counts.entry(client_ip.to_string()).or_insert(0);
    *count += 1;
    *count > state.max_requests_per_minute
}

async fn handle_connection(mut client_conn: TcpStream, state: &ProxyState) {
    let client_ip = client_conn.peer_addr().unwrap().ip().to_string();
    log::info!("Connection received from {}", client_ip);

    // Open a connection to a random destination server
    let mut upstream_conn = match connect_to_upstream(state).await {
        Ok(stream) => stream,
        Err(_error) => {
            let response = response::make_http_error(http::StatusCode::BAD_GATEWAY);
            send_response(&mut client_conn, &response).await;
            return;
        }
    };
    let upstream_ip = upstream_conn.peer_addr().unwrap().ip().to_string();

    // The client may now send us one or more requests. Keep trying to read requests until the
    // client hangs up or we get an error.
    loop {
        // Read a request from the client
        let mut request = match request::read_from_stream(&mut client_conn).await {
            Ok(request) => request,
            // Handle case where client closed connection and is no longer sending requests
            Err(request::Error::IncompleteRequest(0)) => {
                log::debug!("Client finished sending requests. Shutting down connection");
                return;
            }
            // Handle I/O error in reading from the client
            Err(request::Error::ConnectionError(io_err)) => {
                log::info!("Error reading request from client stream: {}", io_err);
                return;
            }
            Err(error) => {
                log::debug!("Error parsing request: {:?}", error);
                let response = response::make_http_error(match error {
                    request::Error::IncompleteRequest(_)
                    | request::Error::MalformedRequest(_)
                    | request::Error::InvalidContentLength
                    | request::Error::ContentLengthMismatch => http::StatusCode::BAD_REQUEST,
                    request::Error::RequestBodyTooLarge => http::StatusCode::PAYLOAD_TOO_LARGE,
                    request::Error::ConnectionError(_) => http::StatusCode::SERVICE_UNAVAILABLE,
                });
                send_response(&mut client_conn, &response).await;
                continue;
            }
        };
        log::info!(
            "{} -> {}: {}",
            client_ip,
            upstream_ip,
            request::format_request_line(&request)
        );

        // Milestone 5: enforce the per-IP rate limit. If the client is over budget, respond with
        // HTTP 429 and do NOT forward the request upstream.
        if is_rate_limited(state, &client_ip).await {
            log::info!("Rate limiting {} (HTTP 429)", client_ip);
            let response = response::make_http_error(http::StatusCode::TOO_MANY_REQUESTS);
            send_response(&mut client_conn, &response).await;
            continue;
        }

        // Add X-Forwarded-For header so that the upstream server knows the client's IP address.
        // (We're the ones connecting directly to the upstream server, so without this header, the
        // upstream server will only know our IP, not the client's.)
        request::extend_header_value(&mut request, "x-forwarded-for", &client_ip);

        // Forward the request to the server
        if let Err(error) = request::write_to_stream(&request, &mut upstream_conn).await {
            log::error!(
                "Failed to send request to upstream {}: {}",
                upstream_ip,
                error
            );
            let response = response::make_http_error(http::StatusCode::BAD_GATEWAY);
            send_response(&mut client_conn, &response).await;
            return;
        }
        log::debug!("Forwarded request to server");

        // Read the server's response
        let response = match response::read_from_stream(&mut upstream_conn, request.method()).await {
            Ok(response) => response,
            Err(error) => {
                log::error!("Error reading response from server: {:?}", error);
                let response = response::make_http_error(http::StatusCode::BAD_GATEWAY);
                send_response(&mut client_conn, &response).await;
                return;
            }
        };
        // Forward the response to the client
        send_response(&mut client_conn, &response).await;
        log::debug!("Forwarded response to client");
    }
}
