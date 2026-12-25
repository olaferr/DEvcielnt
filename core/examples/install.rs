#[tokio::main]
async fn main() -> devclient_core::Result<()> {
    let mut args = std::env::args().skip(1);
    let id = args.next().unwrap_or_else(|| "1.21.1".into());
    let dir = args.next().unwrap_or_else(|| "devclient-data".into());
    let http = reqwest::Client::builder().user_agent("DevClient/0.1").https_only(true).build()?;
    let java = devclient_core::minecraft::install(&http, dir.as_ref(), &id, |done, total| {
        if done % 100 == 0 || done == total { println!("{done}/{total}"); }
    })
    .await?;
    println!("Zainstalowano {id}. Wymagana Java: {java}.");
    Ok(())
}
