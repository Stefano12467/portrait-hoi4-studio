use portrait_hoi4_studio::mcp::McpServer;
use std::io::{self, BufReader};

fn main() {
    let server = match McpServer::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("portrait-hoi4-mcp startup error: {}", e);
            std::process::exit(1);
        }
    };

    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let writer = stdout.lock();

    if let Err(e) = server.run_stdio(reader, writer) {
        eprintln!("portrait-hoi4-mcp I/O error: {}", e);
        std::process::exit(1);
    }
}
