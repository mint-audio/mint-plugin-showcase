use song_garden::{
    app::App,
    demo,
    mint::{serve, told_to_stop, News, Start, Troubles},
    painter,
};
use std::{io, net::Ipv4Addr, path::PathBuf, process::ExitCode};
use tokio::{net::TcpListener, process::Command};

const USAGE: &str = "usage: mint-plugin-showcase serve | painter | demo FOLDER [SONGS.json] | --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["--version"] => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["serve"] => run(),
        ["painter"] => painter::run(),
        ["demo", folder] => demo::fill(folder.as_ref(), None),
        ["demo", folder, songs] => demo::fill(folder.as_ref(), Some(songs.as_ref())),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[tokio::main(worker_threads = 2)]
async fn run() -> io::Result<()> {
    let start = Start::from_env()?;
    let stop = told_to_stop()?;
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|folder| folder.is_absolute());
    let data = folder("MINT_PLUGIN_DATA");
    if data.is_none() {
        eprintln!("This Mint gives plugins no folder for data, so gardens are gone when the plugin stops.");
    }
    let cache = folder("MINT_PLUGIN_CACHE").unwrap_or_else(|| std::env::temp_dir().join(format!("song-garden-{}", std::process::id())));
    let this = std::env::current_exe()?;
    let painter = move || {
        let mut command = Command::new(&this);
        command.arg("painter").env_remove("MINT_PLUGIN_TOKEN");
        command
    };

    let (news, troubles) = (News::default(), Troubles::default());
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, start.port)).await?;
    let app = App::start(data, cache, painter, news.clone(), troubles.clone())?;
    println!("Song Garden {} is ready", env!("CARGO_PKG_VERSION"));
    tokio::select! {
        result = serve(listener, start.token, app, news, troubles) => result,
        () = stop => Ok(()),
    }
}
