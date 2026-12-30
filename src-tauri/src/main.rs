#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args
        .first()
        .is_some_and(|arg| arg == "--mcp" || arg == "--mcp-remote")
    {
        if args.len() != 5 || args[1] != "--database" || args[3] != "--project" {
            eprintln!("Usage: Formyx --mcp --database PATH --project ID");
            std::process::exit(2);
        }
        let Some(project) = args[4].to_str() else {
            std::process::exit(2)
        };
        if let Err(error) = devflow_lib::mcp::run(
            std::path::Path::new(&args[2]),
            project,
            args[0] == "--mcp-remote",
        ) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = devflow_lib::run() {
        eprintln!("No se pudo iniciar Formyx: {error}");
        std::process::exit(1);
    }
}
