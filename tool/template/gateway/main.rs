// @MARK@ Do not edit.
//! @NAME@_gateway: a backend calls the device with gRPC, and the same call goes over Link to the serial port. The device may come and go.
//!
//! It listens on 127.0.0.1 unless its configuration says something else, and then only with a certificate.

mod bridge;
mod handlers;
/// The messages of the proto.
#[allow(missing_docs, dead_code, clippy::all)]
mod pb {
    include!(concat!(env!("OUT_DIR"), "/proto.rs"));
}
#[allow(dead_code, unused_imports, clippy::all)]
mod service;
#[allow(dead_code)] // not every proto has a stream
mod streams;
mod table;

use grpc::HybridServer;
use grpc::banner::BannerOutput;
use service::{app, servicex};
use std::process::ExitCode;
use tokio::signal::unix::{SignalKind, signal};
use tpp_link_host::Device;

/// The compiled proto, with its rules.
static DESCRIPTORS: &[u8] = include_bytes!("../descriptor.bin");
/// What differs from the defaults of the generated server.
const LOCAL: &str = include_str!("local.toml");
/// How it is called.
const USAGE: &str = "usage: @NAME@_gateway LISTEN_PORT SERIAL_PORT   (it listens on 127.0.0.1; 0 takes a free port)";

/// Anything that stops the gateway.
type Failure = Box<dyn std::error::Error>;

/// The server: its configuration, the port of the command line, and the handlers over the bridge.
fn server(port: u16, device: &Device) -> Result<HybridServer, Failure> {
    let local = config::Source::toml(LOCAL);
    let loaded = app::config::loader().release(local).load()?;
    let mut cfg: app::config::AppConfig = loaded.extract_validated()?;
    cfg.server.grpc.port = port;
    let pool = prost_reflect::DescriptorPool::decode(DESCRIPTORS)?;
    let bridge = bridge::Bridge::new(device.clone(), pool.clone());
    let options = servicex::Options::new(pool);
    let servers = app::assemble(options, handlers::handlers(&bridge), app::Hooks::default()).map_err(app::Error::Missing)?;
    let secure = cfg.server.tls.enabled();
    let server = app::hybrid_server(&cfg, servers, DESCRIPTORS, None)?;
    let o = server.options();
    let open = [(true, &o.grpc.host), (o.enable_http, &o.http.host), (o.enable_mcp, &o.mcp.host)];
    for (_, host) in open.iter().filter(|(on, host)| *on && !local_only(host)) {
        if !secure {
            return Err(format!("`{host}` is not only this computer, so [server.tls] needs a certificate and a key").into());
        }
    }
    Ok(server.with_banner(BannerOutput::Off))
}

/// True for an address that only this computer can reach. An empty one is every address.
fn local_only(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || bare.parse().is_ok_and(|ip: std::net::IpAddr| ip.is_loopback())
}

/// Serves until SIGINT or SIGTERM.
async fn serve(port: u16, device: &Device) -> Result<(), Failure> {
    let (mut int, mut term) = (signal(SignalKind::interrupt())?, signal(SignalKind::terminate())?);
    let mut server = server(port, device)?;
    server.start().await?;
    if let Some(at) = server.grpc_addr() {
        println!("listening on {at}");
    }
    tokio::select! {
        _ = int.recv() => {}
        _ = term.recv() => {}
    }
    if let Err(e) = server.stop().await {
        eprintln!("@NAME@_gateway: {e}"); // calls that were still open are cut; that is no failure
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(port), Some(path), 2) = (args.first().and_then(|p| p.parse().ok()), args.get(1), args.len()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let say = |sentence: &str| eprintln!("@NAME@_gateway: {sentence}");
    let device = match Device::open(path, &table::TABLE, say) {
        Ok(device) => device,
        Err(e) => {
            eprintln!("@NAME@_gateway: {e}");
            return ExitCode::FAILURE;
        }
    };
    let done = serve(port, &device).await;
    device.close(); // says goodbye to the device
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("@NAME@_gateway: {e}");
            ExitCode::FAILURE
        }
    }
}
